use std::path::Path;

use magenta_core::{
    BranchOrigin, ConversationId, ConversationMatch, ConversationPage, MessageId, MessageSequence,
};
use rusqlite::{Connection, OptionalExtension as _, Transaction, TransactionBehavior, params};

use super::{BranchAttachment, BranchTarget, FindQuery};
use crate::{Result, attachments::BranchCopies, database_error, invalid, now, records};

pub fn set_archived(connection: &mut Connection, id: ConversationId, archived: bool) -> Result<()> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(database_error)?;
    let streaming: bool = transaction
        .query_row(super::ARCHIVE_TARGET, [id.0], |row| row.get(0))
        .map_err(database_error)?;
    super::check_archive(archived, streaming)?;
    let sql = if archived {
        super::ARCHIVE
    } else {
        super::RESTORE
    };
    transaction.execute(sql, [id.0]).map_err(database_error)?;
    transaction.commit().map_err(database_error)
}

pub fn find(
    connection: &Connection,
    id: ConversationId,
    query: &str,
    filter: &magenta_core::HistoryFilter,
) -> Result<Vec<ConversationMatch>> {
    let Some(query) = FindQuery::new(query) else {
        return Ok(Vec::new());
    };
    let mut statement = connection
        .prepare(super::FIND_MESSAGES)
        .map_err(database_error)?;
    let mut rows = statement
        .query(rusqlite::params![
            id.0,
            crate::search::filtered::role(filter),
            filter.since.map_or(i64::MIN, |t| t.0),
            filter.before.map_or(i64::MAX, |t| t.0),
            i64::from(filter.has_image)
        ])
        .map_err(database_error)?;
    let mut result = Vec::new();
    let mut row = rows.next().map_err(database_error)?;
    if row.is_none() {
        return Err(super::missing_conversation());
    }
    while let Some(message) = row {
        if let Some(id) = message.get::<_, Option<u64>>(0).map_err(database_error)? {
            let content = message.get::<_, String>(2).map_err(database_error)?;
            if (!filter.has_code || crate::search::filtered::has_code(&content))
                && let Some(found) = query.matching(
                    MessageId(id),
                    MessageSequence(message.get(1).map_err(database_error)?),
                    &content,
                )
            {
                result.push(found);
            }
        }
        row = rows.next().map_err(database_error)?;
    }
    Ok(result)
}

pub fn branch_origin(connection: &Connection, id: ConversationId) -> Result<Option<BranchOrigin>> {
    connection
        .query_row(super::READ_ORIGIN, [id.0], |row| {
            Ok(BranchOrigin {
                conversation_id: ConversationId(row.get(0)?),
                message_id: MessageId(row.get(1)?),
                message_sequence: MessageSequence(row.get(2)?),
                title: row.get(3)?,
            })
        })
        .optional()
        .map_err(database_error)
}

pub fn branch(
    connection: &mut Connection,
    attachments_path: &Path,
    id: ConversationId,
    through: MessageId,
) -> Result<ConversationPage> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(database_error)?;
    let target = read_branch_target(&transaction, id, through)?;
    target.check_response()?;
    let sequence = target.origin.message_sequence;
    write_branch(transaction, attachments_path, target, sequence)
}

pub fn edit_branch(
    connection: &mut Connection,
    attachments_path: &Path,
    id: ConversationId,
    question: MessageId,
) -> Result<(Option<ConversationPage>, String)> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(database_error)?;
    let mut target = read_branch_target(&transaction, id, question)?;
    target.check_question()?;
    let draft = std::mem::take(&mut target.draft);
    let page = if let Some(previous) = target.previous_sequence {
        Some(write_branch(
            transaction,
            attachments_path,
            target,
            previous,
        )?)
    } else {
        transaction.commit().map_err(database_error)?;
        None
    };
    Ok((page, draft))
}

fn read_branch_target(
    connection: &Connection,
    id: ConversationId,
    target: MessageId,
) -> Result<BranchTarget> {
    connection
        .query_row(super::BRANCH_TARGET, params![id.0, target.0], |row| {
            Ok(BranchTarget {
                origin: BranchOrigin {
                    conversation_id: id,
                    message_id: target,
                    message_sequence: MessageSequence(row.get(1)?),
                    title: row.get(0)?,
                },
                role: row.get(2)?,
                generation: row.get(3)?,
                status: row.get(4)?,
                draft: row.get(5)?,
                previous_sequence: row.get::<_, Option<i64>>(6)?.map(MessageSequence),
                streaming: row.get(7)?,
            })
        })
        .map_err(database_error)
}

fn write_branch(
    transaction: Transaction<'_>,
    attachments_path: &Path,
    target: BranchTarget,
    through: MessageSequence,
) -> Result<ConversationPage> {
    let mut copies = BranchCopies::new(attachments_path);
    transaction
        .execute(
            super::CREATE_BRANCH,
            params![target.branch_title(), target.generation, now()?],
        )
        .map_err(database_error)?;
    let branch = ConversationId(u64::try_from(transaction.last_insert_rowid()).map_err(invalid)?);
    let origin = target.origin;
    transaction
        .execute(
            super::WRITE_ORIGIN,
            params![
                branch.0,
                origin.conversation_id.0,
                origin.message_id.0,
                origin.message_sequence.0,
                origin.title,
            ],
        )
        .map_err(database_error)?;
    transaction
        .execute(
            super::COPY_MESSAGES,
            params![branch.0, origin.conversation_id.0, through.0],
        )
        .map_err(database_error)?;
    copy_attachments(&transaction, branch, origin.conversation_id, &mut copies)?;

    let conversation = records::conversation(&transaction, branch)?;
    let page = records::page(&transaction, branch, None)?;
    copies.sync()?;
    transaction.commit().map_err(database_error)?;
    copies.retain();
    Ok(ConversationPage { conversation, page })
}

fn copy_attachments(
    connection: &Connection,
    branch: ConversationId,
    source: ConversationId,
    copies: &mut BranchCopies<'_>,
) -> Result<()> {
    let mut statement = connection
        .prepare(super::BRANCH_ATTACHMENTS)
        .map_err(database_error)?;
    let mut insert = connection
        .prepare(super::INSERT_ATTACHMENT)
        .map_err(database_error)?;
    let rows = statement
        .query_map(params![branch.0, source.0], |row| {
            Ok(BranchAttachment {
                message_id: row.get(0)?,
                position: row.get(1)?,
                name: row.get(2)?,
                path: row.get(3)?,
                mime_type: row.get(4)?,
                byte_size: row.get(5)?,
                managed: row.get(6)?,
            })
        })
        .map_err(database_error)?;
    for row in rows {
        let mut attachment = row.map_err(database_error)?;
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
            .map_err(database_error)?;
    }
    Ok(())
}
