use std::fs;

use magenta_core::{RepositoryAccess, RepositoryChangeKind};
use tempfile::TempDir;

use super::*;
use crate::LocalRepository;

fn fixture(root: &Path, args: &[&str]) -> Vec<u8> {
    let output = git_output(
        local_git(root)
            .args([
                "-c",
                "user.name=Kai Rivera",
                "-c",
                "user.email=kai@example.invalid",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args),
    )
    .unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn repository() -> TempDir {
    let directory = tempfile::tempdir().unwrap();
    fixture(directory.path(), &["init", "-q", "-b", "main"]);
    directory
}

fn commit_all(root: &Path, summary: &str, body: &str) -> String {
    fixture(root, &["add", "--all"]);
    fixture(root, &["commit", "-qm", summary, "-m", body]);
    parse_oid(&fixture(root, &["rev-parse", "HEAD"])).unwrap()
}

fn text(diff: RepositoryBranchDiff) -> String {
    match diff {
        RepositoryBranchDiff::Text(text) => text,
        other => panic!("expected a patch, got {other:?}"),
    }
}

#[test]
fn history_follows_renames_and_reviews_pinned_commits_without_touching_the_checkout() {
    let directory = repository();
    let root = directory.path();
    let old = "old [route].txt";
    let current = "new [route].txt";
    fs::write(root.join(old), "initial route\n").unwrap();
    let initial = commit_all(root, "Add routing", "Describe the initial routes.");
    fs::write(root.join("new r.txt"), "an unrelated file\n").unwrap();
    commit_all(
        root,
        "Unrelated changes",
        "The literal path only matches one file.",
    );
    fs::rename(root.join(old), root.join(current)).unwrap();
    let renamed = commit_all(
        root,
        "Rename the route",
        "Move the route without editing it.",
    );
    fs::write(root.join(current), "new route\n").unwrap();
    fs::write(root.join("encoded.dat"), b"\0binary\x01").unwrap();
    let update = commit_all(root, "Update the route", "Release notes: routing defaults.");

    let repo = LocalRepository;
    let snapshot = smol::block_on(repo.commit_history(root.into(), Some(current.into()))).unwrap();
    assert_eq!(snapshot.head_oid.as_deref(), Some(update.as_str()));
    assert_eq!(
        snapshot
            .commits
            .iter()
            .map(|commit| commit.oid.as_str())
            .collect::<Vec<_>>(),
        [&update, &renamed, &initial],
    );
    assert_eq!(snapshot.commits[0].author, "Kai Rivera");
    assert_eq!(snapshot.commits[0].author_email, "kai@example.invalid");
    assert_eq!(snapshot.commits[0].summary, "Update the route");
    assert!(snapshot.commits[0].message.contains("routing defaults"));
    assert!(!snapshot.has_more);
    assert_eq!(snapshot.commits[0].authored_at.0 % 1000, 0);

    let renamed_files = changes(root, &renamed).unwrap();
    assert_eq!(renamed_files.files.len(), 1);
    let file = &renamed_files.files[0];
    assert_eq!(file.path, Path::new(current));
    assert_eq!(file.original_path.as_deref(), Some(Path::new(old)));
    assert_eq!(file.kind, RepositoryChangeKind::Renamed);
    assert!(text(diff(root, &renamed, file).unwrap()).contains("rename from old [route].txt"));

    let initial_files = changes(root, &initial).unwrap();
    assert_eq!(initial_files.parent_oid, None);
    assert_eq!(initial_files.files[0].kind, RepositoryChangeKind::Added);
    let initial_diff = text(diff(root, &initial, &initial_files.files[0]).unwrap());
    assert!(initial_diff.contains("--- /dev/null\n"));
    assert!(initial_diff.contains("+initial route\n"));

    let updated_files = changes(root, &update).unwrap();
    assert_eq!(updated_files.parent_oid.as_deref(), Some(renamed.as_str()));
    let file = updated_files
        .files
        .iter()
        .find(|file| file.path == Path::new(current))
        .unwrap();
    let patch =
        text(smol::block_on(repo.commit_diff(root.into(), update.clone(), file.clone())).unwrap());
    assert!(patch.contains("-initial route\n+new route\n"));
    assert_eq!(
        diff(root, &update, &updated_files.files[0]).unwrap(),
        RepositoryBranchDiff::Binary,
    );

    fs::write(root.join("later.txt"), "later\n").unwrap();
    let new_head = commit_all(
        root,
        "Advance HEAD",
        "Leave the reviewed commit in history.",
    );
    fs::write(root.join(current), "staged route\n").unwrap();
    fixture(root, &["add", "--", current]);
    fs::write(root.join(current), "unstaged route\n").unwrap();
    fs::write(root.join(".gitattributes"), "*.txt -diff\n").unwrap();
    fs::write(root.join(".git/info/attributes"), "*.txt -diff\n").unwrap();
    let index = fs::read(root.join(".git/index")).unwrap();
    let refs = fixture(root, &["show-ref", "--head"]);

    let browsed = smol::block_on(repo.commit_history(root.into(), None)).unwrap();
    assert_eq!(browsed.head_oid, Some(new_head));
    assert_eq!(browsed.commits.len(), 5);
    assert_eq!(
        smol::block_on(repo.commit_changes(root.into(), update.clone())).unwrap(),
        updated_files
    );
    assert_eq!(text(diff(root, &update, file).unwrap()), patch);
    assert_eq!(fs::read(root.join(".git/index")).unwrap(), index);
    assert_eq!(fixture(root, &["show-ref", "--head"]), refs);
    assert_eq!(
        fs::read_to_string(root.join(current)).unwrap(),
        "unstaged route\n"
    );
}

#[test]
fn merge_changes_are_relative_to_the_first_parent_in_a_linked_worktree() {
    let directory = repository();
    let root = directory.path();
    fs::write(root.join("base.txt"), "shared\n").unwrap();
    commit_all(root, "Initialize", "Shared history.");
    fixture(root, &["branch", "topic"]);
    fs::write(root.join("main.txt"), "main side\n").unwrap();
    let first_parent = commit_all(root, "Main change", "First parent.");

    let linked = tempfile::tempdir().unwrap();
    let path = linked.path().join("linked");
    fixture(root, &["worktree", "add", path.to_str().unwrap(), "topic"]);
    fs::write(path.join("topic.txt"), "topic side\n").unwrap();
    commit_all(&path, "Topic change", "Second parent.");
    fixture(root, &["merge", "--no-ff", "-m", "Merge topic", "topic"]);
    let merge = parse_oid(&fixture(root, &["rev-parse", "HEAD"])).unwrap();
    fixture(&path, &["checkout", "--detach", &merge]);

    let history = history(&path, None).unwrap();
    assert_eq!(history.head_oid, Some(merge.clone()));
    let changes = changes(&path, &merge).unwrap();
    assert_eq!(changes.parent_oid, Some(first_parent));
    assert_eq!(changes.files.len(), 1);
    assert_eq!(changes.files[0].path, Path::new("topic.txt"));
    assert!(text(diff(&path, &merge, &changes.files[0]).unwrap()).contains("+topic side\n"));
}

#[test]
fn history_handles_unborn_empty_and_shallow_repositories() {
    let directory = repository();
    let root = directory.path();
    let empty = history(root, None).unwrap();
    assert_eq!(empty.head_oid, None);
    assert!(empty.commits.is_empty());
    assert!(history(root, Some(Path::new("../outside"))).is_err());
    assert!(history(root, Some(Path::new(".git/config"))).is_err());
    let subdirectory = root.join("nested");
    fs::create_dir(&subdirectory).unwrap();
    assert_eq!(
        history(&subdirectory, None).unwrap_err().kind,
        RepositoryErrorKind::WorkspaceIsNotRepositoryRoot,
    );

    fs::write(root.join("present.txt"), "initial\n").unwrap();
    let initial = commit_all(root, "Initialize shallow history", "First commit.");
    fixture(
        root,
        &["commit", "--allow-empty", "-qm", "Record an empty commit"],
    );
    let head = parse_oid(&fixture(root, &["rev-parse", "HEAD"])).unwrap();
    assert!(changes(root, &head).unwrap().files.is_empty());
    assert!(changes(root, "HEAD").is_err());
    assert!(changes(root, &head[..12]).is_err());
    assert!(
        history(root, Some(Path::new("missing.txt")))
            .unwrap()
            .commits
            .is_empty()
    );

    fs::write(root.join(".git/shallow"), format!("{head}\n")).unwrap();
    let parent_object = root
        .join(".git/objects")
        .join(&initial[..2])
        .join(&initial[2..]);
    fs::remove_file(parent_object).unwrap();
    let shallow = history(root, None).unwrap();
    assert_eq!(shallow.commits.len(), 1);
    assert_eq!(shallow.commits[0].oid, head);
    assert!(changes(root, &head).is_err());
}

#[cfg(unix)]
#[test]
fn commit_paths_preserve_delimiters_and_non_utf8_bytes() {
    use std::{ffi::OsStr, os::unix::ffi::OsStrExt as _};

    let directory = repository();
    let root = directory.path();
    let path = Path::new(OsStr::from_bytes(b"--[literal]\n\xff.txt"));
    fs::write(root.join(path), "committed contents\n").unwrap();
    let oid = commit_all(
        root,
        "Add unusual file",
        "NUL-delimited paths stay literal.",
    );
    let selected = changes(root, &oid).unwrap();
    assert_eq!(selected.files[0].path, path);
    assert_eq!(history(root, Some(path)).unwrap().commits[0].oid, oid);
    let patch = text(diff(root, &oid, &selected.files[0]).unwrap());
    assert!(patch.contains("+committed contents\n"));
}

#[cfg(unix)]
#[test]
fn commit_diff_preserves_both_halves_of_a_type_change() {
    let directory = repository();
    let root = directory.path();
    let file = root.join("route.txt");
    fs::write(&file, "plain text\n").unwrap();
    commit_all(root, "Add a route file", "Start with plain text.");
    fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink("elsewhere.txt", &file).unwrap();
    let oid = commit_all(
        root,
        "Link to the shared route",
        "A symlink replaces the regular file.",
    );
    let changes = changes(root, &oid).unwrap();
    assert_eq!(changes.files.len(), 1);
    let patch = text(diff(root, &oid, &changes.files[0]).unwrap());
    assert!(patch.contains("-plain text\n"));
    assert!(patch.contains("+elsewhere.txt\n"));
    assert!(patch.contains("new file mode 120000"));
}
