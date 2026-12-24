use magenta_core::conversation_title::fallback_from_prompt;
use rusqlite::Transaction;

use crate::{Result, database_error};

// Older stores did not distinguish a placeholder from a deliberate name.
// Only offer recovery for an interrupted opening with its exact original label.
// Keep this local. The upgrade never starts requests or changes a title.
pub fn add_pending_titles(transaction: &Transaction<'_>) -> Result<()> {
    let exists = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('conversations') WHERE name='title_pending')",
            (),
            |row| row.get::<_, bool>(0),
        )
        .map_err(database_error)?;
    if exists {
        return Ok(());
    }

    // Materialize the default for Turso when it subsequently updates older rows.
    transaction
        .execute_batch(
            "ALTER TABLE conversations ADD COLUMN title_pending INTEGER NOT NULL DEFAULT 0;
             UPDATE conversations SET title_pending=0;",
        )
        .map_err(database_error)?;

    let pending = {
        let mut query = transaction
            .prepare(
                "SELECT c.id, c.title, opening.content
                 FROM conversations c
                 JOIN messages opening ON opening.conversation_id=c.id AND opening.sequence=0
                 JOIN messages reply ON reply.conversation_id=c.id AND reply.sequence=1
                 WHERE opening.role='user' AND opening.content<>''
                   AND reply.role='assistant' AND reply.status IN ('failed','stopped','streaming')
                   AND c.title NOT LIKE 'Task · %'
                   AND NOT EXISTS(SELECT 1 FROM conversation_branches b WHERE b.conversation_id=c.id)",
            )
            .map_err(database_error)?;
        let mut rows = query.query(()).map_err(database_error)?;
        let mut ids = Vec::new();
        while let Some(row) = rows.next().map_err(database_error)? {
            let title: String = row.get(1).map_err(database_error)?;
            let prompt: String = row.get(2).map_err(database_error)?;
            if !prompt.trim().is_empty() && title == fallback_from_prompt(prompt.trim(), "") {
                ids.push(row.get::<_, i64>(0).map_err(database_error)?);
            }
        }
        ids
    };

    let mut mark = transaction
        .prepare("UPDATE conversations SET title_pending=1 WHERE id=?1")
        .map_err(database_error)?;
    for id in pending {
        mark.execute([id]).map_err(database_error)?;
    }
    Ok(())
}
