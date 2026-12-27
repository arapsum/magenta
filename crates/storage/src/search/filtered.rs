use magenta_core::{
    ConversationId, ConversationSearchResult, HistoryFilter, MessageId, MessageRole,
    MessageSequence, Timestamp,
};
use rusqlite::{Connection, params};

use super::{FindQuery, SearchMessage};
use crate::{Result, database_error};

// Apply structural criteria before matching the literal phrase. Keep Unicode
// case folding and UTF-8 offsets identical to in-chat Find on both databases.
pub const MESSAGES: &str = "
    SELECT c.id, m.id, m.sequence, c.title, m.content, c.updated_at
    FROM conversations c JOIN messages m ON m.conversation_id=c.id
    WHERE EXISTS(SELECT 1 FROM conversation_archives a WHERE a.conversation_id=c.id)=?1
      AND (?6 IS NULL OR c.workspace_root=?6)
      AND (?2='' OR m.role=?2)
      AND m.created_at>=?3 AND m.created_at<?4
      AND (?5=0 OR EXISTS (SELECT 1 FROM attachments i
                           WHERE i.message_id=m.id AND i.mime_type LIKE 'image/%'))
    ORDER BY c.updated_at DESC, c.id DESC, m.sequence DESC
";

pub const fn role(filter: &HistoryFilter) -> &'static str {
    match filter.role {
        Some(MessageRole::User) => "user",
        Some(MessageRole::Assistant) => "assistant",
        None => "",
    }
}

pub fn has_code(content: &str) -> bool {
    content.lines().any(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("```") || trimmed.starts_with("~~~")
    })
}

pub struct Matches {
    query: Option<FindQuery>,
    has_code: bool,
    allow_title: bool,
    limit: usize,
    hits: Vec<ConversationSearchResult>,
    title_only: Option<ConversationSearchResult>,
}

impl Matches {
    pub fn new(query: &str, filter: &HistoryFilter, limit: usize) -> Self {
        Self {
            query: FindQuery::new(query),
            has_code: filter.has_code,
            // A folder and archive membership apply to the whole chat.
            // Additional message criteria must match one specific message.
            allow_title: filter.role.is_none()
                && filter.since.is_none()
                && filter.before.is_none()
                && !filter.has_image
                && !filter.has_code,
            limit: limit.min(100),
            hits: Vec::new(),
            title_only: None,
        }
    }

    pub const fn full(&self) -> bool {
        self.hits.len() == self.limit
    }

    pub fn consider(&mut self, message: SearchMessage) {
        let id = message.conversation_id;
        if self
            .hits
            .last()
            .is_some_and(|hit| hit.conversation_id == id)
        {
            return;
        }
        if self
            .title_only
            .as_ref()
            .is_some_and(|hit| hit.conversation_id != id)
        {
            self.hits.extend(self.title_only.take());
            if self.full() {
                return;
            }
        }
        if self.has_code && !has_code(&message.content) {
            return;
        }
        let Some(mut hit) = message.search_result(self.query.as_ref(), self.allow_title) else {
            return;
        };
        // A title alone must never masquerade as a message match. Prefer
        // an older matching passage over this fallback in the same chat.
        if self.query.is_some() && hit.snippet_highlights.is_empty() {
            hit.message_id = None;
            hit.message_sequence = None;
            self.title_only.get_or_insert(hit);
        } else {
            self.title_only = None;
            self.hits.push(hit);
        }
    }

    pub fn finish(mut self) -> Vec<ConversationSearchResult> {
        self.hits.extend(self.title_only);
        self.hits
    }
}

pub fn sqlite(
    connection: &Connection,
    query: &str,
    filter: &HistoryFilter,
    limit: usize,
) -> Result<Vec<ConversationSearchResult>> {
    let mut hits = Matches::new(query, filter, limit);
    let mut statement = connection.prepare(MESSAGES).map_err(database_error)?;
    let mut rows = statement
        .query_map(
            params![
                filter.archived,
                role(filter),
                filter.since.map_or(i64::MIN, |t| t.0),
                filter.before.map_or(i64::MAX, |t| t.0),
                filter.has_image,
                filter
                    .workspace_root
                    .as_deref()
                    .map(crate::records::encode_path),
            ],
            |row| {
                Ok(SearchMessage {
                    conversation_id: ConversationId(row.get(0)?),
                    message_id: MessageId(row.get(1)?),
                    message_sequence: MessageSequence(row.get(2)?),
                    title: row.get(3)?,
                    content: row.get(4)?,
                    updated_at: Timestamp(row.get(5)?),
                })
            },
        )
        .map_err(database_error)?;
    while !hits.full() {
        let Some(row) = rows.next() else { break };
        hits.consider(row.map_err(database_error)?);
    }
    Ok(hits.finish())
}
