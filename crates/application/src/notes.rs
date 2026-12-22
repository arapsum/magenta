use std::{ops::Range, path::Path};

use magenta_core::{Message, MessageRole, MessageStatus, NoteRevision, NoteSource};

use crate::{ConversationHistory, ExportError};

pub struct NoteDraft {
    pub revision: NoteRevision,
    pub code_blocks: Vec<Range<usize>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum NoteSourceError {
    #[error("The saved source response could not be opened.")]
    Unavailable,
    #[error("Finish saving the response before creating a note.")]
    Pending,
    #[error("The response has no text to save.")]
    Empty,
}

/// Read the exact stored response before using it as note material.
///
/// # Errors
/// Returns an error if the saved answer cannot be loaded or has no terminal text.
pub async fn note_source(
    history: &ConversationHistory,
    bookmark: &NoteSource,
) -> Result<NoteDraft, NoteSourceError> {
    let (title, answer) = read_source(history, bookmark).await?;
    if answer.status == MessageStatus::Streaming {
        return Err(NoteSourceError::Pending);
    }
    let markdown = answer.content;
    if markdown.trim().is_empty() {
        return Err(NoteSourceError::Empty);
    }
    let title = title
        .chars()
        .filter(|c| !c.is_control())
        .take(100)
        .collect::<String>();
    Ok(NoteDraft {
        code_blocks: code_blocks(&markdown),
        revision: NoteRevision {
            title: if title.trim().is_empty() {
                "Conversation note".into()
            } else {
                format!("Notes on {title}")
            },
            markdown,
        },
    })
}

/// Check that the bookmarked saved turn still exists.
///
/// # Errors
/// Returns an error when the exact saved turn is unavailable.
pub async fn verify_note_source(
    history: &ConversationHistory,
    bookmark: &NoteSource,
) -> Result<(), NoteSourceError> {
    read_source(history, bookmark).await.map(|_| ())
}

async fn read_source(
    history: &ConversationHistory,
    bookmark: &NoteSource,
) -> Result<(String, Message), NoteSourceError> {
    let loaded = history
        .load_around(bookmark.conversation_id, bookmark.message_sequence)
        .await
        .map_err(|_| NoteSourceError::Unavailable)?;
    let answer = loaded
        .page
        .messages
        .into_iter()
        .find(|row| {
            row.message.conversation_id == bookmark.conversation_id
                && row.message.id == bookmark.message_id
                && row.sequence == bookmark.message_sequence
                && row.message.role == MessageRole::Assistant
        })
        .ok_or(NoteSourceError::Unavailable)?;
    Ok((loaded.conversation.title, answer.message))
}

/// Write the chosen saved revision as a new Markdown file.
///
/// # Errors
/// Returns an error if the destination exists or the new file cannot be saved.
pub fn save_note_as(revision: &NoteRevision, path: &Path) -> Result<(), ExportError> {
    crate::export::write_new(path, &revision.markdown)
}

fn code_blocks(markdown: &str) -> Vec<Range<usize>> {
    let mut blocks = Vec::new();
    let mut offset = 0;
    let mut start = None::<(usize, char, usize)>;
    for line in markdown.split_inclusive('\n') {
        let trimmed = line.trim_start_matches(' ');
        if line.len() - trimmed.len() <= 3
            && let Some(marker @ ('`' | '~')) = trimmed.chars().next()
        {
            let rest = trimmed.trim_start_matches(marker);
            let length = trimmed.len() - rest.len();
            if let Some((first, opener, minimum)) = start {
                if marker == opener && length >= minimum && rest.trim().is_empty() {
                    blocks.push(first..offset + line.len());
                    start = None;
                }
            } else if length >= 3 && (marker != '`' || !rest.contains('`')) {
                start = Some((offset, marker, length));
            }
        }
        offset += line.len();
    }
    if let Some((first, _, _)) = start {
        blocks.push(first..markdown.len());
    }
    blocks
}

#[cfg(test)]
#[path = "../test/notes.rs"]
mod tests;
