//! Narrow, read-only projections shared by the two history adapters.
use crate::{Result, database_error, invalid, records, turso_app::db};
use magenta_core::{
    ConversationId, GenerationConfig, GenerationOutcome, MessageId, MessageSequence, Timestamp,
    activity::{
        ActivityPage, MAX_ACTIVITY_REPLIES, MAX_TOOL_RESULTS, ReplyActivity, ToolActivity,
        ToolFilter,
    },
};

// Use the run's own root. Attaching a project later must not reattribute old turns.
// A branch copies its prefix, including reported usage, without making new requests.
const REPLIES: &str = "
    SELECT m.created_at, m.generation, m.outcome, m.status, r.workspace_root
    FROM messages m
    LEFT JOIN agent_runs r ON r.assistant_message_id=m.id
    WHERE m.role='assistant' AND m.status<>'streaming' AND m.created_at>=?1
      AND NOT EXISTS (SELECT 1 FROM conversation_branches b
                      WHERE b.conversation_id=m.conversation_id
                        AND b.source_message_sequence>=m.sequence)
    ORDER BY m.created_at DESC,m.id DESC LIMIT ?2
";

const TOOLS: &str = "
    SELECT c.id, m.id, m.sequence, c.title, COALESCE(t.tool_name,''), t.title, t.status,
           COALESCE(t.started_at,m.created_at)
    FROM assistant_traces t
    JOIN messages m ON m.id=t.assistant_message_id
    JOIN conversations c ON c.id=m.conversation_id
    WHERE t.kind='tool'
    ORDER BY COALESCE(t.started_at,m.created_at) DESC, m.id DESC,t.sequence DESC
";

fn page<T>(mut entries: Vec<T>, limit: usize) -> ActivityPage<T> {
    let has_more = entries.len() > limit;
    entries.truncate(limit);
    ActivityPage { entries, has_more }
}

fn reply(
    created_at: i64,
    generation: &str,
    outcome: Option<&str>,
    status: &str,
    root: Option<Vec<u8>>,
) -> Result<ReplyActivity> {
    let config: GenerationConfig = serde_json::from_str(generation).map_err(invalid)?;
    let usage = outcome
        .map(serde_json::from_str::<GenerationOutcome>)
        .transpose()
        .map_err(invalid)?
        .and_then(|value| value.usage);
    Ok(ReplyActivity {
        created_at: Timestamp(created_at),
        provider: config.provider,
        model: config.model,
        workspace_root: root.map(records::decode_path).transpose()?,
        status: records::parse_status(status)?,
        usage,
    })
}

struct ToolRow {
    conversation: i64,
    message: i64,
    sequence: i64,
    conversation_title: String,
    tool: String,
    title: String,
    status: String,
    time: i64,
}

impl ToolRow {
    // Match literal Unicode text the same way in both databases. Keep checking
    // until we have enough matches, even when those events are many pages old.
    fn matches(&self, problems_only: bool, query: &str) -> bool {
        (!problems_only || matches!(self.status.as_str(), "failed" | "rejected" | "stopped"))
            && (query.is_empty()
                || [
                    &self.tool,
                    &self.title,
                    &self.status,
                    &self.conversation_title,
                ]
                .iter()
                .any(|value| value.to_lowercase().contains(query)))
    }

    fn decode(self) -> Result<ToolActivity> {
        Ok(ToolActivity {
            conversation_id: ConversationId(u64::try_from(self.conversation).map_err(invalid)?),
            message_id: MessageId(u64::try_from(self.message).map_err(invalid)?),
            sequence: MessageSequence(self.sequence),
            conversation_title: self.conversation_title,
            tool: self.tool,
            title: self.title,
            status: records::parse_trace_status(&self.status)?,
            time: Timestamp(self.time),
        })
    }
}

pub fn replies(
    conn: &rusqlite::Connection,
    since: Timestamp,
) -> Result<ActivityPage<ReplyActivity>> {
    let mut stmt = conn.prepare(REPLIES).map_err(database_error)?;
    let mut rows = stmt
        .query(rusqlite::params![since.0, MAX_ACTIVITY_REPLIES + 1])
        .map_err(database_error)?;
    let mut entries = Vec::new();
    while let Some(row) = rows.next().map_err(database_error)? {
        entries.push(reply(
            row.get(0).map_err(database_error)?,
            &row.get::<_, String>(1).map_err(database_error)?,
            row.get::<_, Option<String>>(2)
                .map_err(database_error)?
                .as_deref(),
            &row.get::<_, String>(3).map_err(database_error)?,
            row.get(4).map_err(database_error)?,
        )?);
    }
    Ok(page(entries, MAX_ACTIVITY_REPLIES))
}

pub fn tools(
    conn: &rusqlite::Connection,
    filter: &ToolFilter,
) -> Result<ActivityPage<ToolActivity>> {
    let mut stmt = conn.prepare(TOOLS).map_err(database_error)?;
    let mut rows = stmt.query([]).map_err(database_error)?;
    let query = filter.query.trim().to_lowercase();
    let mut entries = Vec::new();
    while let Some(row) = rows.next().map_err(database_error)? {
        let event = ToolRow {
            conversation: row.get(0).map_err(database_error)?,
            message: row.get(1).map_err(database_error)?,
            sequence: row.get(2).map_err(database_error)?,
            conversation_title: row.get(3).map_err(database_error)?,
            tool: row.get(4).map_err(database_error)?,
            title: row.get(5).map_err(database_error)?,
            status: row.get(6).map_err(database_error)?,
            time: row.get(7).map_err(database_error)?,
        };
        if event.matches(filter.problems_only, &query) {
            entries.push(event.decode()?);
            if entries.len() > MAX_TOOL_RESULTS {
                break;
            }
        }
    }
    Ok(page(entries, MAX_TOOL_RESULTS))
}

pub async fn turso_replies(
    conn: &turso::Connection,
    since: Timestamp,
) -> Result<ActivityPage<ReplyActivity>> {
    let mut stmt = conn.prepare(REPLIES).await.map_err(db)?;
    let mut rows = stmt
        .query([
            since.0,
            i64::try_from(MAX_ACTIVITY_REPLIES + 1).map_err(invalid)?,
        ])
        .await
        .map_err(db)?;
    let mut entries = Vec::new();
    while let Some(row) = rows.next().await.map_err(db)? {
        entries.push(reply(
            row.get(0).map_err(db)?,
            &row.get::<String>(1).map_err(db)?,
            row.get::<Option<String>>(2).map_err(db)?.as_deref(),
            &row.get::<String>(3).map_err(db)?,
            row.get(4).map_err(db)?,
        )?);
    }
    Ok(page(entries, MAX_ACTIVITY_REPLIES))
}

pub async fn turso_tools(
    conn: &turso::Connection,
    filter: &ToolFilter,
) -> Result<ActivityPage<ToolActivity>> {
    let mut stmt = conn.prepare(TOOLS).await.map_err(db)?;
    let mut rows = stmt.query(()).await.map_err(db)?;
    let query = filter.query.trim().to_lowercase();
    let mut entries = Vec::new();
    while let Some(row) = rows.next().await.map_err(db)? {
        let event = ToolRow {
            conversation: row.get(0).map_err(db)?,
            message: row.get(1).map_err(db)?,
            sequence: row.get(2).map_err(db)?,
            conversation_title: row.get(3).map_err(db)?,
            tool: row.get(4).map_err(db)?,
            title: row.get(5).map_err(db)?,
            status: row.get(6).map_err(db)?,
            time: row.get(7).map_err(db)?,
        };
        if event.matches(filter.problems_only, &query) {
            entries.push(event.decode()?);
            if entries.len() > MAX_TOOL_RESULTS {
                break;
            }
        }
    }
    Ok(page(entries, MAX_TOOL_RESULTS))
}
