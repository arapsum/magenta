use std::path::Path;

use magenta_core::{BranchOrigin, ConversationMatch};

use super::{
    Connection, ConversationId, ConversationPage, MessageId, MessageSequence, Result,
    TransactionBehavior, as_i64, as_u64, db, params, reading,
};
use crate::{
    attachments::BranchCopies,
    history::{self, BranchAttachment, BranchTarget, FindQuery},
    now,
};

pub(super) async fn set_archived(
    mut connection: Connection,
    id: ConversationId,
    archived: bool,
) -> Result<()> {
    let id = as_i64(id.0)?;
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .await
        .map_err(db)?;
    {
        let mut statement = transaction
            .prepare(history::ARCHIVE_TARGET)
            .await
            .map_err(db)?;
        let mut rows = statement.query([id]).await.map_err(db)?;
        let row = rows
            .next()
            .await
            .map_err(db)?
            .ok_or_else(history::missing_conversation)?;
        history::check_archive(archived, row.get::<i64>(0).map_err(db)? != 0)?;
        rows.next().await.map_err(db)?;
    }
    let sql = if archived {
        history::ARCHIVE
    } else {
        history::RESTORE
    };
    transaction.execute(sql, [id]).await.map_err(db)?;
    transaction.commit().await.map_err(db)
}

pub(super) async fn find(
    connection: &Connection,
    id: ConversationId,
    query: &str,
) -> Result<Vec<ConversationMatch>> {
    let Some(query) = FindQuery::new(query) else {
        return Ok(Vec::new());
    };
    let mut statement = connection
        .prepare(history::FIND_MESSAGES)
        .await
        .map_err(db)?;
    let mut rows = statement.query([as_i64(id.0)?]).await.map_err(db)?;
    let mut result = Vec::new();
    let mut row = rows.next().await.map_err(db)?;
    if row.is_none() {
        return Err(history::missing_conversation());
    }
    while let Some(message) = row {
        if let Some(id) = message.get::<Option<i64>>(0).map_err(db)?
            && let Some(found) = query.matching(
                MessageId(as_u64(id)?),
                MessageSequence(message.get(1).map_err(db)?),
                &message.get::<String>(2).map_err(db)?,
            )
        {
            result.push(found);
        }
        row = rows.next().await.map_err(db)?;
    }
    Ok(result)
}

pub(super) async fn branch_origin(
    connection: &Connection,
    id: ConversationId,
) -> Result<Option<BranchOrigin>> {
    let mut statement = connection.prepare(history::READ_ORIGIN).await.map_err(db)?;
    let mut rows = statement.query([as_i64(id.0)?]).await.map_err(db)?;
    let Some(row) = rows.next().await.map_err(db)? else {
        return Ok(None);
    };
    Ok(Some(BranchOrigin {
        conversation_id: ConversationId(as_u64(row.get(0).map_err(db)?)?),
        message_id: MessageId(as_u64(row.get(1).map_err(db)?)?),
        message_sequence: MessageSequence(row.get(2).map_err(db)?),
        title: row.get(3).map_err(db)?,
    }))
}

pub(super) async fn branch(
    mut connection: Connection,
    attachments_path: &Path,
    id: ConversationId,
    through: MessageId,
) -> Result<ConversationPage> {
    let id = as_i64(id.0)?;
    let through = as_i64(through.0)?;
    let mut copies = BranchCopies::new(attachments_path);
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .await
        .map_err(db)?;
    let target = {
        let mut statement = transaction
            .prepare(history::BRANCH_TARGET)
            .await
            .map_err(db)?;
        let mut rows = statement.query(params![id, through]).await.map_err(db)?;
        let row = rows
            .next()
            .await
            .map_err(db)?
            .ok_or_else(history::missing_branch_target)?;
        let target = BranchTarget::checked(
            row.get(0).map_err(db)?,
            row.get(1).map_err(db)?,
            &row.get::<String>(2).map_err(db)?,
            row.get(3).map_err(db)?,
            row.get::<i64>(4).map_err(db)? != 0,
        )?;
        rows.next().await.map_err(db)?;
        target
    };
    transaction
        .execute(
            history::CREATE_BRANCH,
            params![target.branch_title(), target.generation, now()?],
        )
        .await
        .map_err(db)?;
    let branch = transaction.last_insert_rowid();
    transaction
        .execute(
            history::WRITE_ORIGIN,
            params![branch, id, through, target.sequence, target.title],
        )
        .await
        .map_err(db)?;
    transaction
        .execute(history::COPY_MESSAGES, params![branch, id, target.sequence])
        .await
        .map_err(db)?;
    copy_attachments(&transaction, branch, id, &mut copies).await?;

    let branch = ConversationId(as_u64(branch)?);
    let conversation = reading::read_conversation(&transaction, branch).await?;
    let page = reading::read_page(&transaction, branch, None, None).await?;
    copies.sync()?;
    transaction.commit().await.map_err(db)?;
    copies.retain();
    Ok(ConversationPage { conversation, page })
}

async fn copy_attachments(
    connection: &Connection,
    branch: i64,
    source: i64,
    copies: &mut BranchCopies<'_>,
) -> Result<()> {
    let attachments = {
        let mut statement = connection
            .prepare(history::BRANCH_ATTACHMENTS)
            .await
            .map_err(db)?;
        let mut rows = statement.query(params![branch, source]).await.map_err(db)?;
        let mut attachments = Vec::new();
        while let Some(row) = rows.next().await.map_err(db)? {
            attachments.push(BranchAttachment {
                message_id: row.get(0).map_err(db)?,
                position: row.get(1).map_err(db)?,
                name: row.get(2).map_err(db)?,
                path: row.get(3).map_err(db)?,
                mime_type: row.get(4).map_err(db)?,
                byte_size: row.get(5).map_err(db)?,
                managed: row.get::<i64>(6).map_err(db)? != 0,
            });
        }
        attachments
    };
    let mut insert = connection
        .prepare(history::INSERT_ATTACHMENT)
        .await
        .map_err(db)?;
    for mut attachment in attachments {
        attachment.copy_managed(copies)?;
        insert
            .execute(params![
                attachment.message_id,
                attachment.position,
                attachment.name,
                attachment.path,
                attachment.mime_type,
                attachment.byte_size,
                attachment.managed,
            ])
            .await
            .map_err(db)?;
    }
    Ok(())
}
