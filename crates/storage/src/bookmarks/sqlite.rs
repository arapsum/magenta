use magenta_core::{
    ConversationId, ConversationSearchResult, MessageId, MessageSequence, Timestamp,
};
use rusqlite::{Connection, OptionalExtension as _, TransactionBehavior, params};

use crate::{Result, database_error, history::FindQuery, now};

pub fn bookmarks(
    connection: &Connection,
    query: &str,
    limit: usize,
) -> Result<Vec<ConversationSearchResult>> {
    let query = FindQuery::new(query);
    let mut statement = connection.prepare(super::LIST).map_err(database_error)?;
    let rows = statement
        .query_map([], |row| {
            Ok(crate::search::SearchMessage {
                conversation_id: ConversationId(row.get(0)?),
                message_id: MessageId(row.get(1)?),
                message_sequence: MessageSequence(row.get(2)?),
                title: row.get(3)?,
                content: row.get(4)?,
                updated_at: Timestamp(row.get(5)?),
            })
        })
        .map_err(database_error)?;
    rows.filter_map(|row| {
        row.map_err(database_error)
            .map(|bookmark| bookmark.search_result(query.as_ref(), true))
            .transpose()
    })
    .take(limit)
    .collect()
}

pub fn set_bookmarked(
    connection: &mut Connection,
    id: ConversationId,
    message: MessageId,
    bookmarked: bool,
) -> Result<()> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(database_error)?;
    let status = transaction
        .query_row(super::TARGET, params![id.0, message.0], |row| {
            row.get::<_, String>(0)
        })
        .optional()
        .map_err(database_error)?
        .ok_or_else(super::missing_target)?;
    super::check_target(&status, bookmarked)?;
    if bookmarked {
        transaction
            .execute(super::SAVE, params![message.0, now()?])
            .map_err(database_error)?;
    } else {
        transaction
            .execute(super::REMOVE, [message.0])
            .map_err(database_error)?;
    }
    transaction.commit().map_err(database_error)
}

pub fn bookmarked_messages(connection: &Connection, id: ConversationId) -> Result<Vec<MessageId>> {
    let mut statement = connection
        .prepare(super::MESSAGES)
        .map_err(database_error)?;
    let rows = statement
        .query_map([id.0], |row| Ok(MessageId(row.get(0)?)))
        .map_err(database_error)?;
    rows.collect::<std::result::Result<Vec<_>, _>>()
        .map_err(database_error)
}
