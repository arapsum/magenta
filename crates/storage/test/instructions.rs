use super::*;

#[test]
fn instructions_are_private_and_scoped_by_project_across_restarts() {
    let tmp = tempfile::tempdir().unwrap();
    let first = tmp.path().join("first");
    let second = tmp.path().join("second");
    std::fs::create_dir(&first).unwrap();
    let untrusted = first.join("instructions.txt");
    std::fs::write(&untrusted, "Checkout text").unwrap();
    let new_store = || TursoAgentDatabase::new(tmp.path().join("profile"));
    let store = new_store();
    assert!(store.load_instructions(&first).unwrap().is_empty());
    let text = "Check tests.\nUse Unicode →.";
    store.save_instructions(&first, "", text).unwrap();
    assert_eq!(new_store().load_instructions(&first).unwrap(), text);
    assert_eq!(
        std::fs::read_to_string(&untrusted).unwrap(),
        "Checkout text"
    );
    assert!(store.load_instructions(&second).unwrap().is_empty());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let file = store
            .database_path(&first)
            .with_file_name("instructions.txt");
        assert_eq!(
            std::fs::metadata(file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    store.save_instructions(&first, text, "").unwrap();
    assert!(new_store().load_instructions(&first).unwrap().is_empty());
}

#[test]
fn invalid_or_stale_instructions_cannot_replace_a_saved_edit() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let store = TursoAgentDatabase::new(root.join("profile"));
    store.save_instructions(root, "", "Saved").unwrap();
    assert_eq!(
        store.save_instructions(root, "", "Later").unwrap_err().kind,
        StorageErrorKind::Conflict
    );
    let oversized = "a".repeat(MAX_PROJECT_INSTRUCTION_BYTES + 1);
    for invalid in ["nul\0byte", &oversized] {
        assert_eq!(
            store
                .save_instructions(root, "Saved", invalid)
                .unwrap_err()
                .kind,
            StorageErrorKind::InvalidData
        );
    }
    assert_eq!(store.load_instructions(root).unwrap(), "Saved");
    let file = store.database_path(root).with_file_name("instructions.txt");
    std::fs::write(&file, &oversized).unwrap();
    assert!(store.load_instructions(root).is_err());
    assert!(store.save_instructions(root, "Saved", "").is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), oversized);
}
