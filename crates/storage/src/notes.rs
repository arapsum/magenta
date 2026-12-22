use std::{
    fs::{self, DirBuilder, OpenOptions},
    io::{BufWriter, ErrorKind, Write as _},
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};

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
        let parent = self
            .path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let mut directories = DirBuilder::new();
        directories.recursive(true);
        #[cfg(unix)]
        directories.mode(0o700);
        directories
            .create(parent)
            .map_err(|_| NoteStoreError::Write)?;

        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        options.mode(0o600);
        // Lock a separate inode so replacing the library does not release its writer lock.
        let lock = options
            .open(self.path.with_added_extension("lock"))
            .map_err(|_| NoteStoreError::Write)?;
        lock.lock().map_err(|_| NoteStoreError::Write)?;

        let mut notes = self.load()?;
        let (result, changed) = change(&mut notes)?;
        if changed {
            write_library(&self.path, parent, notes)?;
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

fn write_library(path: &Path, parent: &Path, notes: Vec<WorkingNote>) -> Result<()> {
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|_| NoteStoreError::Write)?;
    {
        let mut writer = BufWriter::new(temp.as_file_mut());
        serde_json::to_writer(
            &mut writer,
            &NotesFile {
                version: VERSION,
                notes,
            },
        )
        .map_err(|_| NoteStoreError::Write)?;
        writer.flush().map_err(|_| NoteStoreError::Write)?;
    }
    temp.as_file()
        .sync_all()
        .map_err(|_| NoteStoreError::Write)?;
    temp.persist(path).map_err(|_| NoteStoreError::Write)?;
    Ok(())
}

#[cfg(test)]
#[path = "../test/notes.rs"]
mod tests;
