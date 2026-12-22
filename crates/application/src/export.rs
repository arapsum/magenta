//! Portable, local snapshots of saved conversation text.

use std::{
    fmt::Write as _,
    io::{self, Write as _},
    path::{Path, PathBuf},
};

use magenta_core::{
    ConversationId, ConversationTranscript, MessageRole, MessageStatus, StorageError,
};
use serde::Serialize;

use crate::ConversationHistory;

/// The same text projection is used for both file formats and the clipboard.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TranscriptFormat {
    Markdown,
    Json,
}

impl TranscriptFormat {
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Json => "json",
        }
    }
}

/// An incomplete reply cannot be reconstructed from durable history.
#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("could not read the saved conversation")]
    Read(#[from] StorageError),
    #[error("the conversation still has a pending response")]
    Pending,
    #[error("could not encode the conversation")]
    Encode(#[from] serde_json::Error),
    #[error("the destination already exists")]
    AlreadyExists,
    #[error("could not write the transcript")]
    Write(#[from] io::Error),
}

impl ConversationHistory {
    /// Format all saved messages on a worker. No provider request is made.
    ///
    /// # Errors
    /// Returns an error on storage or encoding failure or a streaming response.
    pub async fn export_transcript(
        &self,
        id: ConversationId,
        format: TranscriptFormat,
    ) -> Result<String, ExportError> {
        let transcript = self.transcript(id).await?;
        smol::unblock(move || render(&transcript, format)).await
    }

    /// Publish a transcript at a user-selected path without overwriting files.
    ///
    /// # Errors
    /// Returns an error if export fails or the new file cannot be created.
    pub async fn save_transcript(
        &self,
        id: ConversationId,
        format: TranscriptFormat,
        path: PathBuf,
    ) -> Result<(), ExportError> {
        let text = self.export_transcript(id, format).await?;
        smol::unblock(move || write_new(&path, &text)).await
    }
}

fn write_new(path: &Path, contents: &str) -> Result<(), ExportError> {
    // Stage next to the destination. A dropped or failed write must not
    // publish a partial transcript or truncate an existing file.
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temp = tempfile::NamedTempFile::new_in(parent)?;
    temp.write_all(contents.as_bytes())?;
    temp.as_file().sync_all()?;
    temp.persist_noclobber(path).map_err(|err| {
        if err.error.kind() == io::ErrorKind::AlreadyExists {
            ExportError::AlreadyExists
        } else {
            ExportError::Write(err.error)
        }
    })?;
    Ok(())
}

fn render(
    transcript: &ConversationTranscript,
    format: TranscriptFormat,
) -> Result<String, ExportError> {
    if transcript
        .messages
        .iter()
        .any(|m| m.status == MessageStatus::Streaming)
    {
        return Err(ExportError::Pending);
    }
    match format {
        TranscriptFormat::Markdown => Ok(markdown(transcript)),
        TranscriptFormat::Json => json(transcript),
    }
}

fn markdown(transcript: &ConversationTranscript) -> String {
    let mut text = format!("# {}\n", transcript.title.replace(['\r', '\n'], " "));
    for message in &transcript.messages {
        text.push_str(match message.role {
            MessageRole::User => "\n## You",
            MessageRole::Assistant => "\n## Magenta",
        });
        match message.status {
            MessageStatus::Stopped => text.push_str(" (stopped)"),
            MessageStatus::Failed => text.push_str(" (failed)"),
            MessageStatus::Streaming | MessageStatus::Complete => {}
        }
        text.push('\n');
        match message.image_count {
            0 => {}
            1 => text.push_str("\n*1 image omitted.*\n"),
            n => {
                writeln!(text, "\n*{n} images omitted.*").expect("writing to a String cannot fail")
            }
        }
        if !message.content.is_empty() {
            text.push('\n');
            text.push_str(&message.content);
            text.push('\n');
        }
    }
    text
}

fn json(transcript: &ConversationTranscript) -> Result<String, ExportError> {
    // Explicit wire fields keep new internal metadata private by default.
    #[derive(Serialize)]
    struct Document<'a> {
        format: &'static str,
        version: u8,
        title: &'a str,
        messages: Vec<Entry<'a>>,
    }

    #[derive(Serialize)]
    struct Entry<'a> {
        role: &'static str,
        status: &'static str,
        content: &'a str,
        image_count: u64,
    }

    let messages = transcript
        .messages
        .iter()
        .map(|m| Entry {
            role: match m.role {
                MessageRole::User => "user",
                MessageRole::Assistant => "assistant",
            },
            status: match m.status {
                MessageStatus::Complete => "complete",
                MessageStatus::Failed => "failed",
                MessageStatus::Stopped => "stopped",
                MessageStatus::Streaming => {
                    unreachable!("pending responses are rejected before serialization")
                }
            },
            content: &m.content,
            image_count: m.image_count,
        })
        .collect();
    let mut text = serde_json::to_string_pretty(&Document {
        format: "magenta.transcript",
        version: 1,
        title: &transcript.title,
        messages,
    })?;
    text.push('\n');
    Ok(text)
}

#[cfg(test)]
#[path = "../test/export.rs"]
mod tests;
