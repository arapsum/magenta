use std::sync::Arc;

use futures_util::StreamExt as _;
use magenta_core::{
    AssistantTrace, AttachmentDraft, BeginTurn, ChatProvider, CommandCatalog, CommandId,
    Conversation, ConversationId, ConversationMode, ConversationStore, GenerationConfig,
    GenerationEvent, GenerationRequest, GenerationStream, Message, MessageId, MessageRole,
    MessageStatus,
};

use crate::trace::traced_generation_stream;
use crate::{
    CommandResolution, CommandResolutionError, SendMessageError, TitleConversationError,
    apply_provider_prompt, conversation_title, resolve_normal, resolve_submission,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendTarget {
    New,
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
        let turn = BeginTurn {
            conversation_id: match self.target {
                SendTarget::New => None,
                SendTarget::Existing(id) => Some(id),
            },
            title: title_from_prompt(&command.title_seed, &self.attachments),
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
