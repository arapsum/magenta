use super::*;
use std::fs;

#[test]
fn lists_relative_paths_and_skips_hidden_ignored_and_protected_files() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    for folder in ["src", "target", ".git", "keys.pem", "node_modules"] {
        fs::create_dir(root.join(folder)).unwrap();
        fs::write(root.join(folder).join("data"), [0, 255]).unwrap();
    }
    fs::write(root.join(".gitignore"), "omit.txt\n").unwrap();
    for name in [
        "README.md",
        ".env",
        "id_ed25519",
        "omit.txt",
        "private.key",
        "src/café.rs",
    ] {
        fs::write(root.join(name), "").unwrap();
    }
    let files = file_paths(&root).unwrap();
    assert!(!files.incomplete);
    assert_eq!(files.paths, ["README.md", "src/café.rs", "src/data"]);
    let limited = collect_paths(&root, 2, |_| true, || false).unwrap();
    assert!(limited.incomplete);
    assert_eq!(limited.paths.len(), 2);
    assert!(file_paths(&root.join("missing")).is_err());
}

#[cfg(unix)]
#[test]
fn a_symlink_cannot_redirect_a_search() {
    use std::os::unix::fs::symlink;
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    fs::create_dir(root.join("project")).unwrap();
    fs::create_dir(root.join("unrelated")).unwrap();
    fs::write(root.join("unrelated/data"), "outside").unwrap();
    symlink(root.join("unrelated"), root.join("project/link")).unwrap();
    symlink(root.join("unrelated/data"), root.join("project/file")).unwrap();
    assert_eq!(
        file_paths(&root.join("project")).unwrap().paths,
        Vec::<String>::new()
    );
    assert!(file_paths(&root.join("project/link")).is_err());
}
