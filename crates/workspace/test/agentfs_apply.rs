#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use super::{Directories, EntryIdentity, PlannedChange, apply_plan, fs, host_file, rollback};

#[test]
fn late_creation_triggers_rollback_without_overwriting_the_new_entry() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let existing = root.join("a-script");
    fs::write(&existing, "original").unwrap();
    #[cfg(unix)]
    fs::set_permissions(&existing, fs::Permissions::from_mode(0o751)).unwrap();
    let original = host_file(&existing).unwrap();
    let plan = vec![
        PlannedChange::File {
            relative: "a-script",
            original,
            replacement: b"approved".to_vec(),
        },
        PlannedChange::Directory("b-new"),
        PlannedChange::File {
            relative: "b-new/empty.txt",
            original: None,
            replacement: Vec::new(),
        },
        PlannedChange::File {
            relative: "z-conflict",
            original: None,
            replacement: b"approved".to_vec(),
        },
    ];
    fs::write(root.join("z-conflict"), "user file").unwrap();

    let mut directories =
        Directories::from([(String::new(), EntryIdentity::directory(root).unwrap())]);
    let mut applied = Vec::new();
    let error = apply_plan(root, plan, &mut directories, &mut applied).unwrap_err();
    assert_eq!(fs::read_to_string(&existing).unwrap(), "approved");
    assert_eq!(
        fs::read_to_string(root.join("z-conflict")).unwrap(),
        "user file"
    );
    assert_eq!(
        rollback(root, applied, &directories, error, || Ok(())).kind(),
        std::io::ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read_to_string(&existing).unwrap(), "original");
    #[cfg(unix)]
    assert_eq!(
        fs::metadata(existing).unwrap().permissions().mode() & 0o777,
        0o751
    );
    assert!(!root.join("b-new").exists());
}

#[test]
fn rollback_preserves_user_edits_and_reports_the_unrestored_path() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let existing = root.join("edited");
    fs::write(&existing, "original").unwrap();
    let plan = vec![PlannedChange::File {
        relative: "edited",
        original: host_file(&existing).unwrap(),
        replacement: b"approved".to_vec(),
    }];
    let mut directories =
        Directories::from([(String::new(), EntryIdentity::directory(root).unwrap())]);
    let mut applied = Vec::new();
    apply_plan(root, plan, &mut directories, &mut applied).unwrap();
    fs::write(&existing, "user edit").unwrap();

    let error = rollback(
        root,
        applied,
        &directories,
        std::io::Error::other("late failure"),
        || panic!("an incomplete rollback must not reopen the review"),
    );
    assert_eq!(fs::read_to_string(existing).unwrap(), "user edit");
    assert!(error.to_string().contains("Rollback incomplete: edited"));
}
