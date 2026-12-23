use magenta_core::{MessageStatus, StorageError, StorageErrorKind};

use crate::{Result, failure, records};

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
