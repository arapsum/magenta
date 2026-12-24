use std::sync::Arc;

use futures_util::StreamExt as _;
use magenta_core::{
    AssistantTrace, AttachmentDraft, BeginTurn, ChatProvider, CommandCatalog, CommandId,
    ContextBudgetReport, Conversation, ConversationId, ConversationMode, ConversationStore,
    EffortLevel, GenerationConfig, GenerationEvent, GenerationRequest, GenerationStream, Message,
    MessageId, MessageRole, MessageStatus, ModelDescriptor, conversation_title, select_context,
};

use crate::trace::traced_generation_stream;
use crate::{
    CommandResolution, CommandResolutionError, SendMessageError, TitleConversationError,
    apply_provider_prompt, resolve_normal, resolve_submission,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendTarget {
    New,
    /// A manually confirmed run, always in its own conversation.
    Task(String),
    Existing(ConversationId),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SendMessageInput {
    pub target: SendTarget,
    pub prompt: String,
    pub command_id: Option<CommandId>,
    pub attachments: Vec<AttachmentDraft>,
    pub generation: GenerationConfig,
}

impl SendMessageInput {
    pub(super) fn into_turn(
        self,
        catalog: Option<&dyn CommandCatalog>,
        workspace_root: Option<std::path::PathBuf>,
    ) -> Result<(BeginTurn, CommandResolution), SendMessageError> {
        let prompt = self.prompt.trim().to_owned();
        if prompt.is_empty() && self.attachments.is_empty() && self.command_id.is_none() {
            return Err(SendMessageError::EmptyPrompt);
        }
        let mode = if workspace_root.is_some() {
            ConversationMode::Agent
        } else {
            ConversationMode::Chat
        };
        let command = match &self.command_id {
            Some(command_id) => {
                let catalog = catalog.ok_or_else(|| CommandResolutionError::Unavailable {
                    command_id: command_id.clone(),
                })?;
                resolve_submission(
                    catalog,
                    &self.generation,
                    &mode,
                    Some(command_id),
                    &prompt,
                    !self.attachments.is_empty(),
                )?
            }
            None => resolve_normal(&prompt),
        };
        let title_pending = matches!(self.target, SendTarget::New) && !prompt.is_empty();
        let (conversation_id, title) = match self.target {
            SendTarget::Task(name) => {
                let permits = match workspace_root {
                    None => command.command_id.is_none(),
                    Some(_) => {
                        command.command_id == Some(CommandId::new("review"))
                            && command.tool_policy == magenta_core::AgentToolPolicy::ReadOnly
                    }
                };
                if !permits || !self.attachments.is_empty() {
                    return Err(SendMessageError::WorkspaceUnavailable);
                }
                if prompt.is_empty() || name.trim().is_empty() {
                    return Err(SendMessageError::EmptyPrompt);
                }
                let label = name.split_whitespace().collect::<Vec<_>>().join(" ");
                let label = label
                    .chars()
                    .take(magenta_core::PromptTemplate::MAX_NAME_CHARS)
                    .collect::<String>();
                (None, format!("Task · {label}"))
            }
            target => {
                let id = if let SendTarget::Existing(id) = target {
                    Some(id)
                } else {
                    None
                };
                (
                    id,
                    title_from_prompt(&command.title_seed, &self.attachments),
                )
            }
        };
        let turn = BeginTurn {
            conversation_id,
            title,
            title_pending,
            prompt,
            command_id: command.command_id.clone(),
            attachments: self.attachments,
            generation: self.generation,
            mode,
            workspace_root,
            request_overhead_tokens: command.request_overhead_tokens,
        };
        Ok((turn, command))
    }
}

pub struct PendingGeneration {
    pub conversation: Conversation,
    pub user_message: Message,
    pub assistant_message: Message,
    pub stream: GenerationStream,
    pub user_sequence: magenta_core::MessageSequence,
    pub assistant_sequence: magenta_core::MessageSequence,
    pub context_report: magenta_core::ContextBudgetReport,
}

#[derive(Clone)]
pub struct SendMessage {
    provider: Arc<dyn ChatProvider>,
    store: Arc<dyn ConversationStore>,
    command_catalog: Option<Arc<dyn CommandCatalog>>,
}

impl SendMessage {
    #[must_use]
    pub fn new(provider: Arc<dyn ChatProvider>, store: Arc<dyn ConversationStore>) -> Self {
        Self {
            provider,
            store,
            command_catalog: None,
        }
    }

    #[must_use]
    pub fn with_command_catalog(mut self, catalog: Arc<dyn CommandCatalog>) -> Self {
        self.command_catalog = Some(catalog);
        self
    }

    /// Estimate each text-only comparison request using each model's default effort.
    ///
    /// # Errors
    /// Rejects an empty or oversized prompt and invalid comparison choices.
    pub fn comparison_budgets(
        prompt: &str,
        models: [&ModelDescriptor; 2],
    ) -> Result<[ContextBudgetReport; 2], &'static str> {
        Self::comparison_budgets_with_efforts(
            prompt,
            models,
            models.map(|model| &model.default_effort),
        )
    }

    /// Estimate each text-only comparison request with the effort selected for its side.
    ///
    /// # Errors
    /// Rejects an empty or oversized prompt, unsupported efforts, identical
    /// model and effort choices, and models from different providers.
    pub fn comparison_budgets_with_efforts(
        prompt: &str,
        models: [&ModelDescriptor; 2],
        efforts: [&EffortLevel; 2],
    ) -> Result<[ContextBudgetReport; 2], &'static str> {
        comparison_requests(prompt, models, efforts)
            .map(|requests| requests.map(|(_, budget)| budget))
    }

    /// Start a plain chat comparison using each model's default effort.
    ///
    /// # Errors
    /// Both budgets and choices must be valid before either request starts.
    pub fn compare_text(
        &self,
        prompt: &str,
        models: [&ModelDescriptor; 2],
    ) -> Result<[GenerationStream; 2], &'static str> {
        self.compare_text_with_efforts(prompt, models, models.map(|model| &model.default_effort))
    }

    /// Start two temporary plain chat streams with independently selected efforts.
    /// Each stream consists of a provider request for the prompt alone.
    /// Drop either stream to cancel that request independently.
    ///
    /// # Errors
    /// Both budgets and choices must be valid before either request starts.
    pub fn compare_text_with_efforts(
        &self,
        prompt: &str,
        models: [&ModelDescriptor; 2],
        efforts: [&EffortLevel; 2],
    ) -> Result<[GenerationStream; 2], &'static str> {
        let requests = comparison_requests(prompt, models, efforts)?;
        Ok(requests.map(|(request, _)| self.provider.stream(request)))
    }

    /// Estimate the temporary request using the same context selection as sending it.
    /// Supply completed pairs in chronological order. Blank pairs are ignored.
    ///
    /// # Errors
    /// Rejects a blank prompt or one that exceeds the model's input budget.
    pub fn temporary_budget(
        generation: &GenerationConfig,
        completed: &[(String, String)],
        prompt: &str,
    ) -> Result<ContextBudgetReport, &'static str> {
        temporary_context(generation, completed, prompt).map(|(_, report)| report)
    }

    /// Start a plain chat stream with the current prompt and recent completed turns.
    /// The provider receives selected text from the in-memory session.
    /// Dropping the stream cancels the request.
    ///
    /// # Errors
    /// Rejects a blank prompt or one that exceeds the model's input budget.
    pub fn temporary_chat(
        &self,
        generation: &GenerationConfig,
        completed: &[(String, String)],
        prompt: &str,
    ) -> Result<GenerationStream, &'static str> {
        let (messages, _) = temporary_context(generation, completed, prompt)?;
        Ok(self.provider.stream(GenerationRequest {
            generation: generation.clone(),
            messages,
            instructions: None,
        }))
    }

    /// Commits the turn before starting the provider.
    ///
    /// # Errors
    /// Returns an error if the prompt is empty or persistence fails.
    pub async fn execute(
        &self,
        input: SendMessageInput,
    ) -> Result<PendingGeneration, SendMessageError> {
        let (turn, resolution) = input.into_turn(self.command_catalog.as_deref(), None)?;
        let prepared = self.store.begin_turn(turn).await?;
        let stream = traced_generation_stream(
            self.store.clone(),
            prepared.assistant_message.id,
            prepared.assistant_message.assistant_trace.clone(),
            self.provider.stream(GenerationRequest {
                generation: prepared.conversation.generation.clone(),
                messages: apply_provider_prompt(prepared.context, Some(&resolution)),
                instructions: resolution.instructions,
            }),
        );
        Ok(PendingGeneration {
            conversation: prepared.conversation,
            user_message: prepared.user_message,
            assistant_message: prepared.assistant_message,
            stream,
            user_sequence: prepared.user_sequence,
            assistant_sequence: prepared.assistant_sequence,
            context_report: prepared.context_report,
        })
    }

    /// Generates and conditionally persists a concise title for a new conversation.
    ///
    /// The conditional write prevents a late model response from replacing a manual rename.
    ///
    /// # Errors
    /// Returns an error when generation fails, produces no usable title, or storage is unavailable.
    pub async fn generate_title(
        &self,
        conversation_id: ConversationId,
        opening_prompt: &str,
        current_title: String,
        generation: GenerationConfig,
    ) -> Result<Option<String>, TitleConversationError> {
        let opening_prompt = opening_prompt.chars().take(4_000).collect::<String>();
        let request = format!(
            "Name this conversation from the opening message below. Return only a concise, specific noun phrase of 3 to 5 words and no more than 48 characters. Do not use quotation marks, markdown, ellipses, or a trailing period.\n\nOpening message:\n{opening_prompt}"
        );
        let message = Message {
            id: MessageId(0),
            conversation_id,
            role: MessageRole::User,
            command_id: None,
            content: request,
            status: MessageStatus::Complete,
            attachments: Vec::new(),
            generation_outcome: None,
            failure: None,
            assistant_trace: AssistantTrace::default(),
        };
        let mut stream = self.provider.stream(GenerationRequest {
            generation,
            messages: vec![message],
            instructions: None,
        });
        let mut output = String::new();
        let mut completed = false;
        while let Some(event) = stream.next().await {
            match event? {
                GenerationEvent::Started
                | GenerationEvent::ReasoningSummaryStarted { .. }
                | GenerationEvent::ReasoningSummaryDelta { .. }
                | GenerationEvent::ReasoningSummaryCompleted { .. } => {}
                GenerationEvent::TextDelta(delta)
                | GenerationEvent::TextDeltaWithPhase { delta, .. } => output.push_str(&delta),
                GenerationEvent::Completed(_) => {
                    completed = true;
                    break;
                }
            }
        }
        if !completed {
            return Err(TitleConversationError::Incomplete);
        }
        let title = conversation_title::normalize_generated(&output)
            .ok_or(TitleConversationError::Empty)?;
        let changed = self
            .store
            .rename_if_current(conversation_id, current_title, title.clone())
            .await?;
        Ok(changed.then_some(title))
    }
}

fn temporary_context(
    generation: &GenerationConfig,
    completed: &[(String, String)],
    prompt: &str,
) -> Result<(Vec<Message>, ContextBudgetReport), &'static str> {
    if prompt.trim().is_empty() {
        return Err("Enter a message to start a temporary reply.");
    }
    let messages = completed
        .iter()
        .filter(|(user, answer)| !user.trim().is_empty() && !answer.trim().is_empty())
        .flat_map(|(user, answer)| {
            [
                plain_message(MessageRole::User, user),
                plain_message(MessageRole::Assistant, answer),
            ]
        })
        .chain(std::iter::once(plain_message(MessageRole::User, prompt)))
        .collect::<Vec<_>>();
    select_context(&messages, generation.limits, 0)
        .map_err(|_| "This message exceeds the selected model’s input budget.")
}

fn comparison_requests(
    prompt: &str,
    [left, right]: [&ModelDescriptor; 2],
    [left_effort, right_effort]: [&EffortLevel; 2],
) -> Result<[(GenerationRequest, ContextBudgetReport); 2], &'static str> {
    if prompt.trim().is_empty() {
        return Err("Enter the question you want to compare.");
    }
    if left.provider != right.provider {
        return Err("Choose both models from the same provider.");
    }
    if left.id == right.id && left_effort.wire_value() == right_effort.wire_value() {
        return Err("Choose a different model or effort for one side.");
    }
    let question = plain_message(MessageRole::User, prompt);
    let request = |model: &ModelDescriptor, effort: &EffortLevel| {
        let available_efforts = if model.supported_efforts.is_empty() {
            std::slice::from_ref(&model.default_effort)
        } else {
            &model.supported_efforts
        };
        let effort = available_efforts
            .iter()
            .find(|supported| supported.wire_value() == effort.wire_value())
            .ok_or("A selected model no longer supports its chosen effort.")?;
        let (messages, report) =
            select_context(std::slice::from_ref(&question), model.limits, 0)
                .map_err(|_| "This question exceeds a selected model’s input budget.")?;
        let generation =
            GenerationConfig::new(model.provider.clone(), model.id.clone(), effort.clone())
                .with_limits(model.limits);
        Ok::<_, &'static str>((
            GenerationRequest {
                generation,
                messages,
                instructions: None,
            },
            report,
        ))
    };
    Ok([request(left, left_effort)?, request(right, right_effort)?])
}

fn plain_message(role: MessageRole, content: &str) -> Message {
    Message {
        id: MessageId(0),
        conversation_id: ConversationId(0),
        role,
        command_id: None,
        content: content.to_owned(),
        status: MessageStatus::Complete,
        attachments: Vec::new(),
        generation_outcome: None,
        failure: None,
        assistant_trace: AssistantTrace::default(),
    }
}

fn title_from_prompt(prompt: &str, attachments: &[AttachmentDraft]) -> String {
    let empty_title = attachments.first().map_or_else(
        || "New conversation".to_owned(),
        |attachment| format!("Image: {}", attachment.name),
    );

    conversation_title::fallback_from_prompt(prompt, &empty_title)
}

#[cfg(test)]
#[path = "../test/send_message.rs"]
mod tests;
