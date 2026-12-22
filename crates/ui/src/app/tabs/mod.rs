use super::{AgentWorkbench, ConversationId, ConversationView, Entity, PromptComposer};

/// View state for one conversation, including a draft before its first send.
/// Streams and persistence belong to the window and can outlive this view.
pub(super) struct ConversationTab {
    pub(super) id: Option<ConversationId>,
    pub(super) composer: Entity<PromptComposer>,
    pub(super) conversation: Entity<ConversationView>,
    pub(super) workbench: Option<Entity<AgentWorkbench>>,
    pub(super) workbench_open: bool,
}
