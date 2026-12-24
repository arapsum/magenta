use std::{fs, process::Command};

use magenta_core::{RepositoryAccess, RepositoryBranchDiff, RepositoryChangeKind};
use tempfile::TempDir;

use super::*;
use crate::LocalRepository;

fn git_fixture(root: &Path, args: &[&str]) -> Vec<u8> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "-c",
            "user.name=Magenta Test",
            "-c",
            "user.email=magenta@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn new_repository() -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    git_fixture(directory.path(), &["init", "-q", "-b", "main"]);
    directory
}

fn commit_all(root: &Path, message: &str) {
    git_fixture(root, &["add", "-A"]);
    git_fixture(root, &["commit", "-qm", message]);
}

fn branch_text(diff: RepositoryBranchDiff) -> String {
    match diff {
        RepositoryBranchDiff::Text(text) => text,
        other => panic!("expected a patch, got {other:?}"),
    }
}

#[test]
fn divergent_branch_diff_uses_committed_merge_base_and_pinned_head() {
    smol::block_on(async {
        let directory = new_repository();
        let root = directory.path();
        fs::write(root.join("shared.txt"), "ancestor\n").unwrap();
        commit_all(root, "Common ancestor");
        let ancestor = git_fixture(root, &["rev-parse", "HEAD"]);
        git_fixture(root, &["branch", "feature/review"]);
        fs::write(root.join("shared.txt"), "base branch\n").unwrap();
        fs::write(root.join("base-only.txt"), "base only\n").unwrap();
        commit_all(root, "Advance base independently");
        git_fixture(root, &["checkout", "-q", "feature/review"]);
        fs::write(root.join("shared.txt"), "committed on feature\n").unwrap();
        commit_all(root, "Advance feature");

        fs::write(root.join("shared.txt"), "staged locally\n").unwrap();
        git_fixture(root, &["add", "shared.txt"]);
        fs::write(root.join("shared.txt"), "unstaged locally\n").unwrap();
        fs::write(root.join("local.txt"), "untracked\n").unwrap();
        let index_before = fs::read(root.join(".git/index")).unwrap();
        let refs_before = git_fixture(root, &["show-ref", "--head"]);

        let repo = LocalRepository;
        assert_eq!(
            repo.local_branches(root.into()).await.unwrap(),
            ["feature/review", "main"]
        );
        let snapshot = repo
            .branch_changes(root.into(), "main".into())
            .await
            .unwrap();
        assert_eq!(
            snapshot.comparison.merge_base_oid,
            String::from_utf8(ancestor).unwrap().trim()
        );
        assert_ne!(
            snapshot.comparison.merge_base_oid,
            snapshot.comparison.base_oid
        );
        assert_eq!(snapshot.files.len(), 1);
        let file = &snapshot.files[0];
        assert_eq!(file.path, Path::new("shared.txt"));
        assert_eq!(file.kind, RepositoryChangeKind::Modified);
        let commits = repo
            .branch_commit_summaries(root.into(), snapshot.comparison.clone())
            .await
            .unwrap();
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].oid, snapshot.comparison.head_oid);
        assert_eq!(commits[0].summary, "Advance feature");

        let patch = branch_text(
            repo.branch_diff(root.into(), snapshot.comparison.clone(), file.clone())
                .await
                .unwrap(),
        );
        assert!(patch.contains("-ancestor\n+committed on feature\n"));
        assert!(!patch.contains("locally"));
        assert_eq!(fs::read(root.join(".git/index")).unwrap(), index_before);
        assert_eq!(git_fixture(root, &["show-ref", "--head"]), refs_before);
        assert_eq!(
            fs::read_to_string(root.join("shared.txt")).unwrap(),
            "unstaged locally\n"
        );

        commit_all(root, "Advance HEAD again");
        assert_eq!(
            repo.branch_commit_summaries(root.into(), snapshot.comparison.clone())
                .await
                .unwrap(),
            commits,
        );
        let pinned_patch = branch_text(
            repo.branch_diff(root.into(), snapshot.comparison, file.clone())
                .await
                .unwrap(),
        );
        assert_eq!(pinned_patch, patch);
        let updated = repo
            .branch_changes(root.into(), "main".into())
            .await
            .unwrap();
        assert!(
            updated
                .files
                .iter()
                .any(|file| file.path == Path::new("local.txt"))
        );
    });
}

#[test]
fn branch_changes_report_renames_binary_files_and_literal_paths() {
    let directory = new_repository();
    let root = directory.path();
    fs::write(root.join("old name.txt"), "same content\n").unwrap();
    fs::write(root.join("folder"), "original file\n").unwrap();
    commit_all(root, "Base files");
    git_fixture(root, &["checkout", "-qb", "feature"]);
    fs::rename(root.join("old name.txt"), root.join("[renamed].txt")).unwrap();
    fs::write(root.join("bytes.dat"), b"\0binary").unwrap();
    fs::write(root.join("r.txt"), "unrelated path\n").unwrap();
    fs::remove_file(root.join("folder")).unwrap();
    fs::create_dir(root.join("folder")).unwrap();
    fs::write(root.join("folder/nested.txt"), "nested file\n").unwrap();
    commit_all(root, "Changes on feature");
    git_fixture(root, &["checkout", "-q", "--detach", "HEAD"]);

    let snapshot = branch_changes(root, "main").unwrap();
    let find = |name| {
        snapshot
            .files
            .iter()
            .find(|file| file.path == Path::new(name))
            .unwrap()
    };
    let renamed = find("[renamed].txt");
    assert_eq!(renamed.kind, RepositoryChangeKind::Renamed);
    assert_eq!(
        renamed.original_path.as_deref(),
        Some(Path::new("old name.txt"))
    );
    let patch = branch_text(branch_diff(root, &snapshot.comparison, renamed).unwrap());
    assert!(patch.contains("rename from old name.txt\nrename to [renamed].txt\n"));
    assert!(!patch.contains("unrelated path"));
    assert_eq!(
        branch_diff(root, &snapshot.comparison, find("bytes.dat")).unwrap(),
        RepositoryBranchDiff::Binary
    );
    let deleted = branch_text(branch_diff(root, &snapshot.comparison, find("folder")).unwrap());
    assert!(deleted.contains("-original file"));
    assert!(!deleted.contains("nested file"));
}

#[test]
fn branch_comparison_reports_unborn_invalid_and_unrelated_history() {
    let directory = new_repository();
    let root = directory.path();
    assert_eq!(local_branches(root).unwrap(), Vec::<String>::new());
    assert!(branch_changes(root, "main").is_err());
    fs::write(root.join("base.txt"), "base\n").unwrap();
    commit_all(root, "Base history");
    git_fixture(root, &["tag", "tag-only"]);
    for invalid in ["tag-only", "main^", "refs/heads/main", "--all"] {
        assert!(
            branch_changes(root, invalid).is_err(),
            "accepted {invalid:?}"
        );
    }
    let identical = branch_changes(root, "main").unwrap();
    assert_eq!(identical.files, []);
    git_fixture(root, &["checkout", "-q", "--orphan", "independent"]);
    commit_all(root, "Unrelated history");
    let error = branch_changes(root, "main").unwrap_err();
    assert!(error.source.to_string().contains("no common commit"));
}
