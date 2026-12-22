use std::fs;

use super::*;

#[test]
fn context_reads_are_bounded_and_reject_protected_files() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    fs::write(root.join("source.txt"), "project text").unwrap();
    assert_eq!(read_document(&root, "source.txt").unwrap(), "project text");
    fs::write(root.join(".env.local"), "protected").unwrap();
    assert_eq!(
        read_document(&root, ".env.local").unwrap_err().kind(),
        io::ErrorKind::PermissionDenied
    );
    assert!(read_document(&root, "../source.txt").is_err());
    fs::create_dir(root.join(".git")).unwrap();
    fs::write(root.join(".git/config"), "internal").unwrap();
    assert!(read_document(&root, ".git/config").is_err());
    fs::write(root.join("binary"), [0, 65, 66]).unwrap();
    assert!(read_document(&root, "binary").is_err());
    File::create(root.join("large.txt"))
        .unwrap()
        .set_len(path::MAX_FILE_BYTES + 1)
        .unwrap();
    assert!(read_document(&root, "large.txt").is_err());
}

#[cfg(unix)]
#[test]
fn context_reads_reject_file_and_directory_symlinks() {
    use std::os::unix::fs::symlink;

    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap().join("project");
    fs::create_dir(&root).unwrap();
    let outside = root.with_file_name("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("source.txt"), "outside workspace").unwrap();
    symlink(outside.join("source.txt"), root.join("file-link")).unwrap();
    assert!(read_document(&root, "file-link").is_err());
    symlink(outside, root.join("directory-link")).unwrap();
    assert!(read_document(&root, "directory-link/source.txt").is_err());
    fs::write(root.join(".env"), "protected").unwrap();
    symlink(root.join(".env"), root.join("alias")).unwrap();
    assert!(read_document(&root, "alias").is_err());
}
