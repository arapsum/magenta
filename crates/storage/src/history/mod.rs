use std::ops::Range;

use magenta_core::{
    BranchOrigin, ConversationMatch, MessageId, MessageSequence, StorageError, StorageErrorKind,
};

use crate::{Result, failure, records};

pub mod sqlite;

pub const SCHEMA: &str = include_str!("schema.sql");

pub const ARCHIVE_TARGET: &str = "
    SELECT EXISTS(SELECT 1 FROM messages
                  WHERE conversation_id=?1 AND status='streaming')
    FROM conversations WHERE id=?1
";
pub const ARCHIVE: &str = "
    INSERT INTO conversation_archives(conversation_id) VALUES (?1)
    ON CONFLICT(conversation_id) DO NOTHING
";
pub const RESTORE: &str = "DELETE FROM conversation_archives WHERE conversation_id=?1";

pub const FIND_MESSAGES: &str = "
    SELECT m.id, m.sequence, m.content
    FROM conversations c LEFT JOIN messages m ON m.conversation_id=c.id
        AND (?2='' OR m.role=?2)
    AND m.created_at>=?3 AND m.created_at<?4
    AND (?5=0 OR EXISTS (SELECT 1 FROM attachments i
        WHERE i.message_id=m.id AND i.mime_type LIKE 'image/%'))
WHERE c.id=?1 ORDER BY m.sequence
";

pub const BRANCH_TARGET: &str = "
    SELECT c.title, m.sequence, m.role, m.generation, m.status,
           CASE WHEN m.role='user' THEN m.content ELSE '' END,
           (SELECT MAX(previous.sequence) FROM messages previous
            WHERE previous.conversation_id=c.id AND previous.sequence<m.sequence),
           EXISTS(SELECT 1 FROM messages active WHERE active.conversation_id=c.id
                  AND active.sequence<=m.sequence AND active.status='streaming')
    FROM conversations c JOIN messages m ON m.conversation_id=c.id
    WHERE c.id=?1 AND m.id=?2
";
pub const CREATE_BRANCH: &str = "
    INSERT INTO conversations(title,generation,mode,created_at,updated_at)
    VALUES (?1,?2,'chat',?3,?3)
";
pub const WRITE_ORIGIN: &str = "
    INSERT INTO conversation_branches(
        conversation_id,source_conversation_id,source_message_id,source_message_sequence,source_title
    ) VALUES (?1,?2,?3,?4,?5)
";
pub const READ_ORIGIN: &str = "
    SELECT source_conversation_id,source_message_id,source_message_sequence,source_title
    FROM conversation_branches WHERE conversation_id=?1
";
// Carry the saved dialogue and generation metadata into the new branch.
// Commands, trace entries, and review/run records belong to the source.
pub const COPY_MESSAGES: &str = "
    INSERT INTO messages(conversation_id,sequence,role,content,status,generation,outcome,failure,
                         omitted_context_messages,thinking_duration_ms,created_at)
    SELECT ?1, sequence,role,content,status,generation,outcome,failure,
           omitted_context_messages,thinking_duration_ms,created_at
    FROM messages WHERE conversation_id=?2 AND sequence<=?3 ORDER BY sequence
";
pub const BRANCH_ATTACHMENTS: &str = "
    SELECT target.id, a.position, a.name, a.source_path, a.mime_type, a.byte_size, a.managed
    FROM attachments a JOIN messages m ON m.id=a.message_id
    JOIN messages target ON target.conversation_id=?1 AND target.sequence=m.sequence
    WHERE m.conversation_id=?2 ORDER BY m.sequence,a.position
";
pub const INSERT_ATTACHMENT: &str = "
    INSERT INTO attachments(message_id,position,name,source_path,mime_type,byte_size,managed)
    VALUES (?1,?2,?3,?4,?5,?6,?7)
";

pub fn missing_conversation() -> StorageError {
    failure(StorageErrorKind::NotFound, "conversation does not exist")
}

pub fn missing_branch_target() -> StorageError {
    failure(StorageErrorKind::NotFound, "branch message does not exist")
}

pub fn check_archive(archived: bool, streaming: bool) -> Result<()> {
    if archived && streaming {
        return Err(failure(
            StorageErrorKind::Conflict,
            "conversation has a streaming response",
        ));
    }
    Ok(())
}

pub struct BranchTarget {
    pub origin: BranchOrigin,
    pub previous_sequence: Option<MessageSequence>,
    pub generation: String,
    pub role: String,
    pub status: String,
    pub draft: String,
    pub streaming: bool,
}

impl BranchTarget {
    pub fn check_response(&self) -> Result<()> {
        if self.role != "assistant" {
            return Err(failure(
                StorageErrorKind::InvalidData,
                "branch target must be an assistant response",
            ));
        }
        self.check_finalized()
    }

    pub fn check_question(&self) -> Result<()> {
        if self.role != "user" {
            return Err(failure(
                StorageErrorKind::InvalidData,
                "edit branch target must be a user question",
            ));
        }
        self.check_finalized()?;
        if self.status != "complete" || self.draft.trim().is_empty() {
            return Err(failure(
                StorageErrorKind::InvalidData,
                "edit branch requires a saved question with text",
            ));
        }
        Ok(())
    }

    fn check_finalized(&self) -> Result<()> {
        if self.streaming {
            return Err(failure(
                StorageErrorKind::Conflict,
                "branch history includes a streaming response",
            ));
        }
        Ok(())
    }

    pub fn branch_title(&self) -> String {
        format!("Branch of {}", self.origin.title)
    }
}

pub struct BranchAttachment {
    pub message_id: i64,
    pub position: i64,
    pub name: String,
    pub path: Vec<u8>,
    pub mime_type: String,
    pub byte_size: i64,
    pub managed: bool,
}

impl BranchAttachment {
    pub fn copy_managed(
        &mut self,
        copies: &mut crate::attachments::BranchCopies<'_>,
    ) -> Result<()> {
        if self.managed {
            let path = records::decode_path(std::mem::take(&mut self.path))?;
            self.path = records::encode_path(copies.copy(&path, self.byte_size)?);
        }
        Ok(())
    }
}

pub struct FindQuery(String);

impl FindQuery {
    pub fn new(query: &str) -> Option<Self> {
        let query = query.trim();
        (!query.is_empty()).then(|| Self(query.to_lowercase()))
    }

    pub fn highlights(&self, content: &str) -> Vec<Range<usize>> {
        let lowered = content.to_lowercase();
        let mut occurrences = lowered.match_indices(&self.0).peekable();
        if occurrences.peek().is_none() {
            return Vec::new();
        }
        let boundaries = folded_boundaries(content, lowered.len());
        occurrences
            .map(|(offset, matched)| {
                let chars = matched_chars(&boundaries, offset, matched.len());
                boundaries[chars.start].1..boundaries[chars.end].1
            })
            .collect()
    }

    pub fn matching(
        &self,
        message_id: MessageId,
        message_sequence: MessageSequence,
        content: &str,
    ) -> Option<ConversationMatch> {
        let lowered = content.to_lowercase();
        let mut occurrences = lowered.match_indices(&self.0);
        let (offset, matched) = occurrences.next()?;

        let boundaries = folded_boundaries(content, lowered.len());
        let first = matched_chars(&boundaries, offset, matched.len());
        let start = first.start.saturating_sub(60);
        let end = (start + 240).max(first.end).min(boundaries.len() - 1);
        let start_byte = boundaries[start].1;
        let end_byte = boundaries[end].1;
        let mut snippet = String::new();
        if start_byte != 0 {
            snippet.push('…');
        }
        let prefix = snippet.len();
        snippet.push_str(&content[start_byte..end_byte]);
        if end_byte < content.len() {
            snippet.push('…');
        }
        let snippet_highlights = std::iter::once((offset, matched))
            .chain(occurrences)
            .take_while(|(offset, _)| *offset < boundaries[end].0)
            .map(|(offset, matched)| {
                let chars = matched_chars(&boundaries, offset, matched.len());
                boundaries[chars.start].1 - start_byte + prefix
                    ..boundaries[chars.end.min(end)].1 - start_byte + prefix
            })
            .collect();
        Some(ConversationMatch {
            message_id,
            message_sequence,
            snippet,
            snippet_highlights,
        })
    }
}

fn folded_boundaries(content: &str, lowered_len: usize) -> Vec<(usize, usize)> {
    // Lowercasing can change byte lengths (for example, 'İ'). Keep
    // highlights on the original string's UTF-8 character boundaries.
    let mut lowered_offset = 0;
    let mut boundaries: Vec<_> = content
        .char_indices()
        .map(|(offset, character)| {
            let boundary = (lowered_offset, offset);
            lowered_offset += character.to_lowercase().map(char::len_utf8).sum::<usize>();
            boundary
        })
        .collect();
    boundaries.push((lowered_len, content.len()));
    boundaries
}

fn matched_chars(boundaries: &[(usize, usize)], offset: usize, length: usize) -> Range<usize> {
    let start = boundaries.partition_point(|&(byte, _)| byte <= offset) - 1;
    let end = boundaries.partition_point(|&(byte, _)| byte < offset + length);
    start..end
}
