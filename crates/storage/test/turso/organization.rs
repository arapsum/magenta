use std::path::{Path, PathBuf};

use magenta_core::{
    BeginTurn, ConversationId, ConversationMode, ConversationStore, Project, ProjectColor,
    ProjectGroup, ProjectOrganization, ProjectOrganizationChange, ProjectOrganizationStore,
    ProjectPreferences, ProjectStore, StorageErrorKind, Timestamp,
};
use magenta_storage::TursoAppStore;

use ProjectOrganizationChange as Change;

fn project(root: PathBuf) -> Project {
    Project {
        name: "Folder".into(),
        root,
        added_at: Timestamp(1),
        last_opened_at: Timestamp(1),
    }
}

#[cfg(unix)]
#[test]
fn version_six_projects_keep_their_roots_and_forgetting_clears_preferences() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt as _};

    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join(OsStr::from_bytes(b"folder-\xff"));
        let project = project(root.clone());
        let path = directory.path().join("app.db");
        {
            let store = TursoAppStore::new(path.clone());
            store.initialize().await.unwrap();
            store.upsert_project(project.clone()).await.unwrap();
        }
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(
                "DROP TABLE project_preferences;
                 DROP TABLE project_groups;
                 UPDATE _magenta_schema SET version=6 WHERE component='app';",
            )
            .unwrap();
        {
            let store = TursoAppStore::new(path.clone());
            store.initialize().await.unwrap();
            assert_eq!(
                store.project_organization().await.unwrap(),
                ProjectOrganization::default()
            );
            for change in [
                Change::SetPinned {
                    root: root.clone(),
                    pinned: true,
                },
                Change::SetDisplayName {
                    root: root.clone(),
                    name: Some("Display name".into()),
                },
                Change::CreateGroup {
                    name: "Pairing".into(),
                    project: Some(root.clone()),
                },
                Change::SetGroupCollapsed {
                    name: "Pairing".into(),
                    collapsed: true,
                },
                Change::RenameGroup {
                    name: "Pairing".into(),
                    new_name: "Team".into(),
                },
                Change::SetColor {
                    root: root.clone(),
                    color: Some(ProjectColor::Teal),
                },
                Change::SetHidden {
                    root: root.clone(),
                    hidden: true,
                },
            ] {
                store.update_project_organization(change).await.unwrap();
            }
            assert_eq!(
                store.projects().await.unwrap(),
                std::slice::from_ref(&project)
            );
        }
        let store = TursoAppStore::new(path);
        store.initialize().await.unwrap();
        let organization = store.project_organization().await.unwrap();
        assert_eq!(
            organization.groups,
            [ProjectGroup {
                name: "Team".into(),
                collapsed: true,
            }]
        );
        assert_eq!(
            organization.preferences.get(&root),
            Some(&ProjectPreferences {
                pinned: true,
                display_name: Some("Display name".into()),
                group: Some("Team".into()),
                color: Some(ProjectColor::Teal),
                hidden: true,
            })
        );

        store.remove_project(root.clone()).await.unwrap();
        store.upsert_project(project.clone()).await.unwrap();
        let restored = store.project_organization().await.unwrap();
        assert!(restored.preferences.is_empty());
        assert_eq!(restored.groups, organization.groups);
        assert_eq!(store.projects().await.unwrap(), [project]);
    });
}

async fn version_seven_project(path: &Path, project: &Project) -> ConversationId {
    let store = TursoAppStore::new(path.to_path_buf());
    store.initialize().await.unwrap();
    store.upsert_project(project.clone()).await.unwrap();
    for change in [
        Change::SetPinned {
            root: project.root.clone(),
            pinned: true,
        },
        Change::SetDisplayName {
            root: project.root.clone(),
            name: Some("Client site".into()),
        },
        Change::CreateGroup {
            name: "Clients".into(),
            project: Some(project.root.clone()),
        },
    ] {
        store.update_project_organization(change).await.unwrap();
    }
    let turn = store
        .begin_turn(BeginTurn {
            conversation_id: None,
            title: "Saved project chat".into(),
            title_pending: false,
            prompt: "Find the layout file".into(),
            command_id: None,
            attachments: Vec::new(),
            generation: super::generation(),
            mode: ConversationMode::Agent,
            workspace_root: Some(project.root.clone()),
            request_overhead_tokens: 0,
        })
        .await
        .unwrap();
    drop(store);
    rusqlite::Connection::open(path)
        .unwrap()
        .execute_batch(
            "ALTER TABLE project_preferences DROP COLUMN color;
             ALTER TABLE project_preferences DROP COLUMN hidden;
             DROP TABLE project_landmarks;
             UPDATE _magenta_schema SET version=7 WHERE component='app';",
        )
        .unwrap();
    turn.conversation.id
}

#[test]
fn version_seven_projects_retain_registration_and_history_when_hidden() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("site");
        let project = project(root.clone());
        let path = directory.path().join("app.db");
        let id = version_seven_project(&path, &project).await;
        let expected = ProjectPreferences {
            pinned: true,
            display_name: Some("Client site".into()),
            group: Some("Clients".into()),
            ..ProjectPreferences::default()
        };
        {
            let store = TursoAppStore::new(path.clone());
            store.initialize().await.unwrap();
            assert_eq!(
                store.project_organization().await.unwrap().preferences[&root],
                expected
            );
            for change in [
                Change::SetColor {
                    root: root.clone(),
                    color: Some(ProjectColor::Violet),
                },
                Change::SetHidden {
                    root: root.clone(),
                    hidden: true,
                },
            ] {
                store.update_project_organization(change).await.unwrap();
            }
        }
        let store = TursoAppStore::new(path);
        store.initialize().await.unwrap();
        assert_eq!(store.projects().await.unwrap(), [project]);
        assert_eq!(
            store
                .load(id)
                .await
                .unwrap()
                .conversation
                .workspace_root
                .as_ref(),
            Some(&root)
        );
        assert_eq!(
            store.summaries().await.unwrap()[0].title,
            "Saved project chat"
        );
        assert_eq!(
            store.project_organization().await.unwrap().preferences[&root],
            ProjectPreferences {
                color: Some(ProjectColor::Violet),
                hidden: true,
                ..expected.clone()
            },
        );
        for change in [
            Change::SetHidden {
                root: root.clone(),
                hidden: false,
            },
            Change::SetColor {
                root: root.clone(),
                color: None,
            },
        ] {
            store.update_project_organization(change).await.unwrap();
        }
        assert_eq!(
            store.project_organization().await.unwrap().preferences[&root],
            expected
        );
    });
}

#[test]
fn group_changes_are_atomic_and_deleting_a_group_preserves_project_pins() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = TursoAppStore::new(directory.path().join("app.db"));
        store.initialize().await.unwrap();
        let root = directory.path().join("project");
        let create = Change::CreateGroup {
            name: "Today".into(),
            project: Some(root.clone()),
        };
        assert_eq!(
            store
                .update_project_organization(create.clone())
                .await
                .unwrap_err()
                .kind,
            StorageErrorKind::NotFound
        );
        assert_eq!(store.project_organization().await.unwrap().groups, []);

        store.upsert_project(project(root.clone())).await.unwrap();
        store.update_project_organization(create).await.unwrap();
        assert_eq!(
            store
                .update_project_organization(Change::CreateGroup {
                    name: "today".into(),
                    project: None,
                })
                .await
                .unwrap_err()
                .kind,
            StorageErrorKind::Conflict
        );
        let ungrouped = store
            .update_project_organization(Change::SetProjectGroup {
                root: root.clone(),
                group: None,
            })
            .await
            .unwrap();
        assert!(ungrouped.preferences.is_empty());
        assert_eq!(ungrouped.groups.len(), 1);

        for change in [
            Change::SetPinned {
                root: root.clone(),
                pinned: true,
            },
            Change::SetProjectGroup {
                root: root.clone(),
                group: Some("Today".into()),
            },
            Change::DeleteGroup {
                name: "Today".into(),
            },
        ] {
            store.update_project_organization(change).await.unwrap();
        }
        let organization = store.project_organization().await.unwrap();
        assert_eq!(organization.groups, []);
        assert_eq!(
            organization.preferences.get(&root),
            Some(&ProjectPreferences {
                pinned: true,
                ..ProjectPreferences::default()
            })
        );
    });
}
