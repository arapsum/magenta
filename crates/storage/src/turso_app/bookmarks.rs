use super::{
    Connection, ConversationId, ConversationSearchResult, MessageId, MessageSequence, Result,
    Timestamp, TransactionBehavior, as_i64, as_u64, db, params,
};
use crate::{bookmarks, history::FindQuery, now};

pub(super) async fn bookmarks(
    connection: &Connection,
    query: &str,
    limit: usize,
) -> Result<Vec<ConversationSearchResult>> {
    let query = FindQuery::new(query);
    let mut statement = connection.prepare(bookmarks::LIST).await.map_err(db)?;
    let mut rows = statement.query(()).await.map_err(db)?;
    let mut results = Vec::new();
    while results.len() < limit {
        let Some(row) = rows.next().await.map_err(db)? else {
            break;
        };
        let bookmark = crate::search::SearchMessage {
            conversation_id: ConversationId(as_u64(row.get(0).map_err(db)?)?),
            message_id: MessageId(as_u64(row.get(1).map_err(db)?)?),
            message_sequence: MessageSequence(row.get(2).map_err(db)?),
            title: row.get(3).map_err(db)?,
            content: row.get(4).map_err(db)?,
            updated_at: Timestamp(row.get(5).map_err(db)?),
        };
        if let Some(found) = bookmark.search_result(query.as_ref(), true) {
            results.push(found);
        }
    }
    Ok(results)
}

pub(super) async fn set_bookmarked(
    mut connection: Connection,
    id: ConversationId,
    message: MessageId,
    bookmarked: bool,
) -> Result<()> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .await
        .map_err(db)?;
    let message = as_i64(message.0)?;
    {
        let mut statement = transaction.prepare(bookmarks::TARGET).await.map_err(db)?;
        let mut rows = statement
            .query(params![as_i64(id.0)?, message])
            .await
            .map_err(db)?;
        let row = rows
            .next()
            .await
            .map_err(db)?
            .ok_or_else(bookmarks::missing_target)?;
        bookmarks::check_target(&row.get::<String>(0).map_err(db)?, bookmarked)?;
        rows.next().await.map_err(db)?;
    }
    if bookmarked {
        transaction
            .execute(bookmarks::SAVE, params![message, now()?])
            .await
            .map_err(db)?;
    } else {
        transaction
            .execute(bookmarks::REMOVE, [message])
            .await
            .map_err(db)?;
    }
    transaction.commit().await.map_err(db)
}

pub(super) async fn bookmarked_messages(
    connection: &Connection,
    id: ConversationId,
) -> Result<Vec<MessageId>> {
    let mut statement = connection.prepare(bookmarks::MESSAGES).await.map_err(db)?;
    let mut rows = statement.query([as_i64(id.0)?]).await.map_err(db)?;
    let mut messages = Vec::new();
    while let Some(row) = rows.next().await.map_err(db)? {
        messages.push(MessageId(as_u64(row.get(0).map_err(db)?)?));
    }
    Ok(messages)
}
