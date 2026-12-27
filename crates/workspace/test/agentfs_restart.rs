use std::{fs, path::Path};

use magenta_core::{
    WorkspaceAccess, WorkspaceChangeKind, WorkspaceChangeState, WorkspaceOperation,
    WorkspaceSessionAccess,
};

use super::{AgentFsWorkspace, Phase, Session, approval, overlay_write};

struct Project {
    _directory: tempfile::TempDir,
    root: std::path::PathBuf,
    sessions: std::path::PathBuf,
}

impl Project {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("project");
        let sessions = directory.path().join("sessions");
        fs::create_dir(&root).unwrap();
        Self {
            _directory: directory,
            root,
            sessions,
        }
    }

    fn workspace(&self) -> AgentFsWorkspace {
        AgentFsWorkspace::new(self.sessions.clone()).unwrap()
    }
}

async fn stage(workspace: &AgentFsWorkspace, root: &Path, operation: WorkspaceOperation) {
    let preview = workspace
        .prepare(root.to_path_buf(), operation, false)
        .await
        .unwrap();
    workspace
        .commit(root.to_path_buf(), preview.mutation.unwrap())
        .await
        .unwrap();
}

fn new_file(path: &str) -> WorkspaceOperation {
    WorkspaceOperation::CreateFile {
        path: path.into(),
        content: "approved\n".into(),
    }
}

fn patch(path: &str, before: &str, after: &str) -> WorkspaceOperation {
    WorkspaceOperation::ApplyPatch {
        path: path.into(),
        unified_diff: format!("@@ -1,1 +1,1 @@\n-{before}\n+{after}\n"),
    }
}

async fn stage_multiple_edits(workspace: &AgentFsWorkspace, root: &Path) {
    stage(workspace, root, new_file("src/new/deep/note.txt")).await;
    stage(
        workspace,
        root,
        patch("src/edited.txt", "original", "first"),
    )
    .await;
    stage(
        workspace,
        root,
        patch("src/edited.txt", "first", "approved"),
    )
    .await;
}

#[test]
fn restored_paths_include_new_parents_but_skip_existing_ones() {
    smol::block_on(async {
        let project = Project::new();
        let root = &project.root;
        fs::create_dir(root.join("src")).unwrap();
        fs::write(root.join("src/edited.txt"), "original\n").unwrap();
        let workspace = project.workspace();
        workspace
            .start_session(root.clone(), "review".into())
            .await
            .unwrap();
        stage_multiple_edits(&workspace, root).await;
        let live = workspace
            .review_session_paths(root.clone(), "review".into())
            .await
            .unwrap()
            .unwrap();
        drop(workspace);

        let workspace = project.workspace();
        let expected = [
            "src/edited.txt",
            "src/new",
            "src/new/deep",
            "src/new/deep/note.txt",
        ];
        assert_eq!(live, expected);
        assert_eq!(
            workspace
                .restore_session(root.clone(), "review".into())
                .await
                .unwrap(),
            expected
        );
        assert_eq!(
            workspace
                .restore_session(root.clone(), "review".into())
                .await
                .unwrap(),
            expected
        );
        assert!(
            workspace
                .start_session(root.clone(), "another".into())
                .await
                .is_err()
        );
        let proposal = workspace
            .prepare(root.clone(), new_file("surprise.txt"), false)
            .await
            .unwrap();
        assert!(
            workspace
                .commit(root.clone(), proposal.mutation.unwrap())
                .await
                .is_err()
        );
        assert_eq!(
            fs::read_to_string(root.join("src/edited.txt")).unwrap(),
            "original\n"
        );
        assert!(!root.join("src/new").exists());
        assert_eq!(
            workspace
                .apply_session(root.clone(), "review".into())
                .await
                .unwrap(),
            expected
        );
        assert_eq!(
            fs::read_to_string(root.join("src/new/deep/note.txt")).unwrap(),
            "approved\n"
        );
        assert_eq!(
            fs::read_to_string(root.join("src/edited.txt")).unwrap(),
            "approved\n"
        );
        drop(workspace);

        // Simulate the most permissive replay conditions after a successful Apply.
        fs::remove_dir_all(root.join("src/new")).unwrap();
        fs::write(root.join("src/edited.txt"), "original\n").unwrap();
        let workspace = project.workspace();
        assert!(
            workspace
                .restore_session(root.clone(), "review".into())
                .await
                .is_err()
        );
        workspace
            .ensure_session_available(root.clone())
            .await
            .unwrap();
    });
}

#[test]
fn restored_review_keeps_original_digest_and_can_discard_after_conflict() {
    smol::block_on(async {
        let project = Project::new();
        let root = &project.root;
        let existing = root.join("edited.txt");
        fs::write(&existing, "original\n").unwrap();
        let workspace = project.workspace();
        workspace
            .start_session(root.clone(), "review".into())
            .await
            .unwrap();
        stage(
            &workspace,
            root,
            patch("edited.txt", "original", "approved"),
        )
        .await;
        stage(&workspace, root, new_file("before.txt")).await;
        drop(workspace);

        fs::write(&existing, "external edit\n").unwrap();
        let workspace = project.workspace();
        assert_eq!(
            workspace
                .restore_session(root.clone(), "review".into())
                .await
                .unwrap(),
            ["before.txt", "edited.txt"]
        );
        let error = workspace
            .apply_session(root.clone(), "review".into())
            .await
            .unwrap_err();
        assert!(
            error
                .source
                .to_string()
                .contains("edited.txt changed after approval")
        );
        assert!(!root.join("before.txt").exists());
        assert_eq!(fs::read_to_string(&existing).unwrap(), "external edit\n");
        workspace
            .discard_session(root.clone(), "review".into())
            .await
            .unwrap();
        drop(workspace);

        assert!(
            project
                .workspace()
                .restore_session(root.clone(), "review".into())
                .await
                .is_err()
        );
    });
}

fn execute(workspace: &AgentFsWorkspace, session: &Session, sql: &str) {
    workspace.runtime.block_on(async {
        session
            .filesystem
            .get_connection()
            .await
            .unwrap()
            .execute(sql, ())
            .await
            .unwrap();
    });
}

fn duplicate_approval_path(workspace: &AgentFsWorkspace, session: &Session) {
    workspace.runtime.block_on(async {
        let conn = session.filesystem.get_connection().await.unwrap();
        let mut rows = conn
            .query("SELECT approval FROM magenta_review", ())
            .await
            .unwrap();
        let payload = rows
            .next()
            .await
            .unwrap()
            .unwrap()
            .get::<String>(0)
            .unwrap();
        drop(rows);
        let mut approval = serde_json::from_str::<serde_json::Value>(&payload).unwrap();
        let entries = approval["entries"].as_array_mut().unwrap();
        entries.push(entries[0].clone());
        conn.execute(
            "UPDATE magenta_review SET approval = ?",
            (approval.to_string().as_str(),),
        )
        .await
        .unwrap();
        drop(conn);
    });
}

#[test]
fn missing_empty_legacy_and_unapproved_overlays_have_distinct_outcomes() {
    smol::block_on(async {
        let project = Project::new();
        let root = &project.root;
        let workspace = project.workspace();
        assert!(
            workspace
                .restore_session(root.clone(), "absent".into())
                .await
                .is_err()
        );
        assert!(!project.sessions.exists());
        workspace
            .start_session(root.clone(), "empty".into())
            .await
            .unwrap();
        workspace
            .discard_session(root.clone(), "empty".into())
            .await
            .unwrap();
        workspace
            .start_session(root.clone(), "legacy".into())
            .await
            .unwrap();
        execute(
            &workspace,
            &workspace.session(root).unwrap(),
            "DROP TABLE magenta_review",
        );
        drop(workspace);

        let workspace = project.workspace();
        assert!(
            workspace
                .restore_session(root.clone(), "empty".into())
                .await
                .is_err()
        );
        assert_eq!(
            workspace
                .restore_session(root.clone(), "legacy".into())
                .await
                .unwrap(),
            Vec::<String>::new()
        );
        assert!(
            !workspace
                .session_has_changes(root.clone(), "legacy".into())
                .await
                .unwrap()
        );
        workspace
            .discard_session(root.clone(), "legacy".into())
            .await
            .unwrap();

        workspace
            .start_session(root.clone(), "legacy-edits".into())
            .await
            .unwrap();
        stage(&workspace, root, new_file("legacy.txt")).await;
        execute(
            &workspace,
            &workspace.session(root).unwrap(),
            "DROP TABLE magenta_review",
        );
        drop(workspace);
        assert!(
            project
                .workspace()
                .restore_session(root.clone(), "legacy-edits".into())
                .await
                .is_err()
        );
        assert!(!root.join("legacy.txt").exists());
    });
}

#[test]
fn recovery_rejects_a_substituted_root_database_or_session() {
    smol::block_on(async {
        let project = Project::new();
        let root = &project.root;
        let workspace = project.workspace();
        let database = workspace
            .start_session(root.clone(), "review".into())
            .await
            .unwrap();
        stage(&workspace, root, new_file("staged.txt")).await;
        assert!(
            project
                .workspace()
                .restore_session(root.clone(), "review".into())
                .await
                .is_err()
        );
        drop(workspace);

        let workspace = project.workspace();
        for id in ["../outside", "parent/child", "/absolute", "", ".", ".."] {
            assert!(
                workspace
                    .restore_session(root.clone(), id.into())
                    .await
                    .is_err()
            );
            assert!(
                workspace
                    .start_session(root.clone(), id.into())
                    .await
                    .is_err()
            );
        }
        let moved = root.with_file_name("moved");
        fs::rename(root, &moved).unwrap();
        assert!(
            workspace
                .restore_session(root.clone(), "review".into())
                .await
                .is_err()
        );
        assert!(
            workspace
                .restore_session(moved.clone(), "review".into())
                .await
                .is_err()
        );
        fs::create_dir(root).unwrap();
        assert!(
            workspace
                .restore_session(root.clone(), "review".into())
                .await
                .is_err()
        );
        fs::remove_dir(root).unwrap();
        fs::rename(moved, root).unwrap();

        let renamed = database.with_file_name("wrong-session.db");
        fs::rename(&database, &renamed).unwrap();
        assert!(
            workspace
                .restore_session(root.clone(), "wrong-session".into())
                .await
                .is_err()
        );
        fs::copy(&renamed, &database).unwrap();
        assert!(
            workspace
                .restore_session(root.clone(), "review".into())
                .await
                .is_err()
        );
        fs::rename(renamed, database).unwrap();
        assert_eq!(
            workspace
                .restore_session(root.clone(), "review".into())
                .await
                .unwrap(),
            ["staged.txt"]
        );
    });
}

#[test]
fn interrupted_staging_or_apply_and_damaged_approval_fail_closed() {
    smol::block_on(async {
        let project = Project::new();
        let root = &project.root;
        for id in [
            "extra-path",
            "tampered",
            "whiteout",
            "apply-started",
            "invalid-path",
            "unsupported-version",
            "duplicate-path",
        ] {
            let workspace = project.workspace();
            workspace
                .start_session(root.clone(), id.into())
                .await
                .unwrap();
            stage(&workspace, root, new_file("staged.txt")).await;
            let session = workspace.session(root).unwrap();
            match id {
                "extra-path" => {
                    overlay_write(&workspace.runtime, &session, "extra.txt", b"unrecorded")
                        .unwrap();
                }
                "tampered" => {
                    overlay_write(&workspace.runtime, &session, "staged.txt", b"unrecorded")
                        .unwrap();
                }
                "whiteout" => execute(
                    &workspace,
                    &session,
                    "INSERT INTO fs_whiteout VALUES ('/external.txt', 1)",
                ),
                "apply-started" => approval::save(
                    &workspace.runtime,
                    &session,
                    &session.state.lock().changes,
                    Phase::ApplyStarted,
                )
                .unwrap(),
                "invalid-path" => execute(
                    &workspace,
                    &session,
                    "UPDATE magenta_review SET approval = replace(approval, 'staged.txt', '../outside.txt')",
                ),
                "unsupported-version" => execute(
                    &workspace,
                    &session,
                    "UPDATE magenta_review SET approval = replace(approval, '\"version\":1', '\"version\":9')",
                ),
                "duplicate-path" => duplicate_approval_path(&workspace, &session),
                _ => unreachable!(),
            }
            drop(session);
            drop(workspace);
            let workspace = project.workspace();
            assert!(
                workspace
                    .restore_session(root.clone(), id.into())
                    .await
                    .is_err(),
                "{id}"
            );
            workspace
                .ensure_session_available(root.clone())
                .await
                .unwrap();
        }
        assert!(!root.join("staged.txt").exists());
        assert!(!root.join("extra.txt").exists());
        assert!(!root.with_file_name("outside.txt").exists());
    });
}

#[test]
fn previews_reproduce_create_and_modify_diffs_from_reopened_reviews() {
    smol::block_on(async {
        let project = Project::new();
        let root = &project.root;
        fs::write(root.join("edited.txt"), "original\n").unwrap();
        let workspace = project.workspace();
        let review = "review".to_owned();
        workspace
            .start_session(root.clone(), review.clone())
            .await
            .unwrap();
        stage(
            &workspace,
            root,
            patch("edited.txt", "original", "approved"),
        )
        .await;
        stage(&workspace, root, new_file("nested/new.txt")).await;
        drop(workspace);

        let workspace = project.workspace();
        workspace
            .restore_session(root.clone(), review.clone())
            .await
            .unwrap();
        let preview = |relative: &str| {
            workspace.preview_session_change(root.clone(), review.clone(), relative.into())
        };
        let modified = preview("edited.txt").await.unwrap().unwrap();
        assert_eq!(modified.path, "edited.txt");
        assert_eq!(modified.kind, WorkspaceChangeKind::Modify);
        assert_eq!(modified.state, WorkspaceChangeState::Staged);
        assert_eq!(modified.content, "approved\n");
        assert_eq!(
            modified.diff,
            "--- a/edited.txt\n+++ b/edited.txt\n@@\n-original\n+approved\n"
        );
        let created = preview("nested/new.txt").await.unwrap().unwrap();
        assert_eq!(created.kind, WorkspaceChangeKind::Create);
        assert_eq!(created.state, WorkspaceChangeState::Staged);
        assert_eq!(
            created.diff,
            "--- a/nested/new.txt\n+++ b/nested/new.txt\n@@\n+approved\n"
        );
        assert_eq!(preview("nested").await.unwrap(), None);
        assert!(!root.join("nested").exists());
        assert_eq!(
            fs::read_to_string(root.join("edited.txt")).unwrap(),
            "original\n"
        );
    });
}

#[test]
fn a_reopened_preview_rechecks_the_session_path_host_and_overlay() {
    smol::block_on(async {
        let project = Project::new();
        let root = &project.root;
        let original = root.join("edited.txt");
        fs::write(&original, "original\n").unwrap();
        let workspace = project.workspace();
        let review = "review".to_owned();
        workspace
            .start_session(root.clone(), review.clone())
            .await
            .unwrap();
        stage(
            &workspace,
            root,
            patch("edited.txt", "original", "approved"),
        )
        .await;
        stage(&workspace, root, new_file("nested/new.txt")).await;
        drop(workspace);

        let workspace = project.workspace();
        workspace
            .restore_session(root.clone(), review.clone())
            .await
            .unwrap();
        let preview = |relative: &str| {
            workspace.preview_session_change(root.clone(), review.clone(), relative.into())
        };
        for invalid in [
            "./edited.txt",
            "../edited.txt",
            "unknown.txt",
            ".env",
            ".git/config",
        ] {
            assert!(preview(invalid).await.is_err());
        }
        assert!(
            workspace
                .preview_session_change(root.clone(), "wrong-session".into(), "edited.txt".into())
                .await
                .is_err()
        );
        fs::write(&original, "external edit\n").unwrap();
        assert!(
            preview("edited.txt")
                .await
                .unwrap_err()
                .source
                .to_string()
                .contains("changed after approval")
        );
        // An unrelated conflict does not prevent inspecting the new file.
        assert!(preview("nested/new.txt").await.unwrap().is_some());
        let session = workspace.session(root).unwrap();
        overlay_write(
            &workspace.runtime,
            &session,
            "nested/new.txt",
            b"modified overlay",
        )
        .unwrap();
        drop(session);
        assert!(preview("nested/new.txt").await.is_err());
        let moved = root.with_file_name("moved");
        fs::rename(root, moved).unwrap();
        assert!(preview("nested").await.is_err());
    });
}
