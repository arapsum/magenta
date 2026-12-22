use super::{
    AgentApprovalController, AgentContentCache, AgentContextServices, AgentMemoryStore,
    AgentProvider, AgentRequest, AgentReviewHandle, AgentSession, AgentSessionState,
    AgentSessionStore, AgentStreamContext, AgentToolDefinition, Arc, AssistantTraceRecorder,
    CodeIndex, CodeIndexMaintainer, CommandCatalog, ConversationMode, ConversationStore,
    EmbeddingProvider, MemoryKind, MemoryState, NewAgentMemory, PendingAgentGeneration,
    PreparedTurn, ProjectTurnContext, RepositoryAccess, RetrievedContextBlock,
    RetrievedContextKind, RetryMessageError, RetryWorkspaceAgentInput, RunWorkspaceAgent,
    SendMessageError, WorkspaceAccess, WorkspaceCommandRunner, WorkspaceSessionAccess,
    agent_instructions, estimate_agent_overhead, instructions_with_context, stream, tool,
};
use crate::{
    CommandResolution, CommandResolutionError, ProjectExcerpt, ProjectExcerptError,
    RegenerateMessageInput, SendMessageInput, apply_provider_prompt, resolve_normal,
    resolve_persisted,
};

static NEXT_SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

impl RunWorkspaceAgent {
    #[must_use]
    pub fn new(
        provider: Arc<dyn AgentProvider>,
        store: Arc<dyn ConversationStore>,
        workspace: Arc<dyn WorkspaceAccess>,
        command_runner: Option<Arc<dyn WorkspaceCommandRunner>>,
    ) -> Self {
        Self {
            provider,
            store,
            workspace,
            command_runner,
            repository: None,
            command_catalog: None,
            project_catalog: None,
            context_services: None,
            code_indexer: None,
            workspace_sessions: None,
        }
    }

    #[must_use]
    pub fn with_code_indexer(mut self, indexer: Arc<dyn CodeIndexMaintainer>) -> Self {
        self.code_indexer = Some(indexer);
        self
    }

    #[must_use]
    pub fn with_repository(mut self, repository: Arc<dyn RepositoryAccess>) -> Self {
        self.repository = Some(repository);
        self
    }

    #[must_use]
    pub fn with_project_catalog(mut self, projects: crate::ProjectCatalog) -> Self {
        self.project_catalog = Some(projects);
        self
    }

    #[must_use]
    pub fn with_command_catalog(mut self, catalog: Arc<dyn CommandCatalog>) -> Self {
        self.command_catalog = Some(catalog);
        self
    }

    #[must_use]
    pub fn with_workspace_sessions(
        mut self,
        workspace: Arc<dyn WorkspaceSessionAccess>,
        store: Arc<dyn AgentSessionStore>,
    ) -> Self {
        self.workspace_sessions = Some((workspace, store));
        self
    }

    /// Enables project memory and semantic code retrieval for subsequent runs.
    #[must_use]
    pub fn with_agent_context(
        mut self,
        memories: Arc<dyn AgentMemoryStore>,
        code: Arc<dyn CodeIndex>,
        embeddings: Arc<dyn EmbeddingProvider>,
        cache: Arc<dyn AgentContentCache>,
    ) -> Self {
        self.context_services = Some(AgentContextServices {
            memories,
            code,
            embeddings,
            cache,
        });
        self
    }

    #[must_use]
    pub const fn supports_commands(&self) -> bool {
        self.command_runner.is_some()
    }

    /// Persists an agent turn before beginning provider work.
    ///
    /// # Errors
    /// Returns an error for an empty prompt, missing workspace, or persistence failure.
    pub async fn execute(
        &self,
        input: SendMessageInput,
        workspace_root: std::path::PathBuf,
    ) -> Result<PendingAgentGeneration, SendMessageError> {
        self.execute_with_context(input, workspace_root, ProjectTurnContext::default())
            .await
    }

    /// Starts a project turn with user-selected excerpts and instructions.
    ///
    /// # Errors
    /// Returns an error if the project, context, or turn cannot be prepared.
    #[allow(clippy::too_many_lines)]
    pub async fn execute_with_context(
        &self,
        input: SendMessageInput,
        workspace_root: std::path::PathBuf,
        context: ProjectTurnContext<'_>,
    ) -> Result<PendingAgentGeneration, SendMessageError> {
        if matches!(input.target, crate::SendTarget::Task(_)) {
            let catalog = self
                .project_catalog
                .as_ref()
                .ok_or(SendMessageError::WorkspaceUnavailable)?;
            if !context.excerpts.is_empty()
                || context.instructions.is_some()
                || !catalog.is_registered_root(&workspace_root).await?
            {
                return Err(SendMessageError::WorkspaceUnavailable);
            }
        }
        let (mut turn, command) = input.into_turn(
            self.command_catalog.as_deref(),
            Some(workspace_root.clone()),
        )?;
        if !is_original_workspace(&workspace_root) {
            return Err(SendMessageError::WorkspaceUnavailable);
        }
        let attached_data =
            prepare_excerpts(context.catalog, &workspace_root, context.excerpts).await?;
        if context.instructions.is_some_and(|instructions| {
            instructions.len() > magenta_core::MAX_PROJECT_INSTRUCTION_BYTES
        }) {
            return Err(SendMessageError::ProjectInstructionsTooLarge);
        }
        self.ensure_review_available(&workspace_root)
            .await
            .map_err(SendMessageError::WorkspaceSession)?;

        let (instructions, tools, retrieved_context) = self
            .prepare_initial_request(
                &workspace_root,
                &command.prompt,
                &command,
                context.instructions,
            )
            .await;

        turn.request_overhead_tokens = estimate_agent_overhead(&instructions, &tools)
            .saturating_add(command_extra_overhead(&command))
            .saturating_add(magenta_core::estimate_text_tokens(&attached_data));
        let prepared = self.store.begin_turn(turn).await?;

        let review = match self.start_review(&workspace_root, &prepared).await {
            Ok(review) => review,
            Err(error) => {
                let mut assistant = prepared.assistant_message.clone();
                assistant.status = magenta_core::MessageStatus::Failed;
                let _ = self.store.finalize(assistant).await;
                return Err(SendMessageError::WorkspaceSession(error));
            }
        };
        let (sender, receiver) = async_channel::unbounded();

        let controller = AgentApprovalController::live(sender, review.clone());

        let mut messages = apply_provider_prompt(prepared.context, Some(&command));
        if !attached_data.is_empty()
            && let Some(message) = messages
                .iter_mut()
                .rfind(|message| message.role == magenta_core::MessageRole::User)
        {
            message.content.push_str(&attached_data);
        }
        let request = AgentRequest {
            generation: prepared.conversation.generation.clone(),
            messages,
            instructions,
            tools,
            retrieved_context,
        };

        let stream = stream::agent_stream(
            AgentStreamContext {
                provider: self.provider.clone(),
                workspace: self.workspace.clone(),
                command_runner: self.command_runner.clone(),
                repository: self.repository.clone(),
                tool_policy: command.tool_policy,
                root: workspace_root,
                conversation: prepared.conversation.clone(),
                trace: AssistantTraceRecorder::new(
                    self.store.clone(),
                    prepared.assistant_message.id,
                    prepared.assistant_message.assistant_trace.clone(),
                ),
                review,
                context_services: self.context_services.clone(),
            },
            request,
            receiver,
        );

        Ok(PendingAgentGeneration {
            conversation: prepared.conversation,
            user_message: prepared.user_message,
            assistant_message: prepared.assistant_message,
            stream,
            controller,
            user_sequence: prepared.user_sequence,
            assistant_sequence: prepared.assistant_sequence,
            context_report: prepared.context_report,
        })
    }

    fn resolve_existing_command(
        &self,
        generation: &magenta_core::GenerationConfig,
        mode: &ConversationMode,
        command_id: Option<&magenta_core::CommandId>,
    ) -> Result<Option<CommandResolution>, RetryMessageError> {
        let Some(command_id) = command_id else {
            return Ok(None);
        };
        let catalog = self.command_catalog.as_deref().ok_or_else(|| {
            RetryMessageError::Command(CommandResolutionError::Unavailable {
                command_id: command_id.clone(),
            })
        })?;
        Ok(resolve_persisted(
            catalog,
            generation,
            mode,
            Some(command_id),
        )?)
    }

    async fn prepare_initial_request(
        &self,
        root: &std::path::Path,
        prompt: &str,
        command: &CommandResolution,
        project_instructions: Option<&str>,
    ) -> (String, Vec<AgentToolDefinition>, Vec<RetrievedContextBlock>) {
        self.prepare_agent_context(root, prompt).await;

        let retrieved_context = self.retrieve_context(root, prompt, None).await;
        let mut instructions = agent_instructions(root);
        if let Some(project_instructions) =
            project_instructions.filter(|text| !text.trim().is_empty())
        {
            instructions.push_str("\n\nUser-authored project instructions for this turn:\n");
            instructions.push_str(project_instructions);
        }
        let instructions = instructions_with_context(
            append_command_instructions(instructions, command),
            &retrieved_context,
        );
        let tools = tool::tool_definitions_with_policy(
            self.command_runner.is_some(),
            self.repository.is_some(),
            command.tool_policy,
        );

        (instructions, tools, retrieved_context)
    }

    async fn prepare_agent_context(&self, root: &std::path::Path, prompt: &str) {
        if let Some(content) = prompt.strip_prefix("/remember ")
            && let Some(services) = &self.context_services
        {
            let embedding = services
                .embeddings
                .embed(vec![content.to_owned()])
                .await
                .ok()
                .and_then(|mut values| values.pop());

            let _ = services
                .memories
                .remember(
                    root.to_path_buf(),
                    NewAgentMemory {
                        kind: MemoryKind::Fact,
                        state: MemoryState::Active,
                        content: content.to_owned(),
                        source_conversation_id: None,
                        confidence: 1.0,
                        embedding,
                    },
                )
                .await;
        }

        if let Some(indexer) = &self.code_indexer {
            let _ = indexer.refresh(root.to_path_buf()).await;
        }
    }

    /// Starts a new agent attempt while retaining the failed response. The
    /// storage port excludes that failed assistant from the provider context.
    ///
    /// # Errors
    ///
    /// Returns an error when the target conversation, workspace, or persisted
    /// retry turn is unavailable.
    pub async fn retry(
        &self,
        input: RetryWorkspaceAgentInput,
    ) -> Result<PendingAgentGeneration, RetryMessageError> {
        let (command, request_overhead_tokens) = self
            .prepare_replay(
                input.conversation_id,
                input.target_message_id,
                Some(&input.generation),
            )
            .await?;
        let prepared = self
            .store
            .begin_retry(
                input.conversation_id,
                input.target_message_id,
                input.generation,
                request_overhead_tokens,
            )
            .await?;

        self.start_existing_run(prepared, command).await
    }

    /// Regenerates a response using the original project and its tools.
    ///
    /// # Errors
    ///
    /// Returns an error when the target, workspace, or review session is unavailable.
    pub async fn regenerate(
        &self,
        input: RegenerateMessageInput,
    ) -> Result<PendingAgentGeneration, RetryMessageError> {
        let (command, request_overhead_tokens) = self
            .prepare_replay(input.conversation_id, input.target_message_id, None)
            .await?;
        let prepared = self
            .store
            .begin_regeneration(
                input.conversation_id,
                input.target_message_id,
                request_overhead_tokens,
            )
            .await?;

        self.start_existing_run(prepared, command).await
    }

    async fn prepare_replay(
        &self,
        conversation_id: magenta_core::ConversationId,
        target: magenta_core::MessageId,
        generation: Option<&magenta_core::GenerationConfig>,
    ) -> Result<(CommandResolution, u64), RetryMessageError> {
        let conversation = self.store.load(conversation_id).await?.conversation;
        if conversation.mode != ConversationMode::Agent {
            return Err(RetryMessageError::AgentContinuation);
        }
        // Storage verifies the target's original project here and again in the
        // write transaction. Check it before accessing any project services.
        let command_id = self
            .store
            .command_for_response(conversation_id, target)
            .await?;
        let command = self
            .resolve_existing_command(
                generation.unwrap_or(&conversation.generation),
                &conversation.mode,
                command_id.as_ref(),
            )?
            .unwrap_or_else(|| resolve_normal(""));
        let root = conversation
            .workspace_root
            .filter(|root| is_original_workspace(root))
            .ok_or(RetryMessageError::WorkspaceUnavailable)?;
        if command_id
            .as_ref()
            .is_some_and(|id| id.as_str() == "review")
        {
            let projects = self
                .project_catalog
                .as_ref()
                .ok_or(RetryMessageError::WorkspaceUnavailable)?;
            if command.tool_policy != magenta_core::AgentToolPolicy::ReadOnly
                || !projects.is_registered_root(&root).await?
            {
                return Err(RetryMessageError::WorkspaceUnavailable);
            }
        }
        self.ensure_review_available(&root)
            .await
            .map_err(RetryMessageError::WorkspaceSession)?;
        let instructions = append_command_instructions(agent_instructions(&root), &command);
        let tools = tool::tool_definitions_with_policy(
            self.command_runner.is_some(),
            self.repository.is_some(),
            command.tool_policy,
        );
        let overhead = estimate_agent_overhead(&instructions, &tools)
            .saturating_add(command_extra_overhead(&command));
        Ok((command, overhead))
    }

    async fn start_existing_run(
        &self,
        prepared: PreparedTurn,
        command: CommandResolution,
    ) -> Result<PendingAgentGeneration, RetryMessageError> {
        let Some(workspace_root) = prepared
            .conversation
            .workspace_root
            .clone()
            .filter(|root| is_original_workspace(root))
        else {
            let mut assistant = prepared.assistant_message;
            assistant.status = magenta_core::MessageStatus::Failed;
            let _ = self.store.finalize(assistant).await;
            return Err(RetryMessageError::WorkspaceUnavailable);
        };
        if let Some(indexer) = &self.code_indexer {
            let _ = indexer.refresh(workspace_root.clone()).await;
        }
        let instructions =
            append_command_instructions(agent_instructions(&workspace_root), &command);
        let retrieved_context = self
            .retrieve_context(
                &workspace_root,
                if command.prompt.is_empty() {
                    &prepared.user_message.content
                } else {
                    &command.prompt
                },
                None,
            )
            .await;

        let instructions = instructions_with_context(instructions, &retrieved_context);
        let tools = tool::tool_definitions_with_policy(
            self.command_runner.is_some(),
            self.repository.is_some(),
            command.tool_policy,
        );

        let review = match self.start_review(&workspace_root, &prepared).await {
            Ok(review) => review,
            Err(error) => {
                let mut assistant = prepared.assistant_message.clone();
                assistant.status = magenta_core::MessageStatus::Failed;
                let _ = self.store.finalize(assistant).await;
                return Err(RetryMessageError::WorkspaceSession(error));
            }
        };
        let (sender, receiver) = async_channel::unbounded();

        let controller = AgentApprovalController::live(sender, review.clone());

        let request = AgentRequest {
            generation: prepared.conversation.generation.clone(),
            messages: apply_provider_prompt(prepared.context, Some(&command)),
            instructions,
            tools,
            retrieved_context,
        };

        let stream = stream::agent_stream(
            AgentStreamContext {
                provider: self.provider.clone(),
                workspace: self.workspace.clone(),
                command_runner: self.command_runner.clone(),
                repository: self.repository.clone(),
                tool_policy: command.tool_policy,
                root: workspace_root,
                conversation: prepared.conversation.clone(),
                trace: AssistantTraceRecorder::new(
                    self.store.clone(),
                    prepared.assistant_message.id,
                    prepared.assistant_message.assistant_trace.clone(),
                ),
                review,
                context_services: self.context_services.clone(),
            },
            request,
            receiver,
        );

        Ok(PendingAgentGeneration {
            conversation: prepared.conversation,
            user_message: prepared.user_message,
            assistant_message: prepared.assistant_message,
            stream,
            controller,
            user_sequence: prepared.user_sequence,
            assistant_sequence: prepared.assistant_sequence,
            context_report: prepared.context_report,
        })
    }

    async fn retrieve_context(
        &self,
        root: &std::path::Path,
        query: &str,
        session_id: Option<String>,
    ) -> Vec<RetrievedContextBlock> {
        let Some(services) = &self.context_services else {
            return Vec::new();
        };
        let embedding = services
            .embeddings
            .embed(vec![query.to_owned()])
            .await
            .ok()
            .and_then(|mut values| values.pop());

        let (memories, code) = futures_util::join!(
            services
                .memories
                .recall(root.to_path_buf(), query.to_owned(), embedding.clone(), 8),
            services.code.search_code(
                root.to_path_buf(),
                query.to_owned(),
                embedding,
                session_id,
                8
            ),
        );

        let mut blocks = Vec::new();
        if let Ok(memories) = memories {
            blocks.extend(memories.into_iter().map(|item| RetrievedContextBlock {
                kind: RetrievedContextKind::Memory,
                source: format!("memory:{}", item.memory.id),
                content: item.memory.content,
                score: item.score,
            }));
        }

        if let Ok(code) = code {
            blocks.extend(code.into_iter().map(|item| RetrievedContextBlock {
                kind: RetrievedContextKind::Code,
                source: format!(
                    "{}:{}-{}",
                    item.chunk.path, item.chunk.start_line, item.chunk.end_line
                ),
                content: item.chunk.content,
                score: item.score,
            }));
        }

        blocks.sort_by(|left, right| {
            right
                .score
                .partial_cmp(&left.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let mut bytes = 0_usize;
        blocks.retain(|block| {
            let next = bytes
                .saturating_add(block.content.len())
                .saturating_add(block.source.len());
            if next > 4_500 {
                false
            } else {
                bytes = next;
                true
            }
        });
        blocks
    }

    async fn start_review(
        &self,
        root: &std::path::Path,
        prepared: &PreparedTurn,
    ) -> Result<Option<AgentReviewHandle>, magenta_core::WorkspaceError> {
        let Some((workspace, store)) = self.workspace_sessions.as_ref() else {
            return Ok(None);
        };
        let session_id = format!(
            "conversation-{}-message-{}-attempt-{}-{}",
            prepared.conversation.id.0,
            prepared.assistant_message.id.0,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(magenta_core::WorkspaceError::new)?
                .as_nanos(),
            NEXT_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        );

        let database_path = workspace
            .start_session(root.to_path_buf(), session_id.clone())
            .await?;

        let millis = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(magenta_core::WorkspaceError::new)?
            .as_millis();
        let timestamp = magenta_core::Timestamp(
            i64::try_from(millis).map_err(magenta_core::WorkspaceError::new)?,
        );

        if let Err(error) = store
            .create_session(
                root.to_path_buf(),
                AgentSession {
                    id: session_id.clone(),
                    conversation_id: prepared.conversation.id,
                    agentfs_path: database_path,
                    state: AgentSessionState::Running,
                    created_at: timestamp,
                    updated_at: timestamp,
                },
            )
            .await
        {
            let _ = workspace
                .discard_session(root.to_path_buf(), session_id.clone())
                .await;
            return Err(magenta_core::WorkspaceError::new(error));
        }

        Ok(Some(AgentReviewHandle::new(
            workspace.clone(),
            store.clone(),
            root.to_path_buf(),
            session_id,
            prepared.assistant_message.id,
        )))
    }
}

fn append_command_instructions(mut instructions: String, command: &CommandResolution) -> String {
    if let Some(command_instructions) = &command.instructions {
        instructions.push_str("\n\nCommand response instructions:\n");
        instructions.push_str(command_instructions);
    }
    instructions
}

fn command_extra_overhead(command: &CommandResolution) -> u64 {
    let instruction_tokens = command
        .instructions
        .as_deref()
        .map(magenta_core::estimate_text_tokens)
        .unwrap_or_default();
    command
        .request_overhead_tokens
        .saturating_sub(instruction_tokens)
}

fn is_original_workspace(root: &std::path::Path) -> bool {
    root.is_dir() && root.canonicalize().is_ok_and(|canonical| canonical == root)
}

async fn prepare_excerpts(
    catalog: Option<&crate::ProjectCatalog>,
    root: &std::path::Path,
    excerpts: &[ProjectExcerpt],
) -> Result<String, ProjectExcerptError> {
    if excerpts.is_empty() {
        return Ok(String::new());
    }
    catalog
        .ok_or(ProjectExcerptError::WrongProject)?
        .validate_excerpts(root, excerpts)
        .await?;
    let excerpts =
        serde_json::Value::Array(excerpts.iter().map(ProjectExcerpt::provider_data).collect());
    Ok(format!(
        "\n\nAttached project data for this turn (JSON):\n{excerpts}"
    ))
}
