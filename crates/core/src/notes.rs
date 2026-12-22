use serde::{Deserialize, Serialize};

use crate::{ConversationId, MessageId, MessageSequence};

/// A bookmark to the saved answer used to create the note.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NoteSource {
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    pub message_sequence: MessageSequence,
}

/// A saved version of a note's title and literal Markdown.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NoteRevision {
    pub title: String,
    pub markdown: String,
}

impl NoteRevision {
    /// # Errors
    /// Returns an error when the title is blank, multiline, or too long.
    pub fn validate(&self) -> Result<(), NoteStoreError> {
        if self.title.trim().is_empty()
            || self.title.chars().count() > 120
            || self.title.chars().any(char::is_control)
        {
            return Err(NoteStoreError::InvalidTitle);
        }
        Ok(())
    }
}

/// A note is independent of its source and retains every distinct saved version.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct WorkingNote {
    pub id: u64,
    pub source: NoteSource,
    /// Oldest first, with at least one saved revision.
    pub revisions: Vec<NoteRevision>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum NoteStoreError {
    #[error("Could not read the notes library.")]
    Read,
    #[error("Could not save the note.")]
    Write,
    #[error("The notes library is invalid or uses an unsupported format.")]
    InvalidData,
    #[error("Enter a one-line title of 1 to 120 characters.")]
    InvalidTitle,
    #[error("The note changed since it was opened. Copy your edits and reopen the note.")]
    Conflict,
}

/// Local note persistence. Call these operations from a background worker.
pub trait NoteStore: Send + Sync {
    /// # Errors
    /// Returns an error if the library cannot be read or is invalid.
    fn load(&self) -> Result<Vec<WorkingNote>, NoteStoreError>;

    /// # Errors
    /// Returns an error if validation or persistence fails.
    fn create(
        &self,
        source: NoteSource,
        revision: NoteRevision,
    ) -> Result<WorkingNote, NoteStoreError>;

    /// Append a new revision if the current revision count matches `expected`.
    /// An identical latest revision returns the current note without a write.
    ///
    /// # Errors
    /// Returns an error on a stale edit, invalid title, or persistence failure.
    fn revise(
        &self,
        id: u64,
        expected: usize,
        revision: NoteRevision,
    ) -> Result<WorkingNote, NoteStoreError>;
}
