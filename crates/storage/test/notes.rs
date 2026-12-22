use super::*;
use magenta_core::{ConversationId, MessageId, MessageSequence};

fn source() -> NoteSource {
    NoteSource {
        conversation_id: ConversationId(7),
        message_id: MessageId(21),
        message_sequence: MessageSequence(11),
    }
}

fn revision(markdown: &str) -> NoteRevision {
    NoteRevision {
        title: "Draft".into(),
        markdown: markdown.into(),
    }
}

#[test]
fn saved_notes_keep_source_and_restore_a_revision_after_restart() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("notes.json");
    let original = revision("# Local draft\n\n<script>Inert text</script>");
    let updated = revision("Second revision\n");
    let note = JsonNoteStore::new(path.clone())
        .create(source(), original.clone())
        .unwrap();
    let store = JsonNoteStore::new(path.clone());
    let saved = store.revise(note.id, 1, updated.clone()).unwrap();
    assert_eq!(saved.source, source());
    assert_eq!(saved.revisions, [original.clone(), updated.clone()]);
    assert_eq!(
        store.revise(note.id, 1, revision("Stale")),
        Err(NoteStoreError::Conflict)
    );
    assert_eq!(store.revise(note.id, 2, updated.clone()).unwrap(), saved);
    drop(store);

    let reopened = JsonNoteStore::new(path.clone());
    assert_eq!(reopened.load().unwrap(), [saved]);
    let restored = reopened.revise(note.id, 2, original.clone()).unwrap();
    assert_eq!(restored.revisions, [original.clone(), updated, original]);
    assert_eq!(reopened.load().unwrap(), [restored]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(
            fs::metadata(path.with_added_extension("lock"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
    }
}

#[test]
fn invalid_note_data_cannot_be_replaced_by_a_save() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("notes.json");
    let damaged = br#"{"version":99,"notes":[]}"#;
    fs::write(&path, damaged).unwrap();
    let store = JsonNoteStore::new(path.clone());
    assert_eq!(
        store.create(source(), revision("New")),
        Err(NoteStoreError::InvalidData)
    );
    assert_eq!(fs::read(path).unwrap(), damaged);
}
