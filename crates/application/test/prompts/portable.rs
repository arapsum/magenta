use super::*;
use serde_json::json;

fn template(name: &str, body: &str) -> PromptTemplate {
    PromptTemplate {
        name: name.to_owned(),
        body: body.to_owned(),
    }
}

#[test]
fn portable_round_trip_preserves_source_variables_and_never_replaces_a_file() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("prompts.json");
    let original = [template("Résumé", "  Explain {{topic}}.\n")];
    save_prompt_library(&path, &original).unwrap();
    assert_eq!(read_prompt_library(&path).unwrap(), original);
    let before = fs::read(&path).unwrap();
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&before).unwrap(),
        json!({
            "format": "magenta.prompt-library",
            "version": 1,
            "templates": [{ "name": "Résumé", "body": "  Explain {{topic}}.\n" }],
        })
    );
    assert_eq!(
        save_prompt_library(&path, &[]),
        Err(PromptLibraryFileError::AlreadyExists)
    );
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn portable_input_rejects_other_formats_fields_versions_duplicates_and_invalid_prompts() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("prompts.json");
    for (text, expected) in [
        (
            r#"{"format":"magenta.transcript","version":1,"templates":[]}"#,
            PromptLibraryFileError::InvalidFormat,
        ),
        (
            r#"{"format":"magenta.prompt-library","version":2,"templates":[]}"#,
            PromptLibraryFileError::Version,
        ),
        (
            r#"{"format":"magenta.prompt-library","version":1,"templates":[],"session":"secret"}"#,
            PromptLibraryFileError::InvalidFormat,
        ),
        (
            r#"{"format":"magenta.prompt-library","version":1,"templates":[{"name":"Alpha","body":"one","filled":"private"}]}"#,
            PromptLibraryFileError::InvalidFormat,
        ),
        (
            r#"{"format":"magenta.prompt-library","version":1,"templates":[{"name":"Alpha","body":"one"},{"name":"ALPHA","body":"two"}]}"#,
            PromptLibraryFileError::Duplicate,
        ),
        (
            r#"{"format":"magenta.prompt-library","version":1,"templates":[{"name":" Alpha","body":" "}]}"#,
            PromptLibraryFileError::InvalidPrompt,
        ),
    ] {
        fs::write(&path, text).unwrap();
        assert_eq!(read_prompt_library(&path), Err(expected));
    }
    assert_eq!(
        read_prompt_library(directory.path()),
        Err(PromptLibraryFileError::FileType)
    );
    File::create(&path)
        .unwrap()
        .set_len(u64::try_from(MAX_FILE_BYTES).unwrap() + 1)
        .unwrap();
    assert_eq!(
        read_prompt_library(&path),
        Err(PromptLibraryFileError::TooLarge)
    );
    let too_many = (0..=MAX_TEMPLATES)
        .map(|index| template(&format!("Prompt {index}"), "A prompt"))
        .collect::<Vec<_>>();
    assert_eq!(
        save_prompt_library(&path, &too_many),
        Err(PromptLibraryFileError::TooLarge)
    );
}

#[test]
fn case_insensitive_collisions_keep_saved_prompts_even_when_the_import_differs() {
    let saved = [template("Review", "Saved"), template("Brief", "Same")];
    let incoming = [
        template("review", "Incoming"),
        template("Brief", "Same"),
        template("New", "Insert"),
    ];
    assert_eq!(
        prompt_import_statuses(&saved, &incoming),
        [
            PromptImportStatus::NameInUse,
            PromptImportStatus::Identical,
            PromptImportStatus::New,
        ]
    );
}
