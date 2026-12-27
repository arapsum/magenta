use gpui_kit::{Context, Window};
use magenta_core::{
    AgentApprovalDecision, AgentWorkspaceChange, ConversationId, MessageId, ProviderError,
};

use super::super::MainView;
use crate::components::conversation::{WorkspaceReviewAction, WorkspaceReviewStatus};

impl MainView {
    pub(crate) fn sync_run(&self, assistant_id: MessageId, cx: &mut Context<'_, Self>) {
        let Some(run) = self.response_runs.run_for_message(assistant_id) else {
            return;
        };
        let conversation_id = run.conversation.id;
        if let Some(tab) = self.tab_for_conversation(conversation_id)
            && let Some(snapshot) = self
                .response_runs
                .snapshot_for_conversation(conversation_id)
        {
            tab.conversation.update(cx, |conversation, cx| {
                conversation.apply_live_run(snapshot, cx);
                if run.save_state == super::RunSaveState::Saved {
                    conversation.remeasure_message(assistant_id);
                }
            });
            tab.composer.update(cx, |composer, cx| {
                composer
                    .set_generating(self.response_runs.has_active_for(Some(conversation_id)), cx);
            });
        }
        self.sync_sidebar_activity(conversation_id, cx);
        self.update_composer_availability(cx);
        if self.review_inbox.is_some() || self.session_board_is_open() {
            cx.notify();
        }
    }

    pub(crate) fn sync_sidebar_activity(
        &self,
        conversation_id: magenta_core::ConversationId,
        cx: &mut Context<'_, Self>,
    ) {
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.set_run_indicator(
                conversation_id,
                self.response_runs.indicator(conversation_id),
                cx,
            );
        });
    }

    fn notify_background_result(&mut self, id: ConversationId, activity: super::RunIndicator) {
        if Some(id) != self.tab.id {
            self.response_runs.mark_read(id);
            self.response_runs.unread.push_back((id, activity));
        }
    }

    pub(in crate::app) fn acknowledge_reply(
        &mut self,
        id: ConversationId,
        cx: &mut Context<'_, Self>,
    ) {
        if self.response_runs.mark_read(id) {
            self.sync_sidebar_activity(id, cx);
            cx.notify();
        }
    }

    pub(crate) fn complete_response_run(
        &mut self,
        assistant_id: MessageId,
        outcome: magenta_core::GenerationOutcome,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(message) = self.response_runs.complete(assistant_id, outcome) {
            self.notify_background_result(message.conversation_id, super::RunIndicator::NewReply);
            // The agent stream finishes the review before emitting completion.
            if let Some(run) = self.response_runs.runs.get_mut(&assistant_id)
                && !run.has_workspace_review()
            {
                run.controller = None;
            }
            self.sync_run(assistant_id, cx);
            self.save_run(assistant_id, window, cx);
        }
    }

    pub(crate) fn fail_response_run(
        &mut self,
        assistant_id: MessageId,
        error: &ProviderError,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        tracing::error!(
            provider = %error.provider.0,
            kind = ?error.kind,
            message_id = assistant_id.0,
            operation = "conversation.generate",
            "provider generation failed"
        );
        if let Some(message) = self.response_runs.fail(assistant_id, error) {
            self.notify_background_result(
                message.conversation_id,
                super::RunIndicator::FailedReply,
            );
            self.resolve_workspace_review(assistant_id, WorkspaceReviewAction::Finish, window, cx);
            self.save_run(assistant_id, window, cx);
        }
    }

    pub(crate) fn stop_run(
        &mut self,
        assistant_id: MessageId,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.response_runs.stop(assistant_id).is_some() {
            self.resolve_workspace_review(assistant_id, WorkspaceReviewAction::Finish, window, cx);
            self.save_run(assistant_id, window, cx);
        }
    }

    pub(crate) fn stop_active_run(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(conversation_id) = self.tab.id else {
            return;
        };
        let Some(message_id) = self
            .response_runs
            .run_for_conversation(conversation_id)
            .map(super::state::ResponseRun::assistant_id)
        else {
            return;
        };
        self.stop_run(message_id, window, cx);
    }

    pub(crate) fn decide_agent_approval(
        &mut self,
        message_id: MessageId,
        request_id: &str,
        decision: AgentApprovalDecision,
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .response_runs
            .decide_agent_approval(message_id, request_id, decision)
        {
            self.sync_run(message_id, cx);
        }
    }

    pub(crate) fn resolve_workspace_review(
        &mut self,
        message_id: MessageId,
        action: WorkspaceReviewAction,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.response_runs.control_tasks.contains_key(&message_id) {
            return;
        }
        let Some(run) = self.response_runs.runs.get_mut(&message_id) else {
            return;
        };
        let Some(controller) = run.controller.clone() else {
            return;
        };
        let pending = controller.is_workspace_review_for(message_id);
        let failed = matches!(
            run.workspace_review_status,
            Some(WorkspaceReviewStatus::Failed(_))
        );
        if run.is_active()
            || !action.is_available(pending, failed)
            || (controller.unsaved_review_decision().is_some()
                && action != WorkspaceReviewAction::Finish)
        {
            return;
        }

        let conversation_id = run.conversation.id;
        let saving_decision = controller.unsaved_review_decision();
        run.workspace_review_status = Some(WorkspaceReviewStatus::Running(action));
        let task = cx.spawn_in(window, async move |view, window| {
            let result = action.execute(&controller).await;
            _ = view.update_in(window, |main, window, cx| {
                main.response_runs.control_tasks.remove(&message_id);
                let Some(run) = main.response_runs.runs.get_mut(&message_id) else {
                    return;
                };
                match result {
                    Ok(()) => {
                        run.workspace_review_status = None;
                if action != WorkspaceReviewAction::Finish || saving_decision.is_some() {
                    let discarded=action==WorkspaceReviewAction::Discard || saving_decision==Some(magenta_core::AgentSessionState::Discarded);
                    let project=run.conversation.workspace_root.as_ref().map(|path|path.display().to_string()).unwrap_or_default();
                    main.recent_decisions.push_front((run.conversation.title.clone(),format!("{} · {project}",if discarded{"Changes discarded"}else{"Changes applied"})));
                    main.recent_decisions.truncate(50);
                }
                        if !controller.has_pending_workspace_review() {
                            run.controller = None;
                        }
                        let remove_run = run.controller.is_none()
                            && run.save_state == super::RunSaveState::Saved;
                        main.sync_run(message_id, cx);
                        if remove_run {
                            main.response_runs.remove_run(message_id);
                            main.show_next_review(conversation_id, window, cx);
                        }
                        if action != WorkspaceReviewAction::Finish || saving_decision.is_some() {
                            if let Some(workbench) = main.tab_for_conversation(conversation_id).and_then(|tab| tab.workbench.as_ref()) {
                                let discarded = action == WorkspaceReviewAction::Discard
                                    || saving_decision == Some(magenta_core::AgentSessionState::Discarded);
                                workbench.update(cx, |workbench, cx| {
                                    workbench.finish_review(discarded, cx);
                                });
                            }
                            main.invalidate_workspace(conversation_id, window, cx);
                        }
                        main.close_if_run_work_done(window);
                    }
                    Err(error) => {
                        run.workspace_review_status = Some(WorkspaceReviewStatus::Failed(action));
                        main.close_requested = super::super::CloseState::Open;
                        tracing::error!(message_id = message_id.0, ?action, %error, "workspace review failed");
                        main.sync_run(message_id, cx);
                    }
                }
                cx.notify();
            });
        });
        self.response_runs.control_tasks.insert(message_id, task);
        self.sync_run(message_id, cx);
    }

    pub(in crate::app) fn close_if_run_work_done(&self, window: &mut Window) {
        if self.close_requested.is_requested()
            && !self.coding_agents.closing()
            && self.operation == super::super::history::Operation::Idle
            && self.operation_task.is_none()
            && !self.response_runs.has_blocking_work()
        {
            window.remove_window();
        }
    }

    fn save_run(&mut self, message_id: MessageId, window: &Window, cx: &mut Context<'_, Self>) {
        if self.response_runs.save_tasks.contains_key(&message_id) {
            return;
        }
        let Some(message) = self.response_runs.message_for_save(message_id) else {
            return;
        };
        let completed = message.status == magenta_core::MessageStatus::Complete;
        self.response_runs.mark_saving(message_id);
        let history = self.history.clone();
        let weak = cx.weak_entity();
        let task = cx.spawn_in(window, async move |_, window| {
            let result = history.finalize(message).await;
            _ = weak.update_in(window, |main, window, cx| {
                main.response_runs.save_tasks.remove(&message_id);
                match result {
                    Ok(()) => {
                        let conversation = main
                            .response_runs
                            .run_for_message(message_id)
                            .map(|run| (run.conversation.id, run.conversation.generation.clone()));
                        let removed = main.response_runs.mark_saved(message_id);
                        if let Some((conversation_id, generation)) = conversation {
                            if completed {
                                main.request_title(
                                    conversation_id,
                                    super::super::history::TitleRequest::AfterReply(generation),
                                    window,
                                    cx,
                                );
                            }
                            main.sync_sidebar_activity(conversation_id, cx);
                            if removed {
                                main.show_next_review(conversation_id, window, cx);
                            }
                        }
                        main.refresh_summaries(window, cx);
                        main.continue_navigation(window, cx);
                        main.close_if_run_work_done(window);
                    }
                    Err(source) => {
                        let conversation_id = main
                            .response_runs
                            .run_for_message(message_id)
                            .map(|run| run.conversation.id);
                        main.response_runs.mark_save_failed(message_id);
                        if let Some(conversation_id) = conversation_id {
                            main.sync_sidebar_activity(conversation_id, cx);
                        }
                        main.close_requested = super::super::CloseState::Open;
                        tracing::error!(
                            kind = ?source.kind,
                            error = %source.source,
                            message_id = message_id.0,
                            operation = "response.save",
                            "response could not be saved; retaining per-message recovery state"
                        );
                    }
                }
                main.update_composer_availability(cx);
                cx.notify();
            });
        });
        self.response_runs.save_tasks.insert(message_id, task);
        self.sync_run(message_id, cx);
    }

    pub(crate) fn retry_unsaved_run(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.operation != super::super::history::Operation::Idle {
            return;
        }
        let Some(conversation_id) = self.tab.id else {
            return;
        };
        let Some(message_id) = self
            .response_runs
            .run_for_conversation(conversation_id)
            .filter(|run| run.is_unsaved())
            .map(super::state::ResponseRun::assistant_id)
        else {
            return;
        };
        self.response_runs.mark_pending_save(message_id);
        self.save_run(message_id, window, cx);
    }

    pub(crate) fn show_workspace_change(
        &mut self,
        id: ConversationId,
        change: AgentWorkspaceChange,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let active = self.tab.id == Some(id);
        if let Some(tab) = self.tab_for_conversation_mut(id)
            && let Some(workbench) = &tab.workbench
        {
            tab.workbench_open = true;
            workbench.update(cx, |workbench, cx| {
                if active {
                    workbench.prepare_to_show(window, cx);
                }
                workbench.show_change(change, window, cx);
            });
            if active {
                cx.notify();
            }
        }
    }

    pub(crate) fn invalidate_workspace(
        &self,
        id: ConversationId,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(tab) = self.tab_for_conversation(id)
            && let Some(workbench) = &tab.workbench
        {
            let visible = self.tab.id == Some(id) && tab.workbench_open;
            workbench.update(cx, |workbench, cx| {
                workbench.mark_workspace_invalidated(visible, window, cx);
            });
        }
    }
}

impl super::ResponseRunCoordinator {
    pub(crate) fn has_blocking_work(&self) -> bool {
        self.runs
            .values()
            .any(|run| run.is_active() || run.is_unsaved() || run.has_workspace_review())
            || !self.save_tasks.is_empty()
            || !self.control_tasks.is_empty()
    }
}
