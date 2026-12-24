use std::{fmt::Write as _, path::Path, process::Command};

use super::*;

const FILE: &str = "changes [one].txt";

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    String::from_utf8(output.stdout).unwrap()
}

fn fixture() -> (tempfile::TempDir, String, String) {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    git(root, &["init", "--quiet"]);
    git(root, &["config", "user.name", "Magenta Test"]);
    git(root, &["config", "user.email", "test@example.invalid"]);
    let base = (1..=34).fold(String::new(), |mut body, line| {
        writeln!(body, "Line {line}").unwrap();
        body
    });
    let edited = base
        .replace("Line 2\n", "First edit\nInserted line\n")
        .replace("Line 31\n", "Second edit\n");
    fs::write(root.join(FILE), &base).unwrap();
    fs::write(root.join("another.txt"), "original\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "--quiet", "--no-gpg-sign", "-m", "base"]);
    fs::write(root.join(FILE), &edited).unwrap();
    (temp, base, edited)
}

#[test]
fn moves_one_hunk_in_each_direction_even_with_offsets_and_split_index() {
    let (temp, base, edited) = fixture();
    let root = temp.path();
    fs::write(root.join("another.txt"), "staged separately\n").unwrap();
    git(root, &["add", "another.txt"]);
    git(root, &["update-index", "--split-index"]);

    let unstaged = diff(root, FILE, RepositoryDiffArea::Unstaged).unwrap();
    assert!(unstaged.hunk_staging);
    assert_eq!(unstaged.unified_diff.matches("\n@@ ").count(), 2);
    apply_hunk(root, &unstaged, 1).unwrap();
    assert_eq!(
        git(root, &["show", &format!(":{FILE}")]),
        base.replace("Line 31\n", "Second edit\n"),
    );
    assert_eq!(fs::read_to_string(root.join(FILE)).unwrap(), edited);
    assert_eq!(git(root, &["show", ":another.txt"]), "staged separately\n");

    let unstaged = diff(root, FILE, RepositoryDiffArea::Unstaged).unwrap();
    apply_hunk(root, &unstaged, 0).unwrap();
    let staged = diff(root, FILE, RepositoryDiffArea::Staged).unwrap();
    assert_eq!(staged.unified_diff.matches("\n@@ ").count(), 2);
    apply_hunk(root, &staged, 1).unwrap();
    assert_eq!(
        git(root, &["show", &format!(":{FILE}")]),
        base.replace("Line 2\n", "First edit\nInserted line\n"),
    );
    assert_eq!(fs::read_to_string(root.join(FILE)).unwrap(), edited);
    assert_eq!(git(root, &["show", ":another.txt"]), "staged separately\n");
}

#[test]
fn rejects_stale_or_injected_patches_and_respects_a_held_index_lock() {
    let (temp, base, edited) = fixture();
    let root = temp.path();
    let reviewed = diff(root, FILE, RepositoryDiffArea::Unstaged).unwrap();

    let mut injected = reviewed.clone();
    injected
        .unified_diff
        .push_str("\ndiff --git a/another.txt b/another.txt\n");
    assert_eq!(
        apply_hunk(root, &injected, 0).unwrap_err().kind,
        RepositoryErrorKind::Conflict,
    );

    let mut wrong_area = reviewed.clone();
    wrong_area.area = RepositoryDiffArea::Staged;
    assert_eq!(
        apply_hunk(root, &wrong_area, 0).unwrap_err().kind,
        RepositoryErrorKind::Conflict,
    );

    fs::write(root.join(FILE), format!("{edited}Later edit\n")).unwrap();
    assert_eq!(
        apply_hunk(root, &reviewed, 0).unwrap_err().kind,
        RepositoryErrorKind::Conflict,
    );
    fs::write(root.join(FILE), &edited).unwrap();
    assert_eq!(
        apply_hunk(root, &reviewed, 99).unwrap_err().kind,
        RepositoryErrorKind::Unsupported,
    );

    let lock = root.join(".git/index.lock");
    fs::write(&lock, "owned by another writer").unwrap();
    assert_eq!(
        apply_hunk(root, &reviewed, 0).unwrap_err().kind,
        RepositoryErrorKind::Conflict,
    );
    assert_eq!(fs::read_to_string(lock).unwrap(), "owned by another writer");
    assert_eq!(git(root, &["show", &format!(":{FILE}")]), base);
    assert_eq!(git(root, &["show", ":another.txt"]), "original\n");
}

#[cfg(unix)]
#[test]
fn hunk_reads_and_writes_never_invoke_filters_or_index_hooks() {
    use std::os::unix::fs::PermissionsExt as _;

    let (temp, _, _) = fixture();
    let root = temp.path();
    let reviewed = diff(root, FILE, RepositoryDiffArea::Unstaged).unwrap();
    let hook = root.join(".git/hooks/post-index-change");
    fs::write(&hook, "#!/bin/sh\ntouch hook-ran\n").unwrap();
    fs::set_permissions(hook, fs::Permissions::from_mode(0o755)).unwrap();
    apply_hunk(root, &reviewed, 0).unwrap();
    assert!(!root.join("hook-ran").exists());

    let reviewed = diff(root, FILE, RepositoryDiffArea::Unstaged).unwrap();
    fs::write(root.join(".gitattributes"), "*.txt filter=local\n").unwrap();
    git(
        root,
        &["config", "filter.local.clean", "touch filter-ran; cat"],
    );
    assert_eq!(
        apply_hunk(root, &reviewed, 0).unwrap_err().kind,
        RepositoryErrorKind::Unsupported,
    );
    assert!(!root.join("filter-ran").exists());
    assert!(!root.join("hook-ran").exists());
    assert!(!root.join(".git/index.lock").exists());
}

#[test]
fn updates_only_the_selected_linked_worktree_index() {
    let (main, base, edited) = fixture();
    let linked = tempfile::tempdir().unwrap();
    let root = linked.path();
    git(
        main.path(),
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "linked-review",
            root.to_str().unwrap(),
        ],
    );
    fs::write(root.join(FILE), &edited).unwrap();
    let reviewed = diff(root, FILE, RepositoryDiffArea::Unstaged).unwrap();
    apply_hunk(root, &reviewed, 0).unwrap();

    assert_eq!(git(main.path(), &["show", &format!(":{FILE}")]), base);
    assert_eq!(
        git(root, &["show", &format!(":{FILE}")]),
        base.replace("Line 2\n", "First edit\nInserted line\n"),
    );
    assert_eq!(fs::read_to_string(root.join(FILE)).unwrap(), edited);
}

#[cfg(unix)]
#[test]
fn untracked_symbolic_links_do_not_expose_target_contents() {
    let (temp, _, _) = fixture();
    let outside = tempfile::tempdir().unwrap();
    let target = outside.path().join("outside.txt");
    fs::write(&target, "Outside project text").unwrap();
    std::os::unix::fs::symlink(&target, temp.path().join("link.txt")).unwrap();

    let review = diff(temp.path(), "link.txt", RepositoryDiffArea::Unstaged).unwrap();
    assert!(review.binary);
    assert!(review.unified_diff.is_empty());
    assert!(!review.hunk_staging);
}

#[test]
fn conflicting_paths_keep_the_combined_read_only_preview() {
    let (temp, _, _) = fixture();
    let root = temp.path();
    git(root, &["branch", "other"]);
    fs::write(root.join(FILE), "current branch\n").unwrap();
    git(root, &["commit", "-qam", "current"]);
    let current = git(root, &["branch", "--show-current"]);
    git(root, &["checkout", "-q", "other"]);
    fs::write(root.join(FILE), "other branch\n").unwrap();
    git(root, &["commit", "-qam", "other"]);
    let merge = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["merge", current.trim()])
        .output()
        .unwrap();
    assert!(!merge.status.success());

    let review = diff(root, FILE, RepositoryDiffArea::Unstaged).unwrap();
    assert!(review.unified_diff.contains("current branch"));
    assert!(review.unified_diff.contains("other branch"));
    assert!(!review.hunk_staging);
    assert_eq!(
        apply_hunk(root, &review, 0).unwrap_err().kind,
        RepositoryErrorKind::Unsupported,
    );
}
