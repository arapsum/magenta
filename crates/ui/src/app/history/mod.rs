mod archive;
mod branch;
mod conversation_operations;
mod operations;
mod paging;
mod titles;

pub(super) use titles::{TitleRequest, TitleTask};

use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};
use magenta_application::{
    PendingAgentGeneration, PendingGeneration, ProjectTurnContext, SendMessageError,
    SendMessageInput, SendTarget,
};
use magenta_core::{AttachmentDraft, ConversationId, ConversationPage, ConversationSearchResult};

use super::{AccountState, CloseState, MainView, StorageState};
use crate::{
    MagentaError,
    components::prompt_input::{PromptRequest, SubmissionState},
    notification_for_error,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Operation {
    Idle,
    OpeningProject,
    Preparing,
    Pinning,
    Bookmarking,
    Renaming,
    Deleting,
    Archiving,
    Branching,
}

#[derive(Clone)]
pub(super) enum Navigation {
    New,
    Project(
        magenta_core::Project,
        Option<super::project_tasks::PlanLink>,
    ),
    RestoreDraft,
    Split(Option<u64>),
    ReusePrompt(String),
    SelectTab(u64),
    CloseTab(u64),
    Conversation(ConversationId),
    Latest(ConversationId),
    Origin(magenta_core::BranchOrigin),
    Turn(
        ConversationId,
        magenta_core::MessageSequence,
        magenta_core::MessageId,
    ),
    Review(super::runs::ReviewTarget),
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
                let archived = history.archived_summaries().await?;
                let recovery = if let Some(agent) = agent {
                    let eligible = summaries
                        .iter()
                        .chain(&archived)
                        .filter(|s| !active.contains(&s.id))
                        .cloned()
                        .collect::<Vec<_>>();
                    agent.recover_workspace_reviews(&eligible).await
                } else {
                    magenta_application::WorkspaceReviewRecovery::default()
                };
                Ok((summaries, archived, recovery))
            }
            .await;
            _ = view.update_in(window, |main, _window, cx| {
                main.history_task = None;
                match result {
                    Ok((summaries, archived, recovery)) => {
                        main.storage_ready = StorageState::Ready;
                        main.history_error = None;
                        main.install_recovered_reviews(summaries, archived, recovery, cx);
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
            let result = async {
                let summaries = history.summaries().await?;
                let archived = history.archived_summaries().await?;
                Ok((summaries, archived))
            }
            .await;
            _ = view.update_in(window, |main, _window, cx| {
                main.history_task = None;
                match result {
                    Ok((summaries, archived)) => {
                        main.history_error = None;
                        main.sidebar.update(cx, |sidebar, cx| {
                            sidebar.set_history(summaries, cx);
                            sidebar.set_archived_history(archived, cx);
                        });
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
        if !self.leave_configuration(cx) {
            return;
        }
        self.fold_agents(window, cx);
        self.close_thread_find(false, window, cx);
        self.deferred_navigation = Some(navigation);
        // Invalidate pending reads immediately, including when a save must finish first.
        self.load_generation = self.load_generation.wrapping_add(1);
        self.load_task.take();
        if self.page_task.take().is_some() {
            self.tab
                .conversation
                .update(cx, super::ConversationView::cancel_page_load);
        }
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
        self.start_navigation(Navigation::SearchResult(result), window, cx);
    }

    pub(crate) fn continue_navigation(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.operation != Operation::Idle {
            return;
        }
        let Some(id) = self.deferred_navigation.take() else {
            return;
        };
        let reload = matches!(id, Navigation::Latest(_));
        let open_thread = matches!(id, Navigation::Conversation(_));
        let review_message = match &id {
            Navigation::Review(target) => Some(target.message),
            _ => None,
        };
        let (id, target) = match id {
            Navigation::Conversation(id) => (id, self.response_runs.recovered_review_target(id)),
            Navigation::Latest(id) => (id, None),
            Navigation::Origin(origin) => (
                origin.conversation_id,
                Some((origin.message_sequence, origin.message_id)),
            ),
            Navigation::Turn(id, sequence, message) => (id, Some((sequence, message))),
            Navigation::Review(review) => (
                review.conversation,
                review.sequence.map(|sequence| (sequence, review.message)),
            ),
            Navigation::SearchResult(result) => (
                result.conversation_id,
                result.message_sequence.zip(result.message_id),
            ),
            Navigation::New => {
                self.open_new_chat(window, cx);
                return;
            }
            Navigation::Project(project, plan) => {
                self.prepare_project_chat(project, plan, window, cx);
                return;
            }
            Navigation::RestoreDraft => {
                self.new_tab(true, window, cx);
                return;
            }
            Navigation::ReusePrompt(prompt) => {
                self.open_prompt_in_new_tab(prompt, window, cx);
                return;
            }
            Navigation::Split(peer) => {
                self.open_split(peer, window, cx);
                return;
            }
            Navigation::SelectTab(key) => {
                self.select_tab(key, window, cx);
                return;
            }
            Navigation::CloseTab(key) => {
                self.close_tab(key, true, window, cx);
                return;
            }
        };
        if target.is_none()
            && !reload
            && let Some(key) = self
                .tab_for_conversation(id)
                .map(super::ConversationTab::key)
        {
            self.select_tab(key, window, cx);
            if let Some(message) = review_message {
                self.show_review_message(message, window, cx);
            }
            return;
        }
        self.load_navigation_target(id, target, review_message, open_thread, window, cx);
    }

    fn load_navigation_target(
        &mut self,
        id: ConversationId,
        target: Option<(magenta_core::MessageSequence, magenta_core::MessageId)>,
        review_message: Option<magenta_core::MessageId>,
        open_thread: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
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
            let bookmarks = if result.is_ok() {
                history.bookmarked_messages(id).await
            } else {
                Ok(Vec::new())
            };
            _ = view.update_in(window, |main, window, cx| {
                if main.load_generation != generation {
                    return;
                }
                main.load_task = None;
                main.loading_conversation = None;
                match result {
                    Ok(loaded) => {
                        main.install_navigation_page(loaded, window, cx);
                        match bookmarks {
                            Ok(ids) => main
                                .tab
                                .conversation
                                .update(cx, |view, cx| view.set_bookmarks(ids, cx)),
                            Err(source) => Self::present_storage_error(
                                &MagentaError::StorageLoad { source },
                                window,
                                cx,
                            ),
                        }
                        if let Some(message) = review_message {
                            main.show_review_message(message, window, cx);
                        } else if let Some((_, message_id)) = target {
                            main.tab.conversation.update(cx, |view, cx| {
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

    fn install_navigation_page(
        &mut self,
        loaded: ConversationPage,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let loaded = self.response_runs.overlay_page(loaded);
        let id = loaded.conversation.id;
        self.history_error = None;
        self.activate_loaded(&loaded.conversation, window, cx);
        self.tab
            .conversation
            .update(cx, |view, cx| view.load_page(loaded, cx));
        // The loaded page can replace the composer with history controls.
        if !self.has_dialog() && !self.finder_open.is_open() {
            self.focus_conversation_input(window, cx);
        }
        if let Some(run) = self.response_runs.run_for_conversation(id) {
            self.sync_run(run.assistant_id(), cx);
        }
    }

    pub(super) fn submit(
        &mut self,
        request: &PromptRequest,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let target = self.tab.id.map_or(SendTarget::New, SendTarget::Existing);
        self.submit_to(request, target, window, cx);
    }

    pub(super) fn submit_to(
        &mut self,
        request: &PromptRequest,
        target: SendTarget,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !matches!(self.account_state, AccountState::Connected(_)) {
            self.run_account_action(super::AccountAction::Connect, window, cx);
            return;
        }
        if !self.can_write(cx)
            || !self.accepts_generation(&request.generation, cx)
            || (request.workspace_root.is_some()
                && !crate::settings::active_backend(cx).supports_projects())
        {
            return;
        }
        let agent = self.agent.clone();
        let workflow = self.send_message.clone();
        let projects = self.projects.clone();
        let should_generate_title = matches!(target, SendTarget::New);
        let task = matches!(target, SendTarget::Task(_));
        let submitted = request.clone();
        let input = SendMessageInput {
            target,
            prompt: request.prompt.to_string(),
            command_id: request.command_id.clone(),
            attachments: request.attachment_drafts(),
            generation: request.generation.clone(),
        };
        self.operation = Operation::Preparing;
        self.update_composer_availability(cx);
        // Folder validation, context retrieval and persistence must leave
        // the window executor free to paint the pending state.
        let prepare = cx.background_executor().spawn(async move {
            let result = match (submitted.workspace_root.clone(), agent) {
                (None, _) => workflow.execute(input).await.map(PendingResponse::Direct),
                (Some(root), Some(agent)) => agent
                    .execute_with_context(
                        input,
                        root,
                        ProjectTurnContext {
                            excerpts: &submitted.project_excerpts,
                            catalog: projects.as_ref(),
                            instructions: submitted.project_instructions.as_deref(),
                        },
                    )
                    .await
                    .map(PendingResponse::Project),
                (Some(_), None) => Err(SendMessageError::WorkspaceUnavailable),
            };
            (submitted, result)
        });
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let (submitted, result) = prepare.await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(pending) => {
                        let opening = (should_generate_title
                            && !submitted.prompt.trim().is_empty())
                        .then(|| match &pending {
                            PendingResponse::Direct(turn) => turn.conversation.clone(),
                            PendingResponse::Project(turn) => turn.conversation.clone(),
                        });
                        main.tab.composer.update(cx, |composer, cx| {
                            composer.clear_submitted(&submitted, window, cx);
                        });
                        if task && let Some(root) = submitted.workspace_root {
                            let project = main.project_for_history(root, cx);
                            main.set_project(Some(project), window, cx);
                        }
                        main.start_pending(pending, window, cx);
                        if let Some(opening) = opening {
                            main.request_title(
                                opening.id,
                                TitleRequest::Opening(magenta_core::PendingTitle {
                                    current: opening.title,
                                    opening_prompt: submitted.prompt.trim().to_owned(),
                                    generation: opening.generation,
                                }),
                                window,
                                cx,
                            );
                        }
                    }
                    Err(source) => {
                        main.report_submit_failure(
                            &MagentaError::SendMessage { source },
                            &submitted,
                            window,
                            cx,
                        );
                        main.continue_navigation(window, cx);
                    }
                }
                main.update_composer_availability(cx);
                cx.notify();
            });
        }));
    }

    pub(super) fn can_quote_in_draft(&self, cx: &Context<'_, Self>) -> bool {
        self.can_write(cx) && !self.tab.composer.read(cx).is_model_retry()
    }

    pub(super) fn can_write(&self, cx: &Context<'_, Self>) -> bool {
        self.storage_ready.is_ready()
            && self.saved_provider_matches(cx)
            && !self.coding_agents.visible()
            && self.activity.is_none()
            && self.operation == Operation::Idle
            && self.loading_conversation.is_none()
            && !self.response_runs.has_active_for(self.tab.id)
            && !self.response_runs.has_unfinalized_for(self.tab.id)
            && !self.response_runs.has_workspace_review_for(self.tab.id)
            && !self
                .tab
                .id
                .is_some_and(|id| self.sidebar.read(cx).is_archived(id))
            && !self.tab.conversation.read(cx).is_streaming()
            && !self.tab.conversation.read(cx).is_viewing_older_messages()
    }

    pub(super) fn update_composer_availability(&self, cx: &mut Context<'_, Self>) {
        self.refresh_composer_blocking_error(cx);
        let can_write = self.can_write(cx);
        if let Some(library) = &self.library {
            library.update_availability(&self.tab, can_write, cx);
        }
        let storage_ready = self.storage_ready.is_ready();
        let submission = match self.operation {
            Operation::Preparing => SubmissionState::Preparing,
            Operation::OpeningProject => SubmissionState::OpeningProject,
            _ if can_write => SubmissionState::Ready,
            _ => SubmissionState::Blocked,
        };
        self.tab.composer.update(cx, |composer, cx| {
            composer.set_storage_ready(storage_ready, cx);
            composer.set_submission_state(submission, cx);
        });
        let history_actions = self.storage_ready.is_ready()
            && self.operation == Operation::Idle
            && self.loading_conversation.is_none();
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.set_history_actions_enabled(history_actions, cx);
        });
    }

    pub(super) fn request_close(&mut self, window: &Window, cx: &mut Context<'_, Self>) -> bool {
        if self
            .project_tasks
            .as_ref()
            .is_some_and(|tasks| tasks.blocks_close(cx))
        {
            return false;
        }
        if self
            .notes
            .as_ref()
            .is_some_and(|notes| notes.blocks_close(cx))
        {
            return false;
        }
        if self
            .open_tabs()
            .any(|tab| tab.composer.read(cx).saving_instructions())
        {
            return false;
        }
        if self
            .library
            .as_ref()
            .is_some_and(|dialog| dialog.saving(cx))
        {
            return false;
        }
        if self
            .worktrees
            .as_ref()
            .is_some_and(super::worktrees::WorktreePanel::busy)
        {
            return false;
        }
        if self
            .temporary
            .as_mut()
            .is_some_and(|chat| chat.confirm_window_close(window, cx))
        {
            return false;
        }
        self.close_agent_sessions(window, cx);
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
            || self.coding_agents.closing()
            || self.response_runs.has_blocking_work()
            || self.operation_task.is_some()
        {
            self.close_requested = CloseState::Requested;
            return false;
        }
        self.temporary.take();
        true
    }

    pub(super) fn prepare_shutdown(
        &mut self,
        cx: &mut Context<'_, Self>,
    ) -> impl std::future::Future<Output = ()> + use<> {
        let setup_save = self.setup_save_task.take();
        let settings_view = self.settings_view.clone();
        // A provider completion may enqueue an appearance write. Keep the
        // settings entity alive and drain each successor before quitting.
        let drain = cx.spawn(async move |_, cx| {
            if let Some(write) = setup_save {
                write.await;
            }
            if let Some(view) = settings_view {
                while let Some(write) = view.update(cx, |settings, _| settings.take_pending_save())
                {
                    write.await;
                }
            }
        });
        // A pending preparation must not create a new run after shutdown has begun.
        self.operation_task.take();
        self.temporary.take();
        let agents = self.coding_agents.shutdown();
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
            drain.await;
            agents.await;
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
        self.tab.composer.update(cx, |composer, cx| {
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
