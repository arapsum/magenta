use magenta_core::{
    ConversationId, ConversationSearchResult, MessageId, MessageSequence, MessageStatus,
    StorageError, StorageErrorKind, Timestamp,
};

use crate::{Result, failure, history::FindQuery, records};

pub mod sqlite;

pub const SCHEMA: &str = include_str!("schema.sql");
pub const TARGET: &str = "SELECT status FROM messages WHERE conversation_id=?1 AND id=?2";
pub const SAVE: &str = "
    INSERT INTO message_bookmarks(message_id,created_at) VALUES (?1,?2)
    ON CONFLICT(message_id) DO NOTHING
";
pub const REMOVE: &str = "DELETE FROM message_bookmarks WHERE message_id=?1";
pub const LIST: &str = "
    SELECT c.id,m.id,m.sequence,c.title,m.content,b.created_at
    FROM message_bookmarks b
    JOIN messages m ON m.id=b.message_id
    JOIN conversations c ON c.id=m.conversation_id
    WHERE NOT EXISTS(SELECT 1 FROM conversation_archives a WHERE a.conversation_id=c.id)
    ORDER BY b.id DESC
";
pub const MESSAGES: &str = "
    SELECT m.id
    FROM messages m JOIN message_bookmarks b ON b.message_id=m.id
    WHERE m.conversation_id=?1 ORDER BY m.sequence
";

pub fn missing_target() -> StorageError {
    failure(
        StorageErrorKind::NotFound,
        "bookmark message does not exist in this conversation",
    )
}

pub fn check_target(status: &str, bookmarked: bool) -> Result<()> {
    if records::parse_status(status)? == MessageStatus::Streaming && bookmarked {
        return Err(failure(
            StorageErrorKind::Conflict,
            "response is still streaming",
        ));
    }
    Ok(())
}

pub struct SavedBookmark {
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    pub message_sequence: MessageSequence,
    pub title: String,
    pub content: String,
    pub created_at: Timestamp,
}

impl SavedBookmark {
    pub fn search_result(self, query: Option<&FindQuery>) -> Option<ConversationSearchResult> {
        let title_highlights = query.map_or_else(Vec::new, |query| query.highlights(&self.title));
        let found = query.and_then(|query| {
            query.matching(self.message_id, self.message_sequence, &self.content)
        });
        if query.is_some() && title_highlights.is_empty() && found.is_none() {
            return None;
        }
        let (snippet, snippet_highlights) = found.map_or_else(
            || (self.content.trim().chars().take(240).collect(), Vec::new()),
            |found| (found.snippet, found.snippet_highlights),
        );
        Some(ConversationSearchResult {
            conversation_id: self.conversation_id,
            message_id: Some(self.message_id),
            message_sequence: Some(self.message_sequence),
            title: self.title,
            title_highlights,
            snippet,
            snippet_highlights,
            updated_at: self.created_at,
        })
    }
}
