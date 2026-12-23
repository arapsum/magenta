//! Portable, local snapshots of saved conversation text.

mod html;

use std::{
    fmt::Write as _,
    io::{self, Write as _},
    path::Path,
};

use magenta_core::{
    ConversationTranscript, MessageRole, MessageStatus, StorageError, TranscriptMessage,
};
use serde::Serialize;

/// The same text projection is used for both file formats and the clipboard.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TranscriptFormat {
    Markdown,
    Json,
    Html,
}

/// Errors preparing a snapshot or writing it to a new file.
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

impl TranscriptFormat {
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Json => "json",
            Self::Html => "html",
        }
    }

    /// Format a complete snapshot on the caller's background worker.
    ///
    /// # Errors
    /// Returns an error on encoding failure or a streaming response.
    pub fn render(self, transcript: &ConversationTranscript) -> Result<String, ExportError> {
        self.render_messages(&transcript.title, transcript.messages.iter())
    }

    /// Format the selected messages in the order given, with a generic title.
    ///
    /// # Errors
    /// Returns an error on encoding failure or a streaming response.
    pub fn render_excerpt(self, messages: &[&TranscriptMessage]) -> Result<String, ExportError> {
        self.render_messages("Conversation excerpt", messages.iter().copied())
    }

    fn render_messages<'a>(
        self,
        title: &str,
        messages: impl Iterator<Item = &'a TranscriptMessage> + Clone,
    ) -> Result<String, ExportError> {
        if messages
            .clone()
            .any(|m| m.status == MessageStatus::Streaming)
        {
            return Err(ExportError::Pending);
        }
        match self {
            Self::Markdown => Ok(markdown(title, messages)),
            Self::Json => json(title, messages),
            Self::Html => Ok(html::render(title, messages)),
        }
    }

    /// Write a new transcript on a background worker without replacing files.
    ///
    /// # Errors
    /// Returns an error if rendering fails or the new file cannot be created.
    pub fn save(self, transcript: &ConversationTranscript, path: &Path) -> Result<(), ExportError> {
        let text = self.render(transcript)?;
        write_new(path, &text)
    }
}

/// Save rendered UTF-8 text as a new file without changing its bytes.
///
/// # Errors
/// Returns an error if the file exists or the write fails.
pub fn write_new(path: &Path, contents: &str) -> Result<(), ExportError> {
    // Stage next to the destination. A dropped or failed write must not
    // publish a partial document or truncate an existing file.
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

fn markdown<'a>(title: &str, messages: impl Iterator<Item = &'a TranscriptMessage>) -> String {
    let mut text = format!("# {}\n", title.replace(['\r', '\n'], " "));
    for message in messages {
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
                writeln!(text, "\n*{n} images omitted.*").expect("writing to a String cannot fail");
            }
        }
        if !message.content.is_empty() {
            text.push('\n');
            markdown_body(&mut text, &message.content);
        }
    }
    text
}

// Stopped replies may end inside a block. Keep the next speaker's heading
// visible without modifying the source text in the JSON transcript.
fn markdown_body(text: &mut String, content: &str) {
    let mut open: Option<&str> = None;
    for line in content.split('\n') {
        let trimmed = line.trim_start_matches(' ');
        let indent = line.len() - trimmed.len();
        if indent <= 3 {
            let trimmed = trimmed.trim_end_matches('\r');
            if let Some(marker @ ('`' | '~')) = trimmed.chars().next() {
                let rest = trimmed.trim_start_matches(marker);
                let run = &trimmed[..trimmed.len() - rest.len()];
                if let Some(start) = open {
                    if run.starts_with(start) && rest.trim_matches([' ', '\t']).is_empty() {
                        open = None;
                    }
                } else if run.len() >= 3 && (marker != '`' || !rest.contains('`')) {
                    open = Some(run);
                }
            } else if open.is_none() && starts_raw_block(trimmed) {
                // A blank line alone won't terminate these HTML blocks.
                text.push_str(&line[..indent]);
                text.push('\\');
                text.push_str(&line[indent..]);
                text.push('\n');
                continue;
            }
        }
        text.push_str(line);
        text.push('\n');
    }
    if let Some(marker) = open {
        text.push_str(marker);
        text.push('\n');
    }
}

fn starts_raw_block(line: &str) -> bool {
    let Some(tag) = line.strip_prefix('<') else {
        return false;
    };
    let name = tag.split([' ', '\t', '>']).next().unwrap_or_default();
    tag.starts_with(['!', '?'])
        || ["pre", "script", "style", "textarea"]
            .iter()
            .any(|candidate| name.eq_ignore_ascii_case(candidate))
}

fn json<'a>(
    title: &str,
    messages: impl Iterator<Item = &'a TranscriptMessage>,
) -> Result<String, ExportError> {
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

    let messages = messages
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
        title,
        messages,
    })?;
    text.push('\n');
    Ok(text)
}

#[cfg(test)]
#[path = "../test/export.rs"]
mod tests;
