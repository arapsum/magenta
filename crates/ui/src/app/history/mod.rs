mod conversation_operations;
mod operations;

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};
use magenta_application::{
    PendingAgentGeneration, PendingGeneration, SendMessageError, SendMessageInput, SendTarget,
};
use magenta_core::{AttachmentDraft, Conversation, ConversationId, ConversationSearchResult};

use super::{AccountState, CloseState, MainView, StorageState};
use crate::{
    MagentaError,
    components::{agent_workbench::AgentWorkbench, prompt_input::PromptRequest},
    notification_for_error,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operation {
    Idle,
    Preparing,
    Pinning,
    Renaming,
    Deleting,
}

#[derive(Clone)]
pub(super) enum Navigation {
    New,
    Conversation(ConversationId),
    Latest(ConversationId),
    SearchResult(ConversationSearchResult),
}

enum PendingResponse {
    Direct(PendingGeneration),
    Project(PendingAgentGeneration),
}

impl MainView {
    pub(super) fn can_edit_history(&self) -> bool {
        self.storage_ready.is_ready()
            && self.operation == Operation::Idle
            && self.loading_conversation.is_none()
    }

    pub(super) fn load_history(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.history_task.is_some() {
            return;
        }
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.set_history_loading(false, cx));
        let history = self.history.clone();
        let agent = self.agent.clone();
        let active = self
            .response_runs
            .active_by_conversation
            .keys()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        self.history_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = async {
                history.initialize().await?;
                let summaries = history.summaries().await?;
                let recovery = if let Some(agent) = agent {
                    let eligible = summaries
                        .iter()
                        .filter(|s| !active.contains(&s.id))
                        .cloned()
                        .collect::<Vec<_>>();
                    agent.recover_workspace_reviews(&eligible).await
                } else {
                    magenta_application::WorkspaceReviewRecovery::default()
                };
                Ok((summaries, recovery))
            }
            .await;
            _ = view.update_in(window, |main, _window, cx| {
                main.history_task = None;
                match result {
                    Ok((summaries, recovery)) => {
                        main.storage_ready = StorageState::Ready;
                        main.history_error = None;
                        main.install_recovered_reviews(summaries, recovery, cx);
                        main.refresh_projects(cx);
                    }
                    Err(source) => {
                        main.storage_ready = StorageState::Failed;
                        let error = MagentaError::StorageInitialize { source };
                        main.history_error = Some(error.presentation());
                        main.sidebar
                            .update(cx, |sidebar, cx| sidebar.set_history_loading(true, cx));
                    }
                }
                main.update_composer_availability(cx);
                cx.notify();
            });
        }));
    }

    pub(crate) fn refresh_summaries(&mut self, window: &Window, cx: &Context<'_, Self>) {
        let history = self.history.clone();
        self.history_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = history.summaries().await;
            _ = view.update_in(window, |main, _window, cx| {
                main.history_task = None;
                match result {
                    Ok(summaries) => {
                        main.history_error = None;
                        main.sidebar
                            .update(cx, |sidebar, cx| sidebar.set_history(summaries, cx));
                    }
                    Err(source) => {
                        main.history_error =
                            Some(MagentaError::StorageLoad { source }.presentation());
                    }
                }
            });
        }));
    }

    pub(super) fn navigate(
        &mut self,
        id: Option<ConversationId>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.storage_ready.is_ready() {
            return;
        }
        let changes_context = id != self.active_conversation
            || (id.is_none() && self.sidebar.read(cx).active_project().is_some());
        if changes_context {
            self.clear_workbench_session(cx);
        }
        self.start_navigation(
            id.map_or(Navigation::New, Navigation::Conversation),
            window,
            cx,
        );
    }

    pub(super) fn start_navigation(
        &mut self,
        navigation: Navigation,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.deferred_navigation = Some(navigation);
        // Invalidate pending reads immediately, including when a save must finish first.
        self.load_generation = self.load_generation.wrapping_add(1);
        self.load_task.take();
        self.page_task.take();
        self.loading_conversation = None;
        self.continue_navigation(window, cx);
    }

    pub(super) fn navigate_to_search_result(
        &mut self,
        result: ConversationSearchResult,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.storage_ready.is_ready() {
            return;
        }
        if self.active_conversation != Some(result.conversation_id) {
            self.clear_workbench_session(cx);
        }
        self.start_navigation(Navigation::SearchResult(result), window, cx);
    }

    pub(super) fn clear_workbench_session(&mut self, cx: &mut Context<'_, Self>) {
        self.workbench_open = false;
        if let Some(workbench) = &self.workbench {
            workbench.update(cx, AgentWorkbench::clear_session);
        }
    }

    fn activate_thread(
        &mut self,
        next: Option<&Conversation>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let root = self.composer.update(cx, |composer, cx| {
            composer.switch_conversation(self.active_conversation, next, window, cx);
            composer.workspace_root()
        });
        self.active_conversation = next.map(|conversation| conversation.id);
        let project = root
            .as_ref()
            .map(|path| self.project_for_history(path.clone(), cx));
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.set_active(self.active_conversation, cx);
            sidebar.set_active_project(root, cx);
        });
        if let Some(workbench) = &self.workbench {
            workbench.update(cx, |workbench, cx| {
                workbench.set_project(project, window, cx);
            });
        }
        self.sync_settings_setup(cx);
    }

    fn show_new_chat(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.conversation.update(cx, super::ConversationView::clear);
        self.workbench_open = false;
        self.activate_thread(None, window, cx);
        self.update_composer_availability(cx);
        cx.notify();
    }

    pub(crate) fn continue_navigation(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.operation != Operation::Idle {
            return;
        }
        let Some(id) = self.deferred_navigation.take() else {
            return;
        };
        if matches!(id, Navigation::New) {
            self.show_new_chat(window, cx);
            return;
        }
        let open_thread = matches!(id, Navigation::Conversation(_));
        let (id, target) = match id {
            Navigation::Conversation(id) => (id, self.response_runs.recovered_review_target(id)),
            Navigation::Latest(id) => (id, None),
            Navigation::SearchResult(result) => (
                result.conversation_id,
                result.message_sequence.zip(result.message_id),
            ),
            Navigation::New => unreachable!(),
        };
        let generation = self.load_generation;
        let history = self.history.clone();
        self.loading_conversation = Some(id);
        self.update_composer_availability(cx);
        self.load_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = if let Some((sequence, _)) = target {
                history.load_around(id, sequence).await
            } else {
                history.load(id).await
            };
            _ = view.update_in(window, |main, window, cx| {
                if main.load_generation != generation {
                    return;
                }
                main.load_task = None;
                main.loading_conversation = None;
                match result {
                    Ok(loaded) => {
                        let loaded = main.response_runs.overlay_page(loaded);
                        main.history_error = None;
                        main.activate_thread(Some(&loaded.conversation), window, cx);
                        main.conversation
                            .update(cx, |view, cx| view.load_page(loaded, cx));
                        if let Some(run) = main
                            .response_runs
                            .run_for_conversation(id)
                            .map(super::runs::ResponseRun::assistant_id)
                        {
                            main.sync_run(run, cx);
                        }
                        if let Some((_, message_id)) = target {
                            main.conversation.update(cx, |view, cx| {
                                view.scroll_to_message(message_id, cx);
                            });
                            if open_thread {
                                main.reveal_review_actions(message_id, window, cx);
                            }
                        }
                    }
                    Err(source) => {
                        main.history_error =
                            Some(MagentaError::StorageLoad { source }.presentation());
                    }
                }
                main.update_composer_availability(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn load_earlier(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.page_task.is_some() || self.loading_conversation.is_some() {
            return;
        }
        let Some(id) = self.active_conversation else {
            return;
        };
        let Some(cursor) = self.conversation.read(cx).earlier_cursor() else {
            return;
        };
        let generation = self.load_generation;
        let history = self.history.clone();
        self.conversation
            .update(cx, |view, cx| view.set_loading_earlier(true, cx));
        self.page_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = history.earlier(id, cursor).await;
            _ = view.update_in(window, |main, _window, cx| {
                if main.active_conversation != Some(id) || main.load_generation != generation {
                    return;
                }
                main.page_task = None;
                match result {
                    Ok(page) => main
                        .conversation
                        .update(cx, |view, cx| view.prepend_page(page, cx)),
                    Err(source) => {
                        main.conversation
                            .update(cx, |view, cx| view.set_loading_earlier(false, cx));
                        main.history_error =
                            Some(MagentaError::StorageLoad { source }.presentation());
                    }
                }
            });
        }));
    }

    pub(super) fn load_newer(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.page_task.is_some() || self.loading_conversation.is_some() {
            return;
        }
        let Some(id) = self.active_conversation else {
            return;
        };
        let Some(cursor) = self.conversation.read(cx).later_cursor() else {
            return;
        };
        let generation = self.load_generation;
        let history = self.history.clone();
        self.conversation
            .update(cx, |view, cx| view.set_loading_newer(true, cx));
        self.page_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = history.later(id, cursor).await;
            _ = view.update_in(window, |main, _window, cx| {
                if main.active_conversation != Some(id) || main.load_generation != generation {
                    return;
                }
                main.page_task = None;
                match result {
                    Ok(page) => main
                        .conversation
                        .update(cx, |view, cx| view.append_page(page, cx)),
                    Err(source) => {
                        main.conversation
                            .update(cx, |view, cx| view.set_loading_newer(false, cx));
                        main.history_error =
                            Some(MagentaError::StorageLoad { source }.presentation());
                    }
                }
                main.update_composer_availability(cx);
            });
        }));
    }

    pub(super) fn submit(
        &mut self,
        request: &PromptRequest,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !matches!(self.account_state, AccountState::Connected(_)) {
            self.run_account_action(super::AccountAction::Connect, window, cx);
            return;
        }
        if !self.can_write(cx) {
            return;
        }
        let agent = self.agent.clone();
        let workflow = self.send_message.clone();
        let should_generate_title = self.active_conversation.is_none();
        let submitted = request.clone();
        let input = SendMessageInput {
            target: self
                .active_conversation
                .map_or(SendTarget::New, SendTarget::Existing),
            prompt: request.prompt.to_string(),
            command_id: request.command_id.clone(),
            attachments: request.attachment_drafts(),
            generation: request.generation.clone(),
        };
        self.operation = Operation::Preparing;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = match (submitted.workspace_root.clone(), agent) {
                (None, _) => workflow.execute(input).await.map(PendingResponse::Direct),
                (Some(root), Some(agent)) => agent
                    .execute(input, root)
                    .await
                    .map(PendingResponse::Project),
                (Some(_), None) => Err(SendMessageError::WorkspaceUnavailable),
            };
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(pending) => {
                        let title_details = should_generate_title.then(|| {
                            let conversation = match &pending {
                                PendingResponse::Direct(turn) => &turn.conversation,
                                PendingResponse::Project(turn) => &turn.conversation,
                            };
                            (
                                conversation.id,
                                submitted.prompt.to_string(),
                                conversation.title.clone(),
                                conversation.generation.clone(),
                            )
                        });
                        main.composer.update(cx, |composer, cx| {
                            composer.clear_submitted(&submitted, window, cx);
                        });
                        main.start_pending(pending, window, cx);
                        if let Some((id, prompt, current, generation)) = title_details {
                            main.generate_conversation_title(
                                id, prompt, current, generation, window, cx,
                            );
                        }
                    }
                    Err(source) => {
                        main.present_composer_error(&MagentaError::SendMessage { source }, cx);
                        main.continue_navigation(window, cx);
                    }
                }
                main.update_composer_availability(cx);
                cx.notify();
            });
        }));
    }

    pub(super) fn can_write(&self, cx: &Context<'_, Self>) -> bool {
        self.storage_ready.is_ready()
            && self.operation == Operation::Idle
            && self.loading_conversation.is_none()
            && !self.response_runs.has_active_for(self.active_conversation)
            && !self
                .response_runs
                .has_unfinalized_for(self.active_conversation)
            && !self
                .response_runs
                .has_workspace_review_for(self.active_conversation)
            && !self.conversation.read(cx).is_streaming()
            && !self.conversation.read(cx).is_viewing_older_messages()
    }

    pub(super) fn update_composer_availability(&self, cx: &mut Context<'_, Self>) {
        let can_write = self.can_write(cx);
        let storage_ready = self.storage_ready.is_ready();
        self.composer.update(cx, |composer, cx| {
            composer.set_storage_ready(storage_ready, cx);
            composer.set_submission_ready(can_write, cx);
        });
        let history_actions = self.storage_ready.is_ready()
            && self.operation == Operation::Idle
            && self.loading_conversation.is_none();
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.set_history_actions_enabled(history_actions, cx);
        });
    }

    pub(super) fn request_close(&mut self, window: &Window, cx: &mut Context<'_, Self>) -> bool {
        let active_runs = self
            .response_runs
            .runs
            .values()
            .filter(|run| run.is_active())
            .map(super::runs::ResponseRun::assistant_id)
            .collect::<Vec<_>>();
        if !active_runs.is_empty() {
            self.close_requested = CloseState::Requested;
            for message_id in active_runs {
                self.stop_run(message_id, window, cx);
            }
            return false;
        }
        if self.operation != Operation::Idle
            || self.response_runs.has_blocking_work()
            || self.operation_task.is_some()
        {
            self.close_requested = CloseState::Requested;
            return false;
        }
        true
    }

    pub(super) fn prepare_shutdown(
        &mut self,
        _cx: &mut Context<'_, Self>,
    ) -> impl std::future::Future<Output = ()> + use<> {
        // A pending preparation must not create a new run after shutdown has begun.
        self.operation_task.take();
        let history = self.history.clone();

        self.response_runs.stop_all_active();

        let messages = self.response_runs.shutdown_messages();
        let save_tasks = self.response_runs.take_save_tasks();
        let control_tasks = self.response_runs.take_control_tasks();

        async move {
            for task in save_tasks {
                task.await;
            }
            for task in control_tasks {
                task.await;
            }
            for message in messages {
                if let Err(error) = history.finalize(message).await {
                    tracing::error!(
                        kind = ?error.kind,
                        operation = "history.shutdown",
                        "could not save response before shutdown"
                    );
                }
            }
        }
    }

    fn present_storage_error(
        error: &MagentaError,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        tracing::error!(
            code = error.presentation().code,
            operation = "history",
            "conversation operation failed"
        );
        window.push_notification(notification_for_error(error), cx);
    }

    pub(super) fn present_composer_error(&self, error: &MagentaError, cx: &mut Context<'_, Self>) {
        tracing::warn!(
            code = error.presentation().code,
            operation = "composer.submit",
            "message validation failed"
        );
        self.composer.update(cx, |composer, cx| {
            composer.set_inline_error(error.presentation(), cx);
        });
    }
}

impl PromptRequest {
    fn attachment_drafts(&self) -> Vec<AttachmentDraft> {
        self.attachments
            .iter()
            .map(|path| AttachmentDraft {
                name: path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("Attachment")
                    .to_owned(),
                source_path: path.clone(),
            })
            .collect()
    }
}
