use magenta_core::Timestamp;
use magenta_core::activity::{ActivityPage, ReplyActivity, ToolActivity, ToolFilter};
use std::sync::Arc;

use magenta_core::{
    BranchOrigin, ConversationId, ConversationMatch, ConversationPage, ConversationSearchResult,
    ConversationStore, ConversationSummary, Message, MessageId, MessagePage, MessageSequence,
    StorageFuture,
};

/// Application entry point for history operations, shared by the desktop views.
#[derive(Clone)]
pub struct ConversationHistory {
    store: Arc<dyn ConversationStore>,
}

impl ConversationHistory {
    #[must_use]
    pub fn new(store: Arc<dyn ConversationStore>) -> Self {
        Self { store }
    }

    pub fn initialize(&self) -> StorageFuture<()> {
        self.store.initialize()
    }

    pub fn summaries(&self) -> StorageFuture<Vec<ConversationSummary>> {
        self.store.summaries()
    }

    pub fn archived_summaries(&self) -> StorageFuture<Vec<ConversationSummary>> {
        self.store.archived_summaries()
    }

    pub fn set_archived(&self, id: ConversationId, archived: bool) -> StorageFuture<()> {
        self.store.set_archived(id, archived)
    }

    /// Final responses since the inclusive timestamp, newest first, excluding branch copies.
    pub fn reply_activity(&self, since: Timestamp) -> StorageFuture<ActivityPage<ReplyActivity>> {
        self.store.reply_activity(since)
    }

    /// Search tool metadata across saved chats. Arguments and results stay in the reply.
    pub fn tool_activity(&self, filter: ToolFilter) -> StorageFuture<ActivityPage<ToolActivity>> {
        self.store.tool_activity(filter)
    }

    pub fn bookmarks(
        &self,
        query: String,
        limit: usize,
    ) -> StorageFuture<Vec<ConversationSearchResult>> {
        self.store.bookmarks(query, limit)
    }

    pub fn bookmarked_messages(&self, id: ConversationId) -> StorageFuture<Vec<MessageId>> {
        self.store.bookmarked_messages(id)
    }

    pub fn set_bookmarked(
        &self,
        id: ConversationId,
        message: MessageId,
        bookmarked: bool,
    ) -> StorageFuture<()> {
        self.store.set_bookmarked(id, message, bookmarked)
    }

    pub fn find_in_conversation(
        &self,
        id: ConversationId,
        query: String,
    ) -> StorageFuture<Vec<ConversationMatch>> {
        self.store.find_in_conversation(id, query)
    }

    pub fn find_filtered_messages(
        &self,
        id: ConversationId,
        query: String,
        filter: magenta_core::HistoryFilter,
    ) -> StorageFuture<Vec<ConversationMatch>> {
        self.store.find_filtered_messages(id, query, filter)
    }

    pub fn branch(
        &self,
        id: ConversationId,
        through: MessageId,
    ) -> StorageFuture<ConversationPage> {
        self.store.branch(id, through)
    }

    pub fn edit_branch(
        &self,
        id: ConversationId,
        question: MessageId,
    ) -> StorageFuture<(Option<ConversationPage>, String)> {
        self.store.edit_branch(id, question)
    }

    pub fn branch_origin(&self, id: ConversationId) -> StorageFuture<Option<BranchOrigin>> {
        self.store.branch_origin(id)
    }

    pub fn search(
        &self,
        query: String,
        limit: usize,
    ) -> StorageFuture<Vec<ConversationSearchResult>> {
        self.store.search(query, limit)
    }

    pub fn search_filtered(
        &self,
        query: String,
        filter: magenta_core::HistoryFilter,
        limit: usize,
    ) -> StorageFuture<Vec<ConversationSearchResult>> {
        self.store.search_filtered(query, filter, limit)
    }

    /// Load the shareable fields from all saved pages in one snapshot.
    pub fn transcript(
        &self,
        id: ConversationId,
    ) -> StorageFuture<magenta_core::ConversationTranscript> {
        self.store.transcript(id)
    }

    pub fn load(&self, id: ConversationId) -> StorageFuture<ConversationPage> {
        self.store.load(id)
    }

    pub fn load_around(
        &self,
        id: ConversationId,
        sequence: MessageSequence,
    ) -> StorageFuture<ConversationPage> {
        self.store.load_around(id, sequence)
    }

    pub fn earlier(
        &self,
        id: ConversationId,
        before: MessageSequence,
    ) -> StorageFuture<MessagePage> {
        self.store.earlier(id, before)
    }

    pub fn later(&self, id: ConversationId, after: MessageSequence) -> StorageFuture<MessagePage> {
        self.store.later(id, after)
    }

    pub fn finalize(&self, message: Message) -> StorageFuture<()> {
        self.store.finalize(message)
    }

    pub fn delete(&self, id: ConversationId) -> StorageFuture<()> {
        self.store.delete(id)
    }

    pub fn pending_title(
        &self,
        id: ConversationId,
    ) -> StorageFuture<Option<magenta_core::PendingTitle>> {
        self.store.pending_title(id)
    }

    pub fn rename(&self, id: ConversationId, title: String) -> StorageFuture<()> {
        self.store.rename(id, title)
    }

    pub fn rename_if_current(
        &self,
        id: ConversationId,
        current: String,
        title: String,
    ) -> StorageFuture<bool> {
        self.store.rename_if_current(id, current, title)
    }

    pub fn set_pinned(&self, id: ConversationId, pinned: bool) -> StorageFuture<()> {
        self.store.set_pinned(id, pinned)
    }
}
