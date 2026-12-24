//! A local, read-only view of one explicitly chosen coding session.
//!
//! Only conversational text crosses into the UI. Never run a CLI, trust a
//! recorded directory, decode images or replay calls from a session.
use std::path::Path;

use magenta_core::MessageRole;
use serde_json::Value;

use crate::text_files::{TextFileError, read_bounded_text};

const FILE_LIMIT: u64 = 32 * 1024 * 1024;
const RECORD_LIMIT: usize = 2 * 1024 * 1024;
const TURN_LIMIT: usize = 10_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SessionSource {
    ClaudeCode,
    Codex,
}

#[derive(Debug)]
pub struct SessionMessage {
    pub role: MessageRole,
    pub text: String,
}

#[derive(Debug)]
pub struct LocalSession {
    pub source: SessionSource,
    /// Basename only. Directories from the file picker and log stay private.
    pub name: String,
    pub messages: Vec<SessionMessage>,
    /// Unreadable or oversized records, excluding intentionally omitted tool events.
    pub skipped: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("Choose a Claude Code or Codex .jsonl file.")]
    Format,
    #[error("Choose a session up to 32 MiB with at most 10,000 messages.")]
    Limit,
    #[error("This session has no supported conversation text.")]
    Empty,
    #[error("Choose a single session from one agent.")]
    Mixed,
    #[error(transparent)]
    File(TextFileError),
}

/// Read the text of a selected session. Call from a blocking worker.
///
/// # Errors
///
/// Rejects unsafe paths, unsupported data, mixed formats and oversized histories.
pub fn read_session(path: &Path) -> Result<LocalSession, SessionError> {
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("jsonl"))
    {
        return Err(SessionError::Format);
    }
    let file = read_bounded_text(path, FILE_LIMIT).map_err(|error| match error {
        TextFileError::TooLarge => SessionError::Limit,
        other => SessionError::File(other),
    })?;
    parse(file.name(), file.text())
}

#[derive(PartialEq, Eq)]
enum Record {
    Claude,
    CodexEvent,
    CodexItem,
}

fn parse(name: &str, text: &str) -> Result<LocalSession, SessionError> {
    let mut messages = Vec::new();
    let mut skipped = 0;
    let mut user_events = false;
    let mut agent_events = false;
    let mut claude = false;
    let mut codex = false;
    for line in text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        if line.len() > RECORD_LIMIT {
            skipped += 1;
            continue;
        }
        let Ok(row) = serde_json::from_str::<Value>(line) else {
            skipped += 1;
            continue;
        };
        let Some((kind, message)) = read_record(&row) else {
            continue;
        };
        if kind == Record::Claude {
            claude = true;
        } else {
            codex = true;
        }
        if claude && codex {
            return Err(SessionError::Mixed);
        }
        if kind == Record::CodexEvent {
            match message.role {
                MessageRole::User => user_events = true,
                MessageRole::Assistant => agent_events = true,
            }
        }
        messages.push((kind, message));
        if messages.len() > TURN_LIMIT * 2 {
            return Err(SessionError::Limit);
        }
    }
    // Codex can store the same message twice, as a conversational event and
    // as model input/output. Prefer events for each role where available.
    let messages: Vec<_> = messages
        .into_iter()
        .filter_map(|(kind, message)| {
            let duplicate = kind == Record::CodexItem
                && match message.role {
                    MessageRole::User => user_events,
                    MessageRole::Assistant => agent_events,
                };
            (!duplicate).then_some(message)
        })
        .collect();
    if messages.is_empty() {
        return Err(SessionError::Empty);
    }
    if messages.len() > TURN_LIMIT {
        return Err(SessionError::Limit);
    }
    Ok(LocalSession {
        source: if claude {
            SessionSource::ClaudeCode
        } else {
            SessionSource::Codex
        },
        name: name.into(),
        messages,
        skipped,
    })
}

fn read_record(row: &Value) -> Option<(Record, SessionMessage)> {
    let payload = &row["payload"];
    let (kind, role, text) = match row.get("type")?.as_str()? {
        "event_msg" => {
            let role = match payload.get("type")?.as_str()? {
                "user_message" => MessageRole::User,
                "agent_message" => MessageRole::Assistant,
                _ => return None,
            };
            (
                Record::CodexEvent,
                role,
                payload.get("message")?.as_str()?.to_owned(),
            )
        }
        "response_item" if payload["type"] == "message" => {
            let role = role(payload.get("role")?)?;
            let block = if role == MessageRole::User {
                "input_text"
            } else {
                "output_text"
            };
            (Record::CodexItem, role, blocks(&payload["content"], block)?)
        }
        "user" | "assistant"
            if row["isMeta"] != true
                && row["isSidechain"] != true
                && row["isCompactSummary"] != true
                && row["message"]["role"] == row["type"] =>
        {
            let content = &row["message"]["content"];
            let text = match content.as_str() {
                Some(t) => t.to_owned(),
                None => blocks(content, "text")?,
            };
            (Record::Claude, role(&row["type"])?, text)
        }
        _ => return None,
    };
    let text = text.trim();
    if text.is_empty()
        || (role == MessageRole::User
            && [
                "<environment_context>",
                "<permissions instructions>",
                "# AGENTS.md instructions",
                "<local-command-",
                "<command-name>",
                "<system-reminder>",
                "<turn_aborted>",
            ]
            .iter()
            .any(|tag| text.starts_with(tag)))
    {
        return None;
    }
    let text = text
        .chars()
        .map(|ch| {
            if (ch.is_control() && !matches!(ch, '\n' | '\r' | '\t'))
                || matches!(ch,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            {
                '�'
            } else {
                ch
            }
        })
        .collect();
    Some((kind, SessionMessage { role, text }))
}

fn role(value: &Value) -> Option<MessageRole> {
    match value.as_str()? {
        "user" => Some(MessageRole::User),
        "assistant" => Some(MessageRole::Assistant),
        _ => None,
    }
}

fn blocks(content: &Value, expected: &str) -> Option<String> {
    let parts = content
        .as_array()?
        .iter()
        .filter(|item| item["type"] == expected)
        .filter_map(|item| item["text"].as_str())
        .collect::<Vec<_>>();
    Some(parts.join("\n"))
}

#[cfg(test)]
#[path = "../test/session_reader.rs"]
mod tests;
