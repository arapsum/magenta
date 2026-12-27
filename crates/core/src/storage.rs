//! Durable conversation values and the persistence port. No database types cross this boundary.

use crate::activity::{ActivityPage, ReplyActivity, ToolActivity, ToolFilter};
use std::{error::Error, future::Future, ops::Range, pin::Pin};

use crate::{
    AgentRunId, AssistantTrace, AttachmentDraft, CommandId, Conversation, ConversationId,
    ConversationMode, GenerationConfig, Message, MessageId, MessageRole, MessageStatus, ProviderId,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(pub i64);

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
)]
pub struct MessageSequence(pub i64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingTitle {
    pub current: String,
    pub opening_prompt: String,
    pub generation: GenerationConfig,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationSummary {
    pub id: ConversationId,
    pub title: String,
    /// The opening prompt is still waiting for an automatic title.
    pub title_pending: bool,
    pub preview: String,
    pub pinned: bool,
    pub mode: ConversationMode,
    pub workspace_root: Option<std::path::PathBuf>,
    pub provider: ProviderId,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// Message criteria are conjunctive. The time range is inclusive at the
/// start and exclusive at the end, in milliseconds since the Unix epoch.
/// Archived history is always a separate scope.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryFilter {
    /// Match the exact saved folder. A display name can refer to several roots.
    pub workspace_root: Option<std::path::PathBuf>,
    pub role: Option<MessageRole>,
    pub since: Option<Timestamp>,
    pub before: Option<Timestamp>,
    pub has_code: bool,
    pub has_image: bool,
    pub archived: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationSearchResult {
    pub conversation_id: ConversationId,
    pub message_id: Option<MessageId>,
    pub message_sequence: Option<MessageSequence>,
    pub title: String,
    pub title_highlights: Vec<Range<usize>>,
    pub snippet: String,
    pub snippet_highlights: Vec<Range<usize>>,
    pub updated_at: Timestamp,
}

/// One saved message that matches a find query within a conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationMatch {
    pub message_id: MessageId,
    pub message_sequence: MessageSequence,
    pub snippet: String,
    pub snippet_highlights: Vec<Range<usize>>,
}

/// The original saved turn and conversation title at the time of branching.
/// The source may have been renamed or deleted since.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BranchOrigin {
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    pub message_sequence: MessageSequence,
    pub title: String,
}

/// A single snapshot of the saved conversation in chronological order.
/// Deliberately excludes project, provider and tool metadata.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationTranscript {
    pub title: String,
    pub messages: Vec<TranscriptMessage>,
}

/// The shareable fields of a saved message. Image names, bytes and paths
/// stay private. Message text is verbatim and may itself be sensitive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TranscriptMessage {
    pub role: MessageRole,
    pub status: MessageStatus,
    pub content: String,
    pub image_count: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredMessage {
    pub message: Message,
    pub sequence: MessageSequence,
    pub created_at: Timestamp,
    pub generation: GenerationConfig,
    pub omitted_context_messages: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessagePage {
    pub messages: Vec<StoredMessage>,
    pub older_cursor: Option<MessageSequence>,
    pub has_older: bool,
    pub newer_cursor: Option<MessageSequence>,
    pub has_newer: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversationPage {
    pub conversation: Conversation,
    pub page: MessagePage,
}

#[derive(Clone, Debug)]
pub struct BeginTurn {
    pub conversation_id: Option<ConversationId>,
    pub title: String,
    /// Only used when creating a conversation. Named tasks keep their own labels.
    pub title_pending: bool,
    pub prompt: String,
    pub command_id: Option<CommandId>,
    pub attachments: Vec<AttachmentDraft>,
    pub generation: GenerationConfig,
    pub mode: ConversationMode,
    pub workspace_root: Option<std::path::PathBuf>,
    pub request_overhead_tokens: u64,
}

pub struct PreparedTurn {
    pub conversation: Conversation,
    pub user_message: Message,
    pub assistant_message: Message,
    pub context: Vec<Message>,
    pub agent_run_id: Option<AgentRunId>,
    pub user_sequence: MessageSequence,
    pub assistant_sequence: MessageSequence,
    pub context_report: crate::ContextBudgetReport,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageErrorKind {
    Unavailable,
    InvalidData,
    UnsupportedVersion,
    NotFound,
    Conflict,
    ProjectChanged,
    TooManyAttachments,
    AttachmentUnreadable,
    UnsupportedAttachment,
    AnimatedImage,
    AttachmentTooLarge,
    ContextTooLarge,
}

#[derive(Debug, thiserror::Error)]
#[error("conversation storage operation failed ({kind:?})")]
pub struct StorageError {
    pub kind: StorageErrorKind,
    #[source]
    pub source: Box<dyn Error + Send + Sync>,
}

impl StorageError {
    #[must_use]
    pub fn new(kind: StorageErrorKind, source: impl Error + Send + Sync + 'static) -> Self {
        Self {
            kind,
            source: Box::new(source),
        }
    }
}

pub type StorageFuture<T> = Pin<Box<dyn Future<Output = Result<T, StorageError>> + Send + 'static>>;

/// Writes must be atomic. Finalization only changes the addressed streaming message.
pub trait ConversationStore: Send + Sync {
    fn initialize(&self) -> StorageFuture<()>;
    /// Recent conversations, excluding the archive.
    fn summaries(&self) -> StorageFuture<Vec<ConversationSummary>>;
    fn archived_summaries(&self) -> StorageFuture<Vec<ConversationSummary>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn set_archived(&self, _id: ConversationId, _archived: bool) -> StorageFuture<()> {
        unsupported_history_operation()
    }
    /// Final responses since the inclusive timestamp, newest first, excluding branch copies.
    fn reply_activity(&self, _since: Timestamp) -> StorageFuture<ActivityPage<ReplyActivity>> {
        unsupported_history_operation()
    }

    /// Search tool metadata across saved chats. Arguments and results stay in the reply.
    fn tool_activity(&self, _filter: ToolFilter) -> StorageFuture<ActivityPage<ToolActivity>> {
        unsupported_history_operation()
    }

    /// Find across the saved messages, including archived chats, in sequence order.
    fn find_in_conversation(
        &self,
        _id: ConversationId,
        _query: String,
    ) -> StorageFuture<Vec<ConversationMatch>> {
        unsupported_history_operation()
    }
    /// Find every eligible message in a conversation already selected by
    /// folder and archive scope. Keep the same role, date and content criteria.
    fn find_filtered_messages(
        &self,
        id: ConversationId,
        query: String,
        filter: HistoryFilter,
    ) -> StorageFuture<Vec<ConversationMatch>> {
        if filter.role.is_none()
            && filter.since.is_none()
            && filter.before.is_none()
            && !filter.has_code
            && !filter.has_image
        {
            self.find_in_conversation(id, query)
        } else {
            unsupported_history_operation()
        }
    }

    /// Copy history through a terminal assistant message into a detached conversation.
    fn branch(&self, _id: ConversationId, _through: MessageId) -> StorageFuture<ConversationPage> {
        unsupported_history_operation()
    }
    /// Return a saved text question as an unsent draft with its preceding history.
    /// When the question has no preceding messages, return no saved conversation.
    fn edit_branch(
        &self,
        _id: ConversationId,
        _question: MessageId,
    ) -> StorageFuture<(Option<ConversationPage>, String)> {
        unsupported_history_operation()
    }
    fn branch_origin(&self, _id: ConversationId) -> StorageFuture<Option<BranchOrigin>> {
        Box::pin(async { Ok(None) })
    }
    /// Search saved bookmarks by message text or conversation title, newest first.
    /// Archived conversations are excluded. `updated_at` is the bookmark time.
    fn bookmarks(
        &self,
        _query: String,
        _limit: usize,
    ) -> StorageFuture<Vec<ConversationSearchResult>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    /// Save or remove a bookmark on a message belonging to the conversation.
    /// A message must have a terminal status to be bookmarked.
    fn set_bookmarked(
        &self,
        _id: ConversationId,
        _message: MessageId,
        _bookmarked: bool,
    ) -> StorageFuture<()> {
        unsupported_history_operation()
    }
    /// Return bookmarked message IDs in sequence order, including in archived chats.
    fn bookmarked_messages(&self, _id: ConversationId) -> StorageFuture<Vec<MessageId>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn search(&self, query: String, limit: usize) -> StorageFuture<Vec<ConversationSearchResult>>;
    /// Return the latest matching message per chat in recency order.
    /// An empty phrase permits browsing by the criteria alone.
    fn search_filtered(
        &self,
        query: String,
        filter: HistoryFilter,
        limit: usize,
    ) -> StorageFuture<Vec<ConversationSearchResult>> {
        if filter == HistoryFilter::default() {
            self.search(query, limit)
        } else {
            unsupported_history_operation()
        }
    }
    /// Read every message in one consistent snapshot, independently of the UI page.
    /// Callers must check for streaming messages before exporting.
    fn transcript(&self, id: ConversationId) -> StorageFuture<ConversationTranscript>;
    fn load(&self, id: ConversationId) -> StorageFuture<ConversationPage>;
    fn load_around(
        &self,
        id: ConversationId,
        sequence: MessageSequence,
    ) -> StorageFuture<ConversationPage>;
    fn earlier(&self, id: ConversationId, before: MessageSequence) -> StorageFuture<MessagePage>;
    fn later(&self, id: ConversationId, after: MessageSequence) -> StorageFuture<MessagePage>;
    fn begin_turn(&self, input: BeginTurn) -> StorageFuture<PreparedTurn>;
    fn begin_regeneration(
        &self,
        id: ConversationId,
        target: MessageId,
        request_overhead_tokens: u64,
    ) -> StorageFuture<PreparedTurn>;
    fn begin_retry(
        &self,
        id: ConversationId,
        target: MessageId,
        generation: GenerationConfig,
        request_overhead_tokens: u64,
    ) -> StorageFuture<PreparedTurn>;
    /// Resolves the command for a replayable assistant response. Returns
    /// [`StorageErrorKind::ProjectChanged`] when the response belongs to
    /// a different project or conversation mode.
    fn command_for_response(
        &self,
        conversation_id: ConversationId,
        assistant_message_id: MessageId,
    ) -> StorageFuture<Option<CommandId>> {
        let _ = (conversation_id, assistant_message_id);
        Box::pin(async { Ok(None) })
    }
    /// Finds a finished assistant response and its conversation for workspace review recovery.
    fn workspace_review_target(
        &self,
        conversation_id: ConversationId,
        assistant_message_id: MessageId,
    ) -> StorageFuture<Option<(Conversation, StoredMessage)>> {
        let _ = (conversation_id, assistant_message_id);
        Box::pin(async { Ok(None) })
    }
    fn finalize(&self, message: Message) -> StorageFuture<()>;
    fn delete(&self, id: ConversationId) -> StorageFuture<()>;
    /// Read only the opening text and its model for an active chat awaiting a title.
    fn pending_title(&self, id: ConversationId) -> StorageFuture<Option<PendingTitle>>;
    fn rename(&self, id: ConversationId, title: String) -> StorageFuture<()>;
    /// Settle a pending automatic title only while the original label is still current.
    fn rename_if_current(
        &self,
        id: ConversationId,
        current: String,
        title: String,
    ) -> StorageFuture<bool>;
    fn set_pinned(&self, id: ConversationId, pinned: bool) -> StorageFuture<()>;
    fn upsert_assistant_trace(
        &self,
        message_id: MessageId,
        trace: AssistantTrace,
    ) -> StorageFuture<()>;
}

fn unsupported_history_operation<T: 'static>() -> StorageFuture<T> {
    Box::pin(async {
        Err(StorageError::new(
            StorageErrorKind::Unavailable,
            std::io::Error::other("conversation history operation is unavailable"),
        ))
    })
}
