use std::{fs, slice, sync::Barrier, thread};

use super::*;

fn template(name: &str, body: &str) -> PromptTemplate {
    PromptTemplate {
        name: name.to_owned(),
        body: body.to_owned(),
    }
}

#[test]
fn missing_library_load_creates_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("data").join("prompts.json");
    let store = JsonPromptStore::new(path);

    assert_eq!(store.load().unwrap(), Vec::<PromptTemplate>::new());
    assert_eq!(directory.path().read_dir().unwrap().count(), 0);
}

#[test]
fn library_preserves_templates_across_restarts_and_edits() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("data").join("prompts.json");
    let created = [template("Review", "  Review {{topic}}.\nExplain risks.\n")];
    JsonPromptStore::new(path.clone())
        .save(&[], &created)
        .unwrap();

    let reopened = JsonPromptStore::new(path.clone());
    assert_eq!(reopened.load().unwrap(), created);
    let edited = [template("Summarize", "Summarize {{topic}}.")];
    reopened.save(&created, &edited).unwrap();

    let serialized: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        serialized,
        serde_json::json!({
            "version": 1,
            "templates": [{ "name": "Summarize", "body": "Summarize {{topic}}." }]
        })
    );
    assert_eq!(JsonPromptStore::new(path.clone()).load().unwrap(), edited);
    reopened.save(&edited, &[]).unwrap();
    assert_eq!(
        JsonPromptStore::new(path).load().unwrap(),
        Vec::<PromptTemplate>::new()
    );
}

#[test]
fn concurrent_writers_reject_one_stale_snapshot() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("prompts.json");
    let first_store = JsonPromptStore::new(path.clone());
    let second_store = JsonPromptStore::new(path.clone());
    let first_snapshot = first_store.load().unwrap();
    let second_snapshot = second_store.load().unwrap();
    let first = [template("First", "The first edit")];
    let second = [template("Second", "The second edit")];
    let writers = Barrier::new(2);

    let (first_result, second_result) = thread::scope(|scope| {
        let first_write = scope.spawn(|| {
            writers.wait();
            first_store.save(&first_snapshot, &first)
        });
        let second_write = scope.spawn(|| {
            writers.wait();
            second_store.save(&second_snapshot, &second)
        });
        (first_write.join().unwrap(), second_write.join().unwrap())
    });

    let saved = JsonPromptStore::new(path).load().unwrap();
    if first_result.is_ok() {
        assert_eq!(second_result, Err(PromptStoreError::Conflict));
        assert_eq!(saved, first);
    } else {
        assert_eq!(first_result, Err(PromptStoreError::Conflict));
        assert_eq!(second_result, Ok(()));
        assert_eq!(saved, second);
    }
}

#[test]
fn unreadable_library_contents_survive_save_attempts() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("prompts.json");
    let store = JsonPromptStore::new(path.clone());
    let new_prompt = [template("New", "New template")];
    let cases = [
        ("{ broken", PromptStoreError::InvalidData),
        (
            r#"{"version":1,"templates":[{"name":"Blank","body":" "}]}"#,
            PromptStoreError::InvalidData,
        ),
        (
            r#"{"version":1,"templates":[{"name":"Name","body":"Text","unknown":"secret"}]}"#,
            PromptStoreError::InvalidData,
        ),
        (
            r#"{"version":2,"future_field":"secret"}"#,
            PromptStoreError::UnsupportedVersion,
        ),
    ];

    for (contents, error) in cases {
        fs::write(&path, contents).unwrap();
        assert_eq!(store.load(), Err(error));
        assert_eq!(store.save(&[], &new_prompt), Err(error));
        assert_eq!(fs::read_to_string(&path).unwrap(), contents);
    }
}

#[test]
fn invalid_templates_leave_the_current_library_intact() {
    let directory = tempfile::tempdir().unwrap();
    let store = JsonPromptStore::new(directory.path().join("prompts.json"));
    let max_length = "é".repeat(PromptTemplate::MAX_NAME_CHARS);
    let existing = [template(&max_length, "Body")];
    store.save(&[], &existing).unwrap();

    for name in [
        "",
        " Name",
        "Name ",
        "First\nSecond",
        "First\u{2028}Second",
        &format!("{max_length}é"),
    ] {
        assert_eq!(
            store.save(&existing, slice::from_ref(&template(name, "Body"))),
            Err(PromptStoreError::InvalidName)
        );
    }
    assert_eq!(
        store.save(&existing, &[template("Name", " \t\n")]),
        Err(PromptStoreError::EmptyBody)
    );
    assert_eq!(
        store.save(
            &existing,
            &[template("Édit", "First"), template("édit", "Second")]
        ),
        Err(PromptStoreError::DuplicateName)
    );
    assert_eq!(store.load().unwrap(), existing);
}

#[cfg(unix)]
#[test]
fn written_files_are_private() {
    use std::os::unix::fs::PermissionsExt as _;

    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("prompts.json");
    let store = JsonPromptStore::new(path.clone());
    store.save(&[], &[template("Name", "Body")]).unwrap();

    for file in [path, directory.path().join("prompts.json.lock")] {
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o077, 0);
    }
}
