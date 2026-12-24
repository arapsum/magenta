mod inbox;
mod persistence;
mod recovery;
mod state;
mod stream;

use std::collections::{HashMap, HashSet, VecDeque};

use gpui_kit::Task;
use magenta_core::{
    ConversationId, ConversationPage, Message, MessageId, MessageSequence, MessageStatus,
    StoredMessage, Timestamp,
};

use crate::components::conversation::{LiveRunMessage, LiveRunSnapshot};

pub(super) use inbox::{ReviewItem, ReviewState, ReviewTarget};
pub use state::{ResponseRun, RunSaveState};

pub use crate::components::sidebar::ConversationActivity as RunIndicator;

#[derive(Default)]
pub struct ResponseRunCoordinator {
    // Keep only the latest outcome per chat. Closing a tab or saving its
    // response must not remove a notification before the user sees it.
    unread: VecDeque<(ConversationId, RunIndicator)>,
    preview_task: Option<Task<()>>,
    unavailable_reviews: HashSet<ConversationId>,
    unavailable_review_projects: Vec<std::path::PathBuf>,
    queued_reviews:
        HashMap<ConversationId, VecDeque<magenta_application::RecoveredWorkspaceReview>>,
    pub(crate) runs: HashMap<MessageId, ResponseRun>,
    pub(crate) active_by_conversation: HashMap<ConversationId, MessageId>,
    pub(crate) stream_tasks: HashMap<MessageId, Task<()>>,
    pub(crate) save_tasks: HashMap<MessageId, Task<()>>,
    pub(crate) control_tasks: HashMap<MessageId, Task<()>>,
}

impl ResponseRunCoordinator {
    // Subsequent snapshots must not replace a generated or manual title
    // with the placeholder captured when the stream started.
    pub(super) fn rename_conversation(&mut self, id: ConversationId, title: &str) {
        if let Some(message) = self.active_by_conversation.get(&id)
            && let Some(run) = self.runs.get_mut(message)
        {
            title.clone_into(&mut run.conversation.title);
        }
        if let Some(queue) = self.queued_reviews.get_mut(&id) {
            for review in queue {
                title.clone_into(&mut review.conversation.title);
            }
        }
    }

    pub(crate) fn run_for_conversation(
        &self,
        conversation_id: ConversationId,
    ) -> Option<&ResponseRun> {
        let message_id = self.active_by_conversation.get(&conversation_id)?;
        self.runs.get(message_id)
    }

    pub(crate) fn run_for_message(&self, message_id: MessageId) -> Option<&ResponseRun> {
        self.runs.get(&message_id)
    }

    pub(crate) fn has_active_for(&self, conversation_id: Option<ConversationId>) -> bool {
        conversation_id
            .and_then(|id| self.run_for_conversation(id))
            .is_some_and(ResponseRun::is_active)
    }

    pub(crate) fn has_unsaved_for(&self, conversation_id: Option<ConversationId>) -> bool {
        conversation_id
            .and_then(|id| self.run_for_conversation(id))
            .is_some_and(ResponseRun::is_unsaved)
    }

    pub(crate) fn has_unfinalized_for(&self, conversation_id: Option<ConversationId>) -> bool {
        conversation_id
            .and_then(|id| self.run_for_conversation(id))
            .is_some_and(|run| run.save_state != RunSaveState::Saved)
    }

    pub(crate) fn blocks_deletion(&self, conversation_id: ConversationId) -> bool {
        self.unavailable_reviews.contains(&conversation_id)
            || self.queued_reviews.contains_key(&conversation_id)
            || self
                .run_for_conversation(conversation_id)
                .is_some_and(|run| {
                    run.is_active() || run.is_unsaved() || run.has_workspace_review()
                })
    }

    pub(crate) fn has_workspace_review_for(&self, conversation_id: Option<ConversationId>) -> bool {
        conversation_id.is_some_and(|id| {
            self.unavailable_reviews.contains(&id)
                || self.queued_reviews.contains_key(&id)
                || self
                    .run_for_conversation(id)
                    .is_some_and(ResponseRun::has_workspace_review)
        })
    }

    pub(crate) fn indicator(&self, conversation_id: ConversationId) -> Option<RunIndicator> {
        self.run_indicator(conversation_id).or_else(|| {
            self.unread
                .iter()
                .find(|(id, _)| *id == conversation_id)
                .map(|(_, indicator)| *indicator)
        })
    }

    pub(crate) fn is_unread(&self, conversation: ConversationId) -> bool {
        self.unread.iter().any(|(id, _)| *id == conversation)
    }

    pub(crate) fn latest_unread(&self) -> Option<ConversationId> {
        self.unread.back().map(|(id, _)| *id)
    }

    pub(crate) fn mark_read(&mut self, id: ConversationId) -> bool {
        let Some(position) = self.unread.iter().position(|(target, _)| *target == id) else {
            return false;
        };
        self.unread.remove(position);
        true
    }

    fn run_indicator(&self, conversation_id: ConversationId) -> Option<RunIndicator> {
        let run = self.run_for_conversation(conversation_id)?;
        if run.is_unsaved() {
            Some(RunIndicator::Unsaved)
        } else if run.owner_question().is_some() {
            Some(RunIndicator::AwaitingReply)
        } else if run.is_awaiting_approval() || (!run.is_active() && run.has_workspace_review()) {
            Some(RunIndicator::AwaitingApproval)
        } else if run.is_active() {
            Some(RunIndicator::Running)
        } else {
            None
        }
    }

    pub(crate) fn snapshot_for_conversation(
        &self,
        conversation_id: ConversationId,
    ) -> Option<LiveRunSnapshot> {
        self.run_for_conversation(conversation_id)
            .map(ResponseRun::snapshot)
    }

    pub(crate) fn overlay_page(&self, mut page: ConversationPage) -> ConversationPage {
        let Some(run) = self.run_for_conversation(page.conversation.id) else {
            return page;
        };

        if run.save_state == RunSaveState::Saved {
            return page;
        }
        for live in run.snapshot().messages {
            overlay_message(&mut page.page.messages, live);
        }
        page.page.messages.sort_by_key(|message| message.sequence);
        page.page.older_cursor = page.page.messages.first().map(|message| message.sequence);
        page.page.newer_cursor = page.page.messages.last().map(|message| message.sequence);
        page
    }

    pub(crate) fn message_for_save(&self, message_id: MessageId) -> Option<Message> {
        self.runs
            .get(&message_id)
            .map(ResponseRun::terminal_message)
    }

    pub(crate) fn mark_saved(&mut self, message_id: MessageId) -> bool {
        let Some(run) = self.runs.get_mut(&message_id) else {
            return false;
        };
        if run.has_workspace_review() {
            run.save_state = RunSaveState::Saved;
            self.stream_tasks.remove(&message_id);
            return false;
        }
        let run = self.runs.remove(&message_id).expect("run was present");
        self.active_by_conversation.remove(&run.conversation.id);
        self.stream_tasks.remove(&message_id);
        true
    }

    pub(crate) fn mark_save_failed(&mut self, message_id: MessageId) {
        if let Some(run) = self.runs.get_mut(&message_id) {
            run.save_state = RunSaveState::Failed;
        }
    }

    pub(crate) fn mark_saving(&mut self, message_id: MessageId) {
        if let Some(run) = self.runs.get_mut(&message_id) {
            run.save_state = RunSaveState::Saving;
        }
    }

    pub(crate) fn mark_pending_save(&mut self, message_id: MessageId) {
        if let Some(run) = self.runs.get_mut(&message_id) {
            run.save_state = RunSaveState::Pending;
        }
    }

    pub(crate) fn remove_run(&mut self, message_id: MessageId) {
        if let Some(run) = self.runs.remove(&message_id) {
            self.active_by_conversation.remove(&run.conversation.id);
        }
        self.stream_tasks.remove(&message_id);
        self.save_tasks.remove(&message_id);
        self.control_tasks.remove(&message_id);
    }

    pub(crate) fn stop_all_active(&mut self) {
        let active = self
            .runs
            .values()
            .filter(|run| run.is_active())
            .map(state::ResponseRun::assistant_id)
            .collect::<Vec<_>>();
        for message_id in active {
            let _ = self.stop(message_id);
        }
    }

    pub(crate) fn shutdown_messages(&self) -> Vec<Message> {
        self.runs
            .iter()
            .filter(|(message_id, run)| {
                !run.is_active()
                    && !self.save_tasks.contains_key(message_id)
                    && matches!(run.save_state, RunSaveState::Pending | RunSaveState::Failed)
            })
            .map(|(_, run)| run.terminal_message())
            .collect()
    }

    pub(crate) fn take_save_tasks(&mut self) -> Vec<Task<()>> {
        self.save_tasks.drain().map(|(_, task)| task).collect()
    }

    pub(crate) fn take_control_tasks(&mut self) -> Vec<Task<()>> {
        self.control_tasks.drain().map(|(_, task)| task).collect()
    }

    pub(crate) fn complete(
        &mut self,
        message_id: MessageId,
        outcome: magenta_core::GenerationOutcome,
    ) -> Option<Message> {
        let run = self.runs.get_mut(&message_id)?;
        let elapsed = duration_millis(run.progress.started_at.elapsed());
        mark_trace_terminal(
            &mut run.assistant.message,
            magenta_core::AssistantTraceStatus::Completed,
            elapsed,
        );
        run.mark_terminal(MessageStatus::Complete, Some(outcome), None);
        Some(run.terminal_message())
    }

    pub(crate) fn fail(
        &mut self,
        message_id: MessageId,
        error: &magenta_core::ProviderError,
    ) -> Option<Message> {
        let run = self.runs.get_mut(&message_id)?;
        let elapsed = duration_millis(run.progress.started_at.elapsed());
        mark_trace_terminal(
            &mut run.assistant.message,
            magenta_core::AssistantTraceStatus::Failed,
            elapsed,
        );
        run.mark_terminal(
            MessageStatus::Failed,
            None,
            Some(magenta_core::MessageFailure::from_provider_error(error)),
        );
        Some(run.terminal_message())
    }

    pub(crate) fn stop(&mut self, message_id: MessageId) -> Option<Message> {
        self.stream_tasks.remove(&message_id);
        let run = self.runs.get_mut(&message_id)?;
        if !run.is_active() {
            return None;
        }
        let elapsed = duration_millis(run.progress.started_at.elapsed());
        mark_trace_terminal(
            &mut run.assistant.message,
            magenta_core::AssistantTraceStatus::Stopped,
            elapsed,
        );
        for command in run.live_commands.values_mut() {
            if command.result.is_none() {
                command.result = Some(magenta_core::WorkspaceCommandResult {
                    status: magenta_core::WorkspaceCommandStatus::Cancelled,
                    exit_code: None,
                    duration_ms: 0,
                    stdout: command.stdout.clone(),
                    stderr: command.stderr.clone(),
                    truncated: false,
                });
            }
        }
        run.pending_approval = None;
        run.mark_terminal(MessageStatus::Stopped, None, None);
        Some(run.terminal_message())
    }

    pub(crate) fn decide_agent_approval(
        &mut self,
        message_id: MessageId,
        request_id: &str,
        decision: magenta_core::AgentApprovalDecision,
    ) -> bool {
        let Some(run) = self.runs.get_mut(&message_id) else {
            return false;
        };
        let matches_request = run
            .pending_approval
            .as_ref()
            .is_some_and(|(id, approval)| *id == message_id && approval.request_id == request_id);
        let sent = matches_request
            && run
                .controller
                .as_ref()
                .is_some_and(|controller| controller.decide(request_id, decision));
        if sent {
            run.pending_approval = None;
        }
        sent
    }

    pub(in crate::app) fn reply_to_owner_question(
        &mut self,
        message: MessageId,
        question: usize,
        reply: &str,
    ) -> bool {
        let Some(run) = self.runs.get_mut(&message) else {
            return false;
        };
        let sent = run
            .owner_question()
            .is_some_and(|pending| pending.id == question)
            && run
                .controller
                .as_ref()
                .is_some_and(|controller| controller.reply_to_owner_question(question, reply));
        if sent {
            run.progress.owner_question = None;
        }
        sent
    }

    pub(crate) fn insert_terminal(
        &mut self,
        message: Message,
        conversation: magenta_core::Conversation,
    ) {
        let message_id = message.id;
        let progress = crate::components::conversation::GenerationProgress::new(
            message_id,
            conversation.generation.provider.clone(),
            Some(conversation.generation.clone()),
        );
        self.active_by_conversation
            .insert(conversation.id, message_id);
        let generation = conversation.generation.clone();
        self.runs.insert(
            message_id,
            ResponseRun {
                conversation,
                user: None,
                assistant: crate::components::conversation::LiveRunMessage {
                    message,
                    sequence: None,
                    created_at: now(),
                    generation,
                    omitted_context_messages: 0,
                    replaces: None,
                },
                progress,
                streaming: false,
                controller: None,
                workspace_review_status: None,
                pending_approval: None,
                live_commands: HashMap::new(),
                save_state: RunSaveState::Failed,
            },
        );
    }
}

fn overlay_message(messages: &mut Vec<StoredMessage>, live: LiveRunMessage) {
    let index = live
        .replaces
        .and_then(|id| messages.iter().position(|item| item.message.id == id))
        .or_else(|| {
            messages
                .iter()
                .position(|item| item.message.id == live.message.id)
        });

    if let Some(index) = index {
        let item = &mut messages[index];
        item.message = live.message;
        item.generation = live.generation;
        if let Some(sequence) = live.sequence {
            item.sequence = sequence;
        }
        item.created_at = live.created_at;
        item.omitted_context_messages = live.omitted_context_messages;
        return;
    }

    let sequence = live.sequence.unwrap_or_else(|| {
        messages.last().map_or(MessageSequence(0), |item| {
            MessageSequence(item.sequence.0.saturating_add(1))
        })
    });
    messages.push(StoredMessage {
        message: live.message,
        sequence,
        created_at: live.created_at,
        generation: live.generation,
        omitted_context_messages: live.omitted_context_messages,
    });
}

pub fn now() -> Timestamp {
    Timestamp(chrono::Local::now().timestamp_millis())
}

pub fn mark_trace_terminal(
    message: &mut Message,
    status: magenta_core::AssistantTraceStatus,
    elapsed_ms: u64,
) {
    message.assistant_trace.thinking_duration_ms = Some(elapsed_ms);
    let finished_at = now();
    for entry in &mut message.assistant_trace.entries {
        if matches!(
            entry.status,
            magenta_core::AssistantTraceStatus::Streaming
                | magenta_core::AssistantTraceStatus::Requested
                | magenta_core::AssistantTraceStatus::Running
                | magenta_core::AssistantTraceStatus::AwaitingApproval
        ) {
            entry.status = status;
            entry.finished_at = Some(finished_at);
        }
    }
}

pub fn duration_millis(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
