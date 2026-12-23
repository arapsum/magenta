use std::path::PathBuf;

use magenta_core::{
    ConversationStore, Project, ProjectGroup, ProjectOrganization, ProjectOrganizationChange,
    ProjectOrganizationStore, ProjectPreferences, ProjectStore, StorageErrorKind, Timestamp,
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
            ] {
                store.update_project_organization(change).await.unwrap();
            }
            assert_eq!(store.projects().await.unwrap(), [project.clone()]);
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
        assert!(
            store
                .project_organization()
                .await
                .unwrap()
                .groups
                .is_empty()
        );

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
        assert!(organization.groups.is_empty());
        assert_eq!(
            organization.preferences.get(&root),
            Some(&ProjectPreferences {
                pinned: true,
                ..ProjectPreferences::default()
            })
        );
    });
}
