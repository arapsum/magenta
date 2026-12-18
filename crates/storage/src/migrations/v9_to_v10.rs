use rusqlite::Transaction;

use crate::{Result, database_error};

pub fn apply(transaction: &Transaction<'_>) -> Result<()> {
    backfill_agent_workspace(transaction)?;
    transaction
        .pragma_update(None, "user_version", 10)
        .map_err(database_error)
}

pub fn backfill_agent_workspace(transaction: &Transaction<'_>) -> Result<()> {
    let has_workspace_root = transaction
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('agent_runs') WHERE name='workspace_root')",
            (),
            |row| row.get::<_, bool>(0),
        )
        .map_err(database_error)?;
    if !has_workspace_root {
        transaction
            .execute("ALTER TABLE agent_runs ADD COLUMN workspace_root BLOB", ())
            .map_err(database_error)?;
    }
    transaction
        .execute(
            "UPDATE agent_runs SET workspace_root=(\
                SELECT workspace_root FROM conversations WHERE id=agent_runs.conversation_id\
             ) WHERE workspace_root IS NULL",
            (),
        )
        .map_err(database_error)?;
    Ok(())
}
