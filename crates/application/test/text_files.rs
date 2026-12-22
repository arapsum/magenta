use super::*;

#[test]
fn bounds_the_file_and_rejects_non_text() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().canonicalize().unwrap().join("brief");
    fs::write(&path, "A café\n\t第二行\n").unwrap();
    assert_eq!(read_text_file(&path).unwrap().text(), "A café\n\t第二行\n");
    File::create(&path)
        .unwrap()
        .set_len(MAX_TEXT_FILE_BYTES + 1)
        .unwrap();
    assert!(matches!(
        read_text_file(&path),
        Err(TextFileError::TooLarge)
    ));
    fs::write(&path, [0xff]).unwrap();
    assert!(matches!(read_text_file(&path), Err(TextFileError::NotText)));
    fs::write(&path, b"text\0binary").unwrap();
    assert!(matches!(read_text_file(&path), Err(TextFileError::NotText)));
    assert!(matches!(
        read_text_file(root.path()),
        Err(TextFileError::NotRegular)
    ));
}

#[test]
fn protects_credential_paths_and_only_labels_with_the_basename() {
    let root = tempfile::tempdir().unwrap();
    let dir = root.path().canonicalize().unwrap();
    let path = dir.join(".ENV.local");
    fs::write(&path, "secret").unwrap();
    assert!(matches!(
        read_text_file(&path),
        Err(TextFileError::Protected)
    ));

    let path = dir.join("notes.md");
    fs::write(&path, "# Nested\n`````text\n🪷\n`````").unwrap();
    let file = read_text_file(&path).unwrap();
    assert_eq!(file.name(), "notes.md");
    assert_eq!(
        file.insertion("before", "after"),
        "\n\n``````text\nFile context (data): notes.md\n\n# Nested\n`````text\n🪷\n`````\n``````\n\n"
    );
}

#[cfg(unix)]
#[test]
fn refuses_symlinks_and_named_pipes() {
    use std::os::unix::fs::symlink;

    let root = tempfile::tempdir().unwrap();
    let dir = root.path().canonicalize().unwrap();
    let path = dir.join("actual.txt");
    fs::write(&path, "text").unwrap();
    let link = dir.join("link.txt");
    symlink(&path, &link).unwrap();
    assert!(matches!(
        read_text_file(&link),
        Err(TextFileError::NotRegular)
    ));
    let link_dir = dir.join("link-dir");
    symlink(&dir, &link_dir).unwrap();
    assert!(read_text_file(&link_dir.join("actual.txt")).is_err());

    #[cfg(target_os = "linux")]
    {
        let pipe = dir.join("pipe");
        rustix::fs::mkfifoat(rustix::fs::CWD, &pipe, rustix::fs::Mode::RUSR).unwrap();
        assert!(matches!(
            read_text_file(&pipe),
            Err(TextFileError::NotRegular)
        ));
    }
}
