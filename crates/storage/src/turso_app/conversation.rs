use super::{
    Arc, AssistantTrace, BeginTurn, Conversation, ConversationId, ConversationPage,
    ConversationSearchResult, ConversationStore, ConversationSummary, GenerationConfig, Message,
    MessageId, MessagePage, MessageRole, MessageSequence, MessageStatus, PreparedTurn, Result,
    StorageErrorKind, StorageFuture, StoredMessage, Timestamp, TransactionBehavior, TursoAppStore,
    as_i64, as_u64, bookmarks, db, decode_optional_path, highlights, history, migration, params,
    parse_mode, reading, run_status, status_name, trace, turns,
};
use crate::records;
use magenta_core::activity::{ActivityPage, ReplyActivity, ToolActivity, ToolFilter};
use magenta_core::{BranchOrigin, ConversationMatch, ConversationTranscript, TranscriptMessage};

// A sibling lock stays valid across migrations that replace the database file.
// Keep the file on disk so all contenders always lock the same inode.
async fn open_history(path: &std::path::Path) -> Result<std::fs::File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(super::unavailable)?;
    }
    let lock = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_added_extension("lock"))
        .map_err(super::unavailable)?;
    lock.try_lock().map_err(|error| match error {
        std::fs::TryLockError::WouldBlock => super::failure(
            StorageErrorKind::Conflict,
            "another instance owns this history database",
        ),
        std::fs::TryLockError::Error(error) => super::unavailable(error),
    })?;

    migration::initialize(path).await?;
    Ok(lock)
}

impl TursoAppStore {
    fn summaries_where(&self, archived: bool) -> StorageFuture<Vec<ConversationSummary>> {
        self.run(async move |connection| {
            let mut statement = connection
                .prepare(
                    "SELECT id, title, \
                     COALESCE((SELECT substr(trim(content), 1, 240) \
                     FROM messages \
                     WHERE conversation_id = conversations.id \
                       AND role = 'user' \
                       AND trim(content) <> '' \
                     ORDER BY sequence DESC LIMIT 1), ''), \
                     pinned, mode, workspace_root, created_at, updated_at, generation, title_pending \
                     FROM conversations \
                     WHERE EXISTS(SELECT 1 FROM conversation_archives a WHERE a.conversation_id=conversations.id)=?1 \
                     ORDER BY updated_at DESC, id DESC",
                )
                .await
                .map_err(db)?;

            let mut rows = statement.query([i64::from(archived)]).await.map_err(db)?;

            let mut result = Vec::new();

            while let Some(row) = rows.next().await.map_err(db)? {
                let generation: String = row.get(8).map_err(db)?;
                let generation: GenerationConfig =
                    serde_json::from_str(&generation).map_err(super::invalid)?;

                result.push(ConversationSummary {
                    id: ConversationId(as_u64(row.get(0).map_err(db)?)?),
                    title: row.get(1).map_err(db)?,
                    title_pending: row.get::<i64>(9).map_err(db)? != 0,
                    preview: row.get(2).map_err(db)?,
                    pinned: row.get::<i64>(3).map_err(db)? != 0,
                    mode: parse_mode(&row.get::<String>(4).map_err(db)?)?,
                    workspace_root: decode_optional_path(row.get(5).map_err(db)?)?,
                    created_at: Timestamp(row.get(6).map_err(db)?),
                    updated_at: Timestamp(row.get(7).map_err(db)?),
                    provider: generation.provider,
                });
            }

            Ok(result)
        })
    }
}

impl ConversationStore for TursoAppStore {
    fn initialize(&self) -> StorageFuture<()> {
        let path = Arc::clone(&self.path);
        let owner = Arc::clone(&self.owner);
        Box::pin(async move {
            owner
                .get_or_try_init(|| smol::unblock(move || smol::block_on(open_history(&path))))
                .await?;
            Ok(())
        })
    }

    /// Final responses since the inclusive timestamp, newest first, excluding branch copies.
    fn reply_activity(&self, since: Timestamp) -> StorageFuture<ActivityPage<ReplyActivity>> {
        let query = self.run(async move |db| crate::activity::turso_replies(&db, since).await);
        Box::pin(smol::unblock(move || smol::block_on(query)))
    }

    /// Search tool metadata across saved chats. Arguments and results stay in the reply.
    fn tool_activity(&self, filter: ToolFilter) -> StorageFuture<ActivityPage<ToolActivity>> {
        let query = self.run(async move |db| crate::activity::turso_tools(&db, &filter).await);
        Box::pin(smol::unblock(move || smol::block_on(query)))
    }

    fn summaries(&self) -> StorageFuture<Vec<ConversationSummary>> {
        self.summaries_where(false)
    }

    fn archived_summaries(&self) -> StorageFuture<Vec<ConversationSummary>> {
        self.summaries_where(true)
    }

    fn set_archived(&self, id: ConversationId, archived: bool) -> StorageFuture<()> {
        self.run(move |connection| history::set_archived(connection, id, archived))
    }

    fn find_in_conversation(
        &self,
        id: ConversationId,
        query: String,
    ) -> StorageFuture<Vec<ConversationMatch>> {
        self.find_filtered_messages(id, query, magenta_core::HistoryFilter::default())
    }
    fn find_filtered_messages(
        &self,
        id: ConversationId,
        query: String,
        filter: magenta_core::HistoryFilter,
    ) -> StorageFuture<Vec<ConversationMatch>> {
        let find =
            self.run(async move |connection| history::find(&connection, id, &query, &filter).await);
        // Buffered rows can be ready immediately for the whole uncapped scan.
        Box::pin(smol::unblock(move || smol::block_on(find)))
    }

    fn branch(&self, id: ConversationId, through: MessageId) -> StorageFuture<ConversationPage> {
        let attachments_path = Arc::clone(&self.attachments_path);
        let branch = self.run(async move |connection| {
            history::branch(connection, &attachments_path, id, through).await
        });
        // Finish committing or rolling back even if the caller drops the future.
        Box::pin(smol::unblock(move || smol::block_on(branch)))
    }

    fn edit_branch(
        &self,
        id: ConversationId,
        question: MessageId,
    ) -> StorageFuture<(Option<ConversationPage>, String)> {
        let attachments_path = Arc::clone(&self.attachments_path);
        let branch = self.run(async move |connection| {
            history::edit_branch(connection, &attachments_path, id, question).await
        });
        Box::pin(smol::unblock(move || smol::block_on(branch)))
    }

    fn branch_origin(&self, id: ConversationId) -> StorageFuture<Option<BranchOrigin>> {
        self.run(async move |connection| history::branch_origin(&connection, id).await)
    }

    fn bookmarks(
        &self,
        query: String,
        limit: usize,
    ) -> StorageFuture<Vec<ConversationSearchResult>> {
        let search = self
            .run(async move |connection| bookmarks::bookmarks(&connection, &query, limit).await);
        Box::pin(smol::unblock(move || smol::block_on(search)))
    }

    fn set_bookmarked(
        &self,
        id: ConversationId,
        message: MessageId,
        bookmarked: bool,
    ) -> StorageFuture<()> {
        self.run(move |connection| bookmarks::set_bookmarked(connection, id, message, bookmarked))
    }

    fn bookmarked_messages(&self, id: ConversationId) -> StorageFuture<Vec<MessageId>> {
        self.run(async move |connection| bookmarks::bookmarked_messages(&connection, id).await)
    }

    fn search(&self, query: String, limit: usize) -> StorageFuture<Vec<ConversationSearchResult>> {
        self.run(async move |connection| {
            let query = query.trim().to_lowercase();

            if query.is_empty() {
                return Ok(Vec::new());
            }

            let pattern = format!("%{query}%");
            let mut statement = connection
                .prepare(
                    "SELECT c.id, c.title, c.updated_at, m.id, m.sequence, \
                     COALESCE(substr(trim(m.content), 1, 240), '') \
                     FROM conversations c \
                     LEFT JOIN messages m ON m.id = ( \
                         SELECT id FROM messages \
                         WHERE conversation_id = c.id \
                           AND lower(content) LIKE ?1 \
                         ORDER BY sequence DESC LIMIT 1 \
                     ) \
                     WHERE (lower(c.title) LIKE ?1 OR m.id IS NOT NULL) \
                       AND NOT EXISTS(SELECT 1 FROM conversation_archives a WHERE a.conversation_id=c.id) \
                     ORDER BY c.updated_at DESC LIMIT ?2",
                )
                .await
                .map_err(db)?;

            let mut rows = statement
                .query(params![
                    pattern,
                    i64::try_from(limit.min(100)).map_err(super::invalid)?,
                ])
                .await
                .map_err(db)?;

            let mut result = Vec::new();

            while let Some(row) = rows.next().await.map_err(db)? {
                let title: String = row.get(1).map_err(db)?;
                let snippet: String = row.get(5).map_err(db)?;

                result.push(ConversationSearchResult {
                    conversation_id: ConversationId(as_u64(row.get(0).map_err(db)?)?),
                    message_id: row
                        .get::<Option<i64>>(3)
                        .map_err(db)?
                        .map(as_u64)
                        .transpose()?
                        .map(MessageId),
                    message_sequence: row.get::<Option<i64>>(4).map_err(db)?.map(MessageSequence),
                    title_highlights: highlights(&title, &query),
                    snippet_highlights: highlights(&snippet, &query),
                    title,
                    snippet,
                    updated_at: Timestamp(row.get(2).map_err(db)?),
                });
            }

            Ok(result)
        })
    }

    fn search_filtered(
        &self,
        query: String,
        filter: magenta_core::HistoryFilter,
        limit: usize,
    ) -> StorageFuture<Vec<ConversationSearchResult>> {
        if filter == magenta_core::HistoryFilter::default() {
            return self.search(query, limit);
        }
        self.run(async move |connection| {
            super::filtered::search(&connection, &query, filter, limit).await
        })
    }

    fn transcript(&self, id: ConversationId) -> StorageFuture<ConversationTranscript> {
        self.run(async move |connection| {
            let mut statement = connection.prepare(records::TRANSCRIPT).await.map_err(db)?;
            let mut rows = statement.query(params![as_i64(id.0)?]).await.map_err(db)?;
            let mut title = None;
            let mut messages = Vec::new();
            while let Some(row) = rows.next().await.map_err(db)? {
                if title.is_none() {
                    title = Some(row.get(0).map_err(db)?);
                }
                messages.push(TranscriptMessage {
                    role: records::parse_role(&row.get::<String>(1).map_err(db)?)?,
                    status: records::parse_status(&row.get::<String>(2).map_err(db)?)?,
                    content: row.get(3).map_err(db)?,
                    image_count: as_u64(row.get(4).map_err(db)?)?,
                });
            }
            let title = title.ok_or_else(|| {
                crate::failure(StorageErrorKind::NotFound, "conversation does not exist")
            })?;
            Ok(ConversationTranscript { title, messages })
        })
    }

    fn load(&self, id: ConversationId) -> StorageFuture<ConversationPage> {
        self.run(async move |connection| {
            let conversation = reading::read_conversation(&connection, id).await?;

            let page = reading::read_page(&connection, id, None, None).await?;

            Ok(ConversationPage { conversation, page })
        })
    }

    fn load_around(
        &self,
        id: ConversationId,
        sequence: MessageSequence,
    ) -> StorageFuture<ConversationPage> {
        self.run(async move |connection| {
            let conversation = reading::read_conversation(&connection, id).await?;
            let first = sequence.0.saturating_sub(24).max(0);

            let page =
                reading::read_range(&connection, id, first, sequence.0.saturating_add(25)).await?;

            if page.messages.is_empty() {
                return Err(super::failure(
                    StorageErrorKind::NotFound,
                    "search result message does not exist",
                ));
            }

            Ok(ConversationPage { conversation, page })
        })
    }

    fn earlier(&self, id: ConversationId, before: MessageSequence) -> StorageFuture<MessagePage> {
        self.run(async move |connection| {
            reading::read_page(&connection, id, Some(before), None).await
        })
    }

    fn later(&self, id: ConversationId, after: MessageSequence) -> StorageFuture<MessagePage> {
        self.run(async move |connection| {
            reading::read_page(&connection, id, None, Some(after)).await
        })
    }

    fn begin_turn(&self, input: BeginTurn) -> StorageFuture<PreparedTurn> {
        let this = self.clone();
        Box::pin(async move {
            if this.owner.get().is_none() {
                return Err(super::failure(
                    StorageErrorKind::Unavailable,
                    "storage has not been initialized",
                ));
            }
            let imported = super::attachments::import(&this.attachments_path, &input.attachments)?;

            let result = turns::begin_turn(
                &mut Self::connect_path(&this.path).await?,
                input,
                imported.clone(),
            )
            .await;

            if result.is_err() {
                super::attachments::remove_managed(&this.attachments_path, &imported);
            }

            result
        })
    }

    fn begin_regeneration(
        &self,
        id: ConversationId,
        target: MessageId,
        request_overhead_tokens: u64,
    ) -> StorageFuture<PreparedTurn> {
        self.run(async move |mut connection| {
            turns::regenerate(&mut connection, id, target, request_overhead_tokens).await
        })
    }

    fn begin_retry(
        &self,
        id: ConversationId,
        target: MessageId,
        generation: GenerationConfig,
        request_overhead_tokens: u64,
    ) -> StorageFuture<PreparedTurn> {
        self.run(async move |mut connection| {
            turns::retry(
                &mut connection,
                id,
                target,
                generation,
                request_overhead_tokens,
            )
            .await
        })
    }

    fn command_for_response(
        &self,
        conversation_id: ConversationId,
        assistant_message_id: MessageId,
    ) -> StorageFuture<Option<magenta_core::CommandId>> {
        self.run(async move |connection| {
            Ok(
                reading::read_replay_target(&connection, conversation_id, assistant_message_id)
                    .await?
                    .command_id,
            )
        })
    }

    fn workspace_review_target(
        &self,
        conversation_id: ConversationId,
        assistant_message_id: MessageId,
    ) -> StorageFuture<Option<(Conversation, StoredMessage)>> {
        self.run(async move |mut connection| {
            let transaction = connection.transaction().await.map_err(db)?;
            let target = reading::read_workspace_review_target(
                &transaction,
                conversation_id,
                assistant_message_id,
            )
            .await?;
            transaction.commit().await.map_err(db)?;
            Ok(target)
        })
    }

    fn finalize(&self, message: Message) -> StorageFuture<()> {
        self.run(async move |mut connection| {
            if message.role != MessageRole::Assistant || message.status == MessageStatus::Streaming
            {
                return Err(super::failure(
                    StorageErrorKind::InvalidData,
                    "only terminal assistant messages can be finalized",
                ));
            }

            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .await
                .map_err(db)?;

            let outcome = message
                .generation_outcome
                .as_ref()
                .map(serde_json::to_string)
                .transpose()
                .map_err(super::invalid)?;

            let failure = message
                .failure
                .as_ref()
                .map(serde_json::to_string)
                .transpose()
                .map_err(super::invalid)?;

            let changed = transaction
                .execute(
                    "UPDATE messages SET content=?1,status=?2,outcome=?3,failure=?4,thinking_duration_ms=?5 \
                     WHERE id=?6 AND conversation_id=?7 AND status='streaming'",
                    params![
                        message.content,
                        status_name(message.status),
                        outcome,
                        failure,
                        message.assistant_trace.thinking_duration_ms.map(as_i64).transpose()?,
                        as_i64(message.id.0)?,
                        as_i64(message.conversation_id.0)?,
                    ],
                )
                .await
                .map_err(db)?;

            if changed != 1 {
                return Err(super::failure(
                    StorageErrorKind::Conflict,
                    "message is no longer streaming",
                ));
            }

            trace::replace_trace(&transaction, message.id, &message.assistant_trace).await?;

            let timestamp = super::now()?;

            transaction
                .execute(
                    "UPDATE agent_runs SET status=?1,finished_at=?2 \
                     WHERE assistant_message_id=?3 AND status='running'",
                    params![run_status(message.status), timestamp, as_i64(message.id.0)?,],
                )
                .await
                .map_err(db)?;

            transaction
                .execute(
                    "UPDATE conversations SET updated_at=?1 WHERE id=?2",
                    params![timestamp, as_i64(message.conversation_id.0)?],
                )
                .await
                .map_err(db)?;

            transaction.commit().await.map_err(db)
        })
    }

    fn delete(&self, id: ConversationId) -> StorageFuture<()> {
        let this = self.clone();
        Box::pin(async move {
            if this.owner.get().is_none() {
                return Err(super::failure(
                    StorageErrorKind::Unavailable,
                    "storage has not been initialized",
                ));
            }

            let mut connection = Self::connect_path(&this.path).await?;
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .await
                .map_err(db)?;

            let managed = reading::read_managed_attachments(&transaction, id).await?;
            let changed = transaction
                .execute("DELETE FROM conversations WHERE id=?1", [as_i64(id.0)?])
                .await
                .map_err(db)?;

            if changed == 0 {
                return Err(super::failure(
                    StorageErrorKind::NotFound,
                    "conversation does not exist",
                ));
            }

            transaction.commit().await.map_err(db)?;
            super::attachments::remove_managed(&this.attachments_path, &managed);
            Ok(())
        })
    }

    fn pending_title(
        &self,
        id: ConversationId,
    ) -> StorageFuture<Option<magenta_core::PendingTitle>> {
        self.run(async move |connection| {
            let mut statement = connection
                .prepare(records::PENDING_TITLE)
                .await
                .map_err(db)?;
            let mut rows = statement.query([as_i64(id.0)?]).await.map_err(db)?;
            let Some(row) = rows.next().await.map_err(db)? else {
                return Ok(None);
            };
            records::pending_title(
                row.get(0).map_err(db)?,
                row.get(1).map_err(db)?,
                &row.get::<String>(2).map_err(db)?,
            )
            .map(Some)
        })
    }

    fn rename(&self, id: ConversationId, title: String) -> StorageFuture<()> {
        self.run(async move |connection| {
            let changed = connection
                .execute(
                    "UPDATE conversations SET title=?1,title_pending=0 WHERE id=?2",
                    params![title, as_i64(id.0)?],
                )
                .await
                .map_err(db)?;

            if changed == 0 {
                return Err(super::failure(
                    StorageErrorKind::NotFound,
                    "conversation does not exist",
                ));
            }
            Ok(())
        })
    }

    fn rename_if_current(
        &self,
        id: ConversationId,
        current: String,
        title: String,
    ) -> StorageFuture<bool> {
        self.run(async move |connection| {
            Ok(connection
                .execute(
                    "UPDATE conversations SET title=?1,title_pending=0 WHERE id=?2 AND title=?3 AND title_pending=1",
                    params![title, as_i64(id.0)?, current],
                )
                .await
                .map_err(db)?
                == 1)
        })
    }

    fn set_pinned(&self, id: ConversationId, pinned: bool) -> StorageFuture<()> {
        self.run(async move |connection| {
            let changed = connection
                .execute(
                    "UPDATE conversations SET pinned=?1 WHERE id=?2",
                    params![pinned, as_i64(id.0)?],
                )
                .await
                .map_err(db)?;

            if changed == 0 {
                return Err(super::failure(
                    StorageErrorKind::NotFound,
                    "conversation does not exist",
                ));
            }
            Ok(())
        })
    }

    fn upsert_assistant_trace(
        &self,
        message_id: MessageId,
        trace: AssistantTrace,
    ) -> StorageFuture<()> {
        self.run(async move |mut connection| {
            let transaction = connection
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .await
                .map_err(db)?;
            let duration = trace.thinking_duration_ms.map(as_i64).transpose()?;
            let changed = transaction
                .execute(
                    "UPDATE messages SET thinking_duration_ms=?1 WHERE id=?2",
                    params![duration, as_i64(message_id.0)?],
                )
                .await
                .map_err(db)?;
            if changed == 0 {
                return Err(super::failure(
                    StorageErrorKind::NotFound,
                    "assistant message does not exist",
                ));
            }
            trace::replace_trace(&transaction, message_id, &trace).await?;
            transaction.commit().await.map_err(db)
        })
    }
}
