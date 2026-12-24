//! Metadata for local activity reports. These types deliberately omit message
//! bodies, tool arguments and tool results.
use std::path::PathBuf;

use crate::{
    AssistantTraceStatus, ConversationId, MessageId, MessageSequence, MessageStatus, ModelId,
    ProviderId, Timestamp, TokenUsage,
};

/// Maximum number of final responses to load before flagging a partial report.
pub const MAX_ACTIVITY_REPLIES: usize = 20_000;
/// Maximum number of matching tool events to return at once.
pub const MAX_TOOL_RESULTS: usize = 100;

/// A bounded read. Consumers must identify partial results to the reader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActivityPage<T> {
    pub entries: Vec<T>,
    pub has_more: bool,
}

/// One final response, attributed to its original run, including archived chats.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReplyActivity {
    pub created_at: Timestamp,
    pub provider: ProviderId,
    pub model: ModelId,
    pub workspace_root: Option<PathBuf>,
    pub status: MessageStatus,
    /// Usage from the final request only, if it was reported.
    pub usage: Option<TokenUsage>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolFilter {
    /// A literal substring of the tool name, label, status or chat title.
    pub query: String,
    pub problems_only: bool,
}

/// A trace entry and the precise location of the original response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolActivity {
    pub conversation_id: ConversationId,
    pub message_id: MessageId,
    pub sequence: MessageSequence,
    pub conversation_title: String,
    pub tool: String,
    pub title: String,
    pub status: AssistantTraceStatus,
    pub time: Timestamp,
}
