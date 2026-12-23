use std::{fs, io::ErrorKind, path::PathBuf};

use crate::library::LibraryWriter;
use magenta_core::{NoteRevision, NoteSource, NoteStore, NoteStoreError, WorkingNote};
use serde::{Deserialize, Serialize};

type Result<T> = std::result::Result<T, NoteStoreError>;
const VERSION: u64 = 1;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct NotesFile {
    version: u64,
    notes: Vec<WorkingNote>,
}

/// Private, local Markdown notes and revisions in a single versioned file.
pub struct JsonNoteStore {
    path: PathBuf,
}

impl JsonNoteStore {
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn update(
        &self,
        change: impl FnOnce(&mut Vec<WorkingNote>) -> Result<(WorkingNote, bool)>,
    ) -> Result<WorkingNote> {
        let writer = LibraryWriter::lock(&self.path).map_err(|_| NoteStoreError::Write)?;
        let mut notes = self.load()?;
        let (result, changed) = change(&mut notes)?;
        if changed {
            writer
                .write(
                    &NotesFile {
                        version: VERSION,
                        notes,
                    },
                    false,
                )
                .map_err(|_| NoteStoreError::Write)?;
        }
        Ok(result)
    }
}

impl NoteStore for JsonNoteStore {
    fn load(&self) -> Result<Vec<WorkingNote>> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(NoteStoreError::Read),
        };
        let file: NotesFile =
            serde_json::from_slice(&bytes).map_err(|_| NoteStoreError::InvalidData)?;
        if file.version != VERSION
            || file.notes.iter().zip(1..).any(|(note, index)| {
                note.id != index
                    || note.source.conversation_id.0 == 0
                    || note.source.message_id.0 == 0
                    || note.source.message_sequence.0 < 0
                    || note.revisions.is_empty()
                    || note
                        .revisions
                        .iter()
                        .any(|revision| revision.validate().is_err())
            })
        {
            return Err(NoteStoreError::InvalidData);
        }
        Ok(file.notes)
    }

    fn create(&self, source: NoteSource, revision: NoteRevision) -> Result<WorkingNote> {
        revision.validate()?;
        if source.conversation_id.0 == 0
            || source.message_id.0 == 0
            || source.message_sequence.0 < 0
        {
            return Err(NoteStoreError::InvalidData);
        }
        self.update(move |notes| {
            let id = u64::try_from(notes.len()).map_err(|_| NoteStoreError::Write)? + 1;
            let note = WorkingNote {
                id,
                source,
                revisions: vec![revision],
            };
            notes.push(note.clone());
            Ok((note, true))
        })
    }

    fn revise(&self, id: u64, expected: usize, revision: NoteRevision) -> Result<WorkingNote> {
        revision.validate()?;
        self.update(move |notes| {
            let note = notes
                .iter_mut()
                .find(|note| note.id == id)
                .ok_or(NoteStoreError::Conflict)?;
            if note.revisions.len() != expected {
                return Err(NoteStoreError::Conflict);
            }
            let changed = note.revisions.last() != Some(&revision);
            if changed {
                note.revisions.push(revision);
            }
            Ok((note.clone(), changed))
        })
    }
}

#[cfg(test)]
#[path = "../test/notes.rs"]
mod tests;
