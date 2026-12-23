use magenta_core::HistoryFilter;

use super::{
    Connection, ConversationId, ConversationSearchResult, MessageId, MessageSequence, Result,
    Timestamp, as_u64, db, params,
};
use crate::search::{SearchMessage, filtered};

pub(super) async fn search(
    connection: &Connection,
    query: &str,
    filter: HistoryFilter,
    limit: usize,
) -> Result<Vec<ConversationSearchResult>> {
    let mut hits = filtered::Matches::new(query, &filter, limit);
    let mut statement = connection.prepare(filtered::MESSAGES).await.map_err(db)?;
    let mut rows = statement
        .query(params![
            i64::from(filter.archived),
            filtered::role(&filter),
            filter.since.map_or(i64::MIN, |t| t.0),
            filter.before.map_or(i64::MAX, |t| t.0),
            i64::from(filter.has_image),
            filter
                .workspace_root
                .as_deref()
                .map(super::records::encode_path),
        ])
        .await
        .map_err(db)?;
    while !hits.full() {
        let Some(row) = rows.next().await.map_err(db)? else {
            break;
        };
        hits.consider(SearchMessage {
            conversation_id: ConversationId(as_u64(row.get(0).map_err(db)?)?),
            message_id: MessageId(as_u64(row.get(1).map_err(db)?)?),
            message_sequence: MessageSequence(row.get(2).map_err(db)?),
            title: row.get(3).map_err(db)?,
            content: row.get(4).map_err(db)?,
            updated_at: Timestamp(row.get(5).map_err(db)?),
        });
    }
    Ok(hits.finish())
}
