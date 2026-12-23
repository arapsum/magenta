use std::{
    ffi::OsStr,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use magenta_core::{RepositoryAccess as _, RepositoryErrorKind as Kind, WorktreeCreateRequest};

use crate::LocalRepository;

struct Fixture {
    directory: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new(commit: bool) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap().join("repository");
        fs::create_dir(&root).unwrap();
        run(&root, &["init", "--template=", "-q", "-b", "main"]);
        run(&root, &["config", "user.name", "Magenta Test"]);
        run(&root, &["config", "user.email", "magenta@example.invalid"]);
        if commit {
            fs::write(root.join("tracked.txt"), "committed\n").unwrap();
            run(&root, &["add", "tracked.txt"]);
            run(&root, &["commit", "-qm", "Initial snapshot"]);
        }
        Self { directory, root }
    }

    fn sibling(&self, name: &str) -> PathBuf {
        self.directory.path().canonicalize().unwrap().join(name)
    }

    fn request(&self, branch: &str, name: &str) -> WorktreeCreateRequest {
        WorktreeCreateRequest {
            branch: branch.to_owned(),
            destination: self.sibling(name),
        }
    }
}

fn run(root: &Path, args: &[impl AsRef<OsStr>]) -> Output {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn lists_current_locked_detached_and_missing_worktrees() {
    smol::block_on(async {
        let fixture = Fixture::new(true);
        let locked = fixture.sibling("locked café\ncheckout");
        let missing = fixture.sibling("missing checkout");
        run(
            &fixture.root,
            &[
                OsStr::new("worktree"),
                OsStr::new("add"),
                OsStr::new("--detach"),
                locked.as_os_str(),
            ],
        );
        run(
            &fixture.root,
            &[
                OsStr::new("worktree"),
                OsStr::new("lock"),
                locked.as_os_str(),
            ],
        );
        run(
            &fixture.root,
            &[
                OsStr::new("worktree"),
                OsStr::new("add"),
                OsStr::new("--detach"),
                missing.as_os_str(),
            ],
        );
        fs::rename(&missing, fixture.sibling("moved checkout")).unwrap();
        let entries = LocalRepository
            .worktrees(fixture.root.clone())
            .await
            .unwrap();
        assert_eq!(entries.len(), 3);
        let current = entries.iter().find(|item| item.current).unwrap();
        assert_eq!(current.path, fixture.root);
        assert_eq!(current.branch.as_deref(), Some("main"));
        assert!(current.is_available());
        let detached = entries.iter().find(|item| item.path == locked).unwrap();
        assert!(detached.is_available() && detached.locked && !detached.current);
        assert!(detached.head.is_some() && detached.branch.is_none());
        let unavailable = entries.iter().find(|item| item.path == missing).unwrap();
        assert!(!unavailable.is_available());
        assert_eq!(
            LocalRepository
                .resolve_worktree(fixture.root.clone(), detached.clone())
                .await
                .unwrap(),
            locked
        );
        assert_eq!(
            LocalRepository
                .resolve_worktree(fixture.root.clone(), unavailable.clone())
                .await
                .unwrap_err()
                .kind,
            Kind::InvalidPath
        );

        fs::create_dir(&missing).unwrap();
        run(&missing, &["init", "--template=", "-q", "-b", "unrelated"]);
        assert_eq!(
            LocalRepository
                .resolve_worktree(fixture.root, unavailable.clone())
                .await
                .unwrap_err()
                .kind,
            Kind::InvalidPath
        );
    });
}

#[test]
fn creates_checkout_from_reviewed_head_and_leaves_original_edits_in_place() {
    smol::block_on(async {
        let fixture = Fixture::new(true);
        fs::write(fixture.root.join("tracked.txt"), "uncommitted\n").unwrap();
        fs::write(fixture.root.join("scratch.txt"), "local scratch\n").unwrap();
        let request = fixture.request("feature/new-chat", "separate worktree");
        let review = LocalRepository
            .prepare_worktree(fixture.root.clone(), request.clone())
            .await
            .unwrap();
        assert_eq!(review.head.branch.as_deref(), Some("main"));
        assert_eq!(review.destination, request.destination);
        assert!(!review.destination.exists());
        let created = LocalRepository
            .create_worktree(review.clone())
            .await
            .unwrap();
        assert_eq!(created, request.destination);
        assert_eq!(
            fs::read_to_string(created.join("tracked.txt")).unwrap(),
            "committed\n"
        );
        assert_eq!(
            fs::read_to_string(fixture.root.join("tracked.txt")).unwrap(),
            "uncommitted\n"
        );
        assert!(!created.join("scratch.txt").exists());
        assert_eq!(
            fs::read_to_string(fixture.root.join("scratch.txt")).unwrap(),
            "local scratch\n"
        );
        assert!(run(&created, &["status", "--porcelain"]).stdout.is_empty());
        let snapshot = LocalRepository.status(created.clone()).await.unwrap();
        assert_eq!(snapshot.branch.as_deref(), Some("feature/new-chat"));
        assert!(snapshot.changes.is_empty());
        assert_eq!(
            run(&created, &["rev-parse", "HEAD"]).stdout,
            format!("{}\n", review.head.oid).as_bytes()
        );
        let entries = LocalRepository.worktrees(created.clone()).await.unwrap();
        assert!(entries.iter().any(|item| item.current
            && item.path == created
            && item.branch.as_deref() == Some("feature/new-chat")));
    });
}

#[test]
fn rejects_invalid_and_conflicting_worktree_requests_before_writing() {
    smol::block_on(async {
        let fixture = Fixture::new(true);
        for branch in ["-b", "@{-1}", "../escape", "broken name", "refs//invalid"] {
            let result = LocalRepository
                .prepare_worktree(fixture.root.clone(), fixture.request(branch, "untouched"))
                .await;
            assert_eq!(result.unwrap_err().kind, Kind::InvalidBranch);
            assert!(!fixture.sibling("untouched").exists());
        }
        assert_eq!(
            LocalRepository
                .prepare_worktree(
                    fixture.root.clone(),
                    fixture.request("main/subbranch", "untouched")
                )
                .await
                .unwrap_err()
                .kind,
            Kind::BranchExists
        );
        for destination in [
            PathBuf::from("relative"),
            fixture.root.join("inside"),
            fixture.sibling("missing-parent").join("child"),
            fixture.root.join("..").join("traversal"),
        ] {
            let request = WorktreeCreateRequest {
                branch: "new-work".to_owned(),
                destination,
            };
            assert_eq!(
                LocalRepository
                    .prepare_worktree(fixture.root.clone(), request)
                    .await
                    .unwrap_err()
                    .kind,
                Kind::InvalidPath
            );
        }
        let empty = Fixture::new(false);
        assert_eq!(
            LocalRepository
                .prepare_worktree(empty.root.clone(), empty.request("new-work", "worktree"))
                .await
                .unwrap_err()
                .kind,
            Kind::HeadUnavailable
        );
    });
}

#[test]
fn refuses_stale_head_and_destinations_occupied_after_review() {
    smol::block_on(async {
        let fixture = Fixture::new(true);
        let request = fixture.request("new-work", "checkout");
        let stale = LocalRepository
            .prepare_worktree(fixture.root.clone(), request.clone())
            .await
            .unwrap();
        run(
            &fixture.root,
            &["commit", "--allow-empty", "-qm", "Moved source"],
        );
        assert_eq!(
            LocalRepository
                .create_worktree(stale)
                .await
                .unwrap_err()
                .kind,
            Kind::HeadChanged
        );
        let reviewed = LocalRepository
            .prepare_worktree(fixture.root.clone(), request.clone())
            .await
            .unwrap();
        fs::create_dir(&request.destination).unwrap();
        fs::write(request.destination.join("keep.txt"), "keep me").unwrap();
        assert_eq!(
            LocalRepository
                .create_worktree(reviewed)
                .await
                .unwrap_err()
                .kind,
            Kind::DestinationExists
        );
        assert_eq!(
            fs::read_to_string(request.destination.join("keep.txt")).unwrap(),
            "keep me"
        );
        assert_eq!(
            run(&fixture.root, &["branch", "--list", "new-work"]).stdout,
            b""
        );
        assert_eq!(
            LocalRepository.worktrees(fixture.root).await.unwrap().len(),
            1
        );
    });
}

#[cfg(unix)]
#[test]
fn refuses_rebound_destination_and_source_symlinks() {
    use std::os::unix::fs::symlink;

    smol::block_on(async {
        let fixture = Fixture::new(true);
        let parent = fixture.sibling("selected parent");
        let elsewhere = fixture.sibling("other folder");
        fs::create_dir(&parent).unwrap();
        fs::create_dir(&elsewhere).unwrap();
        let request = WorktreeCreateRequest {
            branch: "fresh".into(),
            destination: parent.join("checkout"),
        };
        let review = LocalRepository
            .prepare_worktree(fixture.root.clone(), request)
            .await
            .unwrap();
        fs::remove_dir(&parent).unwrap();
        symlink(&elsewhere, &parent).unwrap();
        assert_eq!(
            LocalRepository
                .create_worktree(review)
                .await
                .unwrap_err()
                .kind,
            Kind::InvalidPath
        );
        assert!(!elsewhere.join("checkout").exists());
        let alias = fixture.sibling("alias");
        symlink(&fixture.root, &alias).unwrap();
        assert_eq!(
            LocalRepository.worktrees(alias).await.unwrap_err().kind,
            Kind::InvalidPath
        );
    });
}

#[cfg(unix)]
#[test]
fn skips_checkout_reference_hooks_and_external_filters() {
    use std::os::unix::fs::PermissionsExt as _;

    smol::block_on(async {
        let fixture = Fixture::new(true);
        fs::write(
            fixture.root.join(".gitattributes"),
            "*.txt filter=external\n",
        )
        .unwrap();
        run(&fixture.root, &["add", ".gitattributes"]);
        run(&fixture.root, &["commit", "-qm", "Attribute fixture"]);
        let hooks = fixture.sibling("hooks");
        fs::create_dir(&hooks).unwrap();
        let marker = fixture.sibling("ran-a-script");
        let script = format!("#!/bin/sh\nprintf invoked > '{}'\ncat\n", marker.display());
        for name in ["post-checkout", "reference-transaction", "filter"] {
            let path = hooks.join(name);
            fs::write(&path, &script).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
        }
        run(
            &fixture.root,
            &["config", "core.hooksPath", hooks.to_str().unwrap()],
        );
        run(
            &fixture.root,
            &[
                "config",
                "filter.external.smudge",
                hooks.join("filter").to_str().unwrap(),
            ],
        );
        run(
            &fixture.root,
            &["config", "filter.external.required", "true"],
        );
        let review = LocalRepository
            .prepare_worktree(
                fixture.root.clone(),
                fixture.request("isolated", "checkout"),
            )
            .await
            .unwrap();
        let checkout = LocalRepository.create_worktree(review).await.unwrap();
        assert_eq!(
            fs::read_to_string(checkout.join("tracked.txt")).unwrap(),
            "committed\n"
        );
        assert!(!marker.exists());
    });
}

#[cfg(unix)]
#[test]
fn passive_status_preserves_index_and_skips_external_configuration() {
    use std::os::unix::fs::PermissionsExt as _;

    smol::block_on(async {
        let fixture = Fixture::new(true);
        let marker = fixture.sibling("ran-a-status-script");
        let script = fixture.sibling("record-invocation");
        fs::write(
            &script,
            format!("#!/bin/sh\nprintf invoked > '{}'\ncat\n", marker.display()),
        )
        .unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir_all(fixture.root.join(".git/info")).unwrap();
        fs::write(fixture.root.join(".git/info/exclude"), "ignored.txt\n").unwrap();
        fs::write(fixture.root.join("ignored.txt"), "ignored content\n").unwrap();
        fs::write(fixture.root.join("tracked.txt"), "changed content\n").unwrap();
        let index = fs::read(fixture.root.join(".git/index")).unwrap();
        run(
            &fixture.root,
            &["config", "core.fsmonitor", script.to_str().unwrap()],
        );
        run(
            &fixture.root,
            &["config", "filter.external.clean", script.to_str().unwrap()],
        );
        let snapshot = LocalRepository.status(fixture.root.clone()).await.unwrap();
        assert_eq!(snapshot.branch.as_deref(), Some("main"));
        assert_eq!(snapshot.changes.len(), 1);
        assert_eq!(snapshot.changes[0].path, "tracked.txt");
        assert_eq!(fs::read(fixture.root.join(".git/index")).unwrap(), index);
        assert!(!marker.exists());

        fs::write(
            fixture.root.join(".gitattributes"),
            "*.txt filter=external\n",
        )
        .unwrap();
        assert_eq!(
            LocalRepository.status(fixture.root).await.unwrap_err().kind,
            Kind::Unsupported
        );
        assert!(!marker.exists());
    });
}
