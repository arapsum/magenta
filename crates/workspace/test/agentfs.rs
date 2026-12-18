#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use magenta_core::{WorkspaceAccess, WorkspaceOperation, WorkspaceSessionAccess};

use super::AgentFsWorkspace;

#[test]
fn staged_changes_only_reach_the_host_after_final_apply() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("project");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(root.join("src")).unwrap();
        let existing = root.join("src/lib.rs");
        std::fs::write(&existing, "fn old() {}\n").unwrap();
        #[cfg(unix)]
        std::fs::set_permissions(&existing, std::fs::Permissions::from_mode(0o755)).unwrap();
        let workspace = AgentFsWorkspace::new(directory.path().join("sessions")).unwrap();

        workspace
            .start_session(root.clone(), "run-1".into())
            .await
            .unwrap();

        let preview = workspace
            .prepare(
                root.clone(),
                WorkspaceOperation::ApplyPatch {
                    path: "src/lib.rs".into(),
                    unified_diff: "@@ -1,1 +1,1 @@\n-fn old() {}\n+fn new() {}\n".into(),
                },
                false,
            )
            .await
            .unwrap();

        workspace
            .commit(root.clone(), preview.mutation.unwrap())
            .await
            .unwrap();

        assert_eq!(std::fs::read_to_string(&existing).unwrap(), "fn old() {}\n");

        let staged = workspace
            .prepare(
                root.clone(),
                WorkspaceOperation::ReadFile {
                    path: "src/lib.rs".into(),
                    start_line: None,
                    line_count: None,
                },
                false,
            )
            .await
            .unwrap();

        let new_file = workspace
            .prepare(
                root.clone(),
                WorkspaceOperation::CreateFile {
                    path: "./src/new.rs".into(),
                    content: "fn added() {}\n".into(),
                },
                false,
            )
            .await
            .unwrap();
        workspace
            .commit(root.clone(), new_file.mutation.unwrap())
            .await
            .unwrap();
        assert!(!root.join("src/new.rs").exists());

        assert_eq!(staged.output, "fn new() {}");
        assert_eq!(
            workspace
                .apply_session(root.clone(), "run-1".into())
                .await
                .unwrap(),
            vec!["src/lib.rs", "src/new.rs"]
        );

        assert_eq!(std::fs::read_to_string(&existing).unwrap(), "fn new() {}\n");
        #[cfg(unix)]
        assert_eq!(
            std::fs::metadata(&existing).unwrap().permissions().mode() & 0o777,
            0o755
        );
        assert_eq!(
            std::fs::read_to_string(root.join("src/new.rs")).unwrap(),
            "fn added() {}\n"
        );
    });
}

#[test]
fn discarded_overlay_never_changes_the_host() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let workspace = AgentFsWorkspace::new(directory.path().join("sessions")).unwrap();

        workspace
            .start_session(root.clone(), "run-2".into())
            .await
            .unwrap();

        let preview = workspace
            .prepare(
                root.clone(),
                WorkspaceOperation::CreateFile {
                    path: "new.rs".into(),
                    content: "fn new() {}\n".into(),
                },
                false,
            )
            .await
            .unwrap();

        workspace
            .commit(root.clone(), preview.mutation.unwrap())
            .await
            .unwrap();
        workspace
            .discard_session(root.clone(), "run-2".into())
            .await
            .unwrap();
        assert!(!root.join("new.rs").exists());
    });
}

#[test]
fn empty_review_session_does_not_block_the_next_run() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("project");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("README.md"), "original\n").unwrap();
        let workspace = AgentFsWorkspace::new(directory.path().join("sessions")).unwrap();

        workspace
            .start_session(root.clone(), "run-1".into())
            .await
            .unwrap();
        let read = workspace
            .prepare(
                root.clone(),
                WorkspaceOperation::ReadFile {
                    path: "README.md".into(),
                    start_line: None,
                    line_count: None,
                },
                false,
            )
            .await
            .unwrap();
        assert_eq!(read.output, "original");
        let preview = workspace
            .prepare(
                root.clone(),
                WorkspaceOperation::ApplyPatch {
                    path: "README.md".into(),
                    unified_diff: "@@ -1,1 +1,1 @@\n-original\n-proposed\n".into(),
                },
                false,
            )
            .await
            .unwrap();
        assert!(preview.mutation.is_some());
        assert!(
            !workspace
                .session_has_changes(root.clone(), "run-1".into())
                .await
                .unwrap()
        );
        assert!(
            workspace
                .ensure_session_available(root.clone())
                .await
                .is_err()
        );
        workspace
            .discard_session(root.clone(), "run-1".into())
            .await
            .unwrap();
        workspace
            .ensure_session_available(root.clone())
            .await
            .unwrap();
        workspace
            .start_session(root.clone(), "run-2".into())
            .await
            .unwrap();
        assert!(
            !workspace
                .session_has_changes(root.clone(), "run-2".into())
                .await
                .unwrap()
        );
    });
}

#[test]
fn a_staged_directory_requires_review_and_applies_as_a_directory() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let workspace = AgentFsWorkspace::new(directory.path().join("sessions")).unwrap();
        workspace
            .start_session(root.clone(), "run-1".into())
            .await
            .unwrap();

        let preview = workspace
            .prepare(
                root.clone(),
                WorkspaceOperation::CreateDirectory {
                    path: "HelloExpress/src".into(),
                },
                false,
            )
            .await
            .unwrap();
        workspace
            .commit(root.clone(), preview.mutation.unwrap())
            .await
            .unwrap();
        assert!(!root.join("HelloExpress").exists());
        assert!(
            workspace
                .session_has_changes(root.clone(), "run-1".into())
                .await
                .unwrap()
        );
        assert!(
            workspace
                .ensure_session_available(root.clone())
                .await
                .is_err()
        );

        let changes = workspace
            .apply_session(root.clone(), "run-1".into())
            .await
            .unwrap();
        assert!(changes.contains(&"HelloExpress/src".to_owned()));
        assert!(root.join("HelloExpress/src").is_dir());
        workspace
            .ensure_session_available(root.clone())
            .await
            .unwrap();
        workspace.start_session(root, "run-2".into()).await.unwrap();
    });
}

#[test]
fn a_staged_project_directory_and_file_apply_together() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let workspace = AgentFsWorkspace::new(directory.path().join("sessions")).unwrap();
        workspace
            .start_session(root.clone(), "scaffold".into())
            .await
            .unwrap();

        for operation in [
            WorkspaceOperation::CreateDirectory {
                path: "HelloExpress/src".into(),
            },
            WorkspaceOperation::CreateFile {
                path: "HelloExpress/src/app.js".into(),
                content: "module.exports = {};\n".into(),
            },
        ] {
            let preview = workspace
                .prepare(root.clone(), operation, false)
                .await
                .unwrap();
            workspace
                .commit(root.clone(), preview.mutation.unwrap())
                .await
                .unwrap();
        }

        assert!(!root.join("HelloExpress").exists());
        workspace
            .apply_session(root.clone(), "scaffold".into())
            .await
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("HelloExpress/src/app.js")).unwrap(),
            "module.exports = {};\n"
        );
    });
}

#[test]
fn apply_preflights_all_entries_before_writing_and_can_retry() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("project");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("z-edit.txt"), "original\n").unwrap();
        let workspace = AgentFsWorkspace::new(directory.path().join("sessions")).unwrap();
        let run = "conflict".to_owned();
        workspace
            .start_session(root.clone(), run.clone())
            .await
            .unwrap();

        for operation in [
            WorkspaceOperation::CreateFile {
                path: "a-new/nested/file.txt".into(),
                content: "new\n".into(),
            },
            WorkspaceOperation::ApplyPatch {
                path: "z-edit.txt".into(),
                unified_diff: "@@ -1,1 +1,1 @@\n-original\n-approved\n".into(),
            },
        ] {
            let preview = workspace
                .prepare(root.clone(), operation, false)
                .await
                .unwrap();
            workspace
                .commit(root.clone(), preview.mutation.unwrap())
                .await
                .unwrap();
        }

        std::fs::write(root.join("z-edit.txt"), "user edit\n").unwrap();
        let error = workspace
            .apply_session(root.clone(), run.clone())
            .await
            .unwrap_err();
        assert!(
            error
                .source
                .to_string()
                .contains("z-edit.txt changed after approval")
        );
        assert_eq!(
            std::fs::read_to_string(root.join("z-edit.txt")).unwrap(),
            "user edit\n"
        );
        assert!(!root.join("a-new").exists());

        std::fs::write(root.join("z-edit.txt"), "original\n").unwrap();
        std::fs::create_dir(root.join("a-new")).unwrap();
        std::fs::write(root.join("a-new/keep.txt"), "user file\n").unwrap();
        let error = workspace
            .apply_session(root.clone(), run.clone())
            .await
            .unwrap_err();
        assert!(
            error
                .source
                .to_string()
                .contains("a-new changed after approval")
        );
        assert_eq!(
            std::fs::read_to_string(root.join("a-new/keep.txt")).unwrap(),
            "user file\n"
        );
        assert!(!root.join("a-new/nested").exists());

        std::fs::remove_file(root.join("a-new/keep.txt")).unwrap();
        std::fs::remove_dir(root.join("a-new")).unwrap();
        let applied = workspace.apply_session(root.clone(), run).await.unwrap();
        assert_eq!(
            applied,
            [
                "a-new",
                "a-new/nested",
                "a-new/nested/file.txt",
                "z-edit.txt"
            ]
        );
        assert_eq!(
            std::fs::read_to_string(root.join("z-edit.txt")).unwrap(),
            "approved\n"
        );
    });
}
