use gpui_kit::{Context, Window};
use magenta_application::{RegenerateMessageInput, RetryMessageInput, RetryWorkspaceAgentInput};
use magenta_core::{ConversationId, GenerationConfig, Message, MessageId};

use super::{AccountState, MainView, Operation, PendingResponse};
use crate::{
    MagentaError,
    components::{agent_workbench::AgentWorkbench, prompt_input::PromptComposer},
};

impl MainView {
    pub(super) fn start_pending(
        &mut self,
        pending: PendingResponse,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let (conversation, assistant_id) = match pending {
            PendingResponse::Direct(turn) => (
                turn.conversation.clone(),
                self.response_runs.start_chat(turn, window, cx),
            ),
            PendingResponse::Project(turn) => {
                if let Some(workbench) = &self.tab.workbench {
                    workbench.update(cx, AgentWorkbench::begin_agent_run);
                }
                (
                    turn.conversation.clone(),
                    self.response_runs.start_agent(turn, window, cx),
                )
            }
        };
        let id = conversation.id;
        let show_run = self.tab.id == Some(id) || self.tab.id.is_none();
        if show_run {
            self.tab.id = Some(id);
            self.sidebar
                .update(cx, |sidebar, cx| sidebar.set_active(Some(id), cx));
            self.tab.composer.update(cx, |composer, cx| {
                composer.set_workspace(conversation.workspace_root.clone(), cx);
                composer.set_configuration(&conversation.generation, cx);
            });
            self.sync_settings_setup(cx);
            self.sync_run(assistant_id, cx);
        }
        self.refresh_summaries(window, cx);
        self.continue_navigation(window, cx);
    }

    // An attachment takes effect on the next send. Until then, never replay
    // against the last saved project behind a different visible selection.
    pub(in crate::app) fn replay_project_matches(&self, cx: &mut Context<'_, Self>) -> bool {
        let Some(saved) = self.tab.conversation.read(cx).conversation_details() else {
            return false;
        };
        if self.tab.composer.read(cx).workspace_root() != saved.workspace_root {
            self.tab.composer.update(cx, |composer, cx| {
                composer.clear_model_retry(cx);
                composer.set_inline_error(crate::error::PROJECT_CHANGED, cx);
            });
            return false;
        }
        self.tab.composer.read(cx).can_change_project()
    }

    pub(crate) fn regenerate(
        &mut self,
        target: MessageId,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_write(cx) || !matches!(self.account_state, AccountState::Connected(_)) {
            return;
        }
        let Some(id) = self.tab.id else {
            return;
        };
        if !self.replay_project_matches(cx) || !self.accepts_replay(target, None, cx) {
            return;
        }
        if self.tab.conversation.read(cx).is_agent_conversation() {
            self.regenerate_agent_response(target, id, window, cx);
            return;
        }
        let workflow = self.regenerate_message.clone();
        self.operation = Operation::Preparing;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = workflow
                .execute(RegenerateMessageInput {
                    conversation_id: id,
                    target_message_id: target,
                })
                .await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(pending) => {
                        let Some(conversation) =
                            main.tab.conversation.read(cx).conversation_details()
                        else {
                            return;
                        };
                        let assistant_id = main.response_runs.start_regeneration(
                            pending,
                            conversation,
                            window,
                            cx,
                        );
                        main.sync_run(assistant_id, cx);
                        main.continue_navigation(window, cx);
                    }
                    Err(source) => {
                        Self::present_storage_error(
                            &MagentaError::RegenerateMessage { source },
                            window,
                            cx,
                        );
                        main.continue_navigation(window, cx);
                    }
                }
                main.update_composer_availability(cx);
            });
        }));
    }

    fn regenerate_agent_response(
        &mut self,
        target: MessageId,
        id: ConversationId,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(agent) = self.agent.clone() else {
            return;
        };
        self.operation = Operation::Preparing;
        self.update_composer_availability(cx);
        let prepare = cx.background_executor().spawn(async move {
            agent
                .regenerate(magenta_application::RegenerateMessageInput {
                    conversation_id: id,
                    target_message_id: target,
                })
                .await
        });
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = prepare.await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(pending) => {
                        let assistant_id =
                            main.response_runs.start_agent_retry(pending, window, cx);
                        main.sync_run(assistant_id, cx);
                        main.continue_navigation(window, cx);
                    }
                    Err(source) => {
                        Self::present_storage_error(
                            &MagentaError::RetryMessage { source },
                            window,
                            cx,
                        );
                        main.continue_navigation(window, cx);
                    }
                }
                main.update_composer_availability(cx);
            });
        }));
    }

    pub(crate) fn retry_response(
        &mut self,
        target: MessageId,
        generation_override: Option<GenerationConfig>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_write(cx) || !matches!(self.account_state, AccountState::Connected(_)) {
            return;
        }
        let Some(id) = self.tab.id else {
            return;
        };
        if !self.replay_project_matches(cx)
            || !self.accepts_replay(target, generation_override.as_ref(), cx)
        {
            return;
        }
        if self.tab.conversation.read(cx).is_agent_conversation() {
            self.retry_agent_response(target, generation_override, id, window, cx);
            return;
        }
        let generation = generation_override
            .or_else(|| {
                self.tab
                    .conversation
                    .read(cx)
                    .generation_for_message(target)
            })
            .or_else(|| self.tab.conversation.read(cx).conversation_generation());
        let Some(generation) = generation else {
            return;
        };
        let workflow = self.regenerate_message.clone();
        self.operation = Operation::Preparing;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = workflow
                .retry(RetryMessageInput {
                    conversation_id: id,
                    target_message_id: target,
                    generation,
                })
                .await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(pending) => {
                        main.tab
                            .composer
                            .update(cx, PromptComposer::clear_model_retry);
                        let assistant_id = main.response_runs.start_retry(pending, window, cx);
                        main.sync_run(assistant_id, cx);
                        main.continue_navigation(window, cx);
                    }
                    Err(source) => {
                        Self::present_storage_error(
                            &MagentaError::RetryMessage { source },
                            window,
                            cx,
                        );
                        main.tab
                            .composer
                            .update(cx, PromptComposer::clear_model_retry);
                        main.continue_navigation(window, cx);
                    }
                }
                main.update_composer_availability(cx);
            });
        }));
    }

    fn retry_agent_response(
        &mut self,
        target: MessageId,
        generation_override: Option<GenerationConfig>,
        id: ConversationId,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(agent) = self.agent.clone() else {
            return;
        };
        let generation = generation_override
            .or_else(|| {
                self.tab
                    .conversation
                    .read(cx)
                    .generation_for_message(target)
            })
            .or_else(|| self.tab.conversation.read(cx).conversation_generation());
        let Some(generation) = generation else {
            return;
        };
        self.operation = Operation::Preparing;
        self.update_composer_availability(cx);
        let prepare = cx.background_executor().spawn(async move {
            agent
                .retry(RetryWorkspaceAgentInput {
                    conversation_id: id,
                    target_message_id: target,
                    generation,
                })
                .await
        });
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = prepare.await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(pending) => {
                        main.tab
                            .composer
                            .update(cx, PromptComposer::clear_model_retry);
                        let assistant_id =
                            main.response_runs.start_agent_retry(pending, window, cx);
                        main.sync_run(assistant_id, cx);
                        main.continue_navigation(window, cx);
                    }
                    Err(source) => {
                        Self::present_storage_error(
                            &MagentaError::RetryMessage { source },
                            window,
                            cx,
                        );
                        main.tab
                            .composer
                            .update(cx, PromptComposer::clear_model_retry);
                        main.continue_navigation(window, cx);
                    }
                }
                main.update_composer_availability(cx);
            });
        }));
    }

    pub(crate) fn prepare_continuation(
        &self,
        target: MessageId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let prompt = "Continue from the completed work above. Do not repeat operations that already succeeded; inspect the current state first.";
        self.tab.composer.update(cx, |composer, cx| {
            composer.prepare_continuation(prompt, window, cx);
        });
        tracing::info!(
            message_id = target.0,
            operation = "conversation.prepare_continuation",
            "prepared a manual continuation after a failed agent response"
        );
    }

    pub(super) fn generate_conversation_title(
        &mut self,
        id: ConversationId,
        prompt: String,
        current_title: String,
        generation: magenta_core::GenerationConfig,
        window: &Window,
        cx: &Context<'_, Self>,
    ) {
        if prompt.trim().is_empty() {
            return;
        }
        let workflow = self.send_message.clone();
        self.title_tasks.insert(
            id,
            cx.spawn_in(window, async move |view, window| {
                let result = workflow
                    .generate_title(id, &prompt, current_title, generation)
                    .await;
                _ = view.update_in(window, |main, window, cx| {
                    main.title_tasks.remove(&id);
                    match result {
                        Ok(Some(title)) => {
                            if let Some(tab) = main.tab_for_conversation(id) {
                                tab.conversation.update(cx, |conversation, cx| {
                                    conversation.rename(id, title.clone(), cx);
                                });
                            }
                            main.sidebar.update(cx, |sidebar, cx| {
                                sidebar.apply_generated_title(id, title, cx);
                            });
                            main.refresh_summaries(window, cx);
                        }
                        Ok(None) => {}
                        Err(error) => tracing::debug!(
                            error = ?error,
                            operation = "conversation.generate_title",
                            "kept fallback conversation title"
                        ),
                    }
                });
            }),
        );
    }

    pub(crate) fn save_response(
        &mut self,
        message: Message,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(conversation) = self.tab.conversation.read(cx).conversation_details() else {
            return;
        };
        let message_id = message.id;
        self.response_runs.insert_terminal(message, conversation);
        self.tab
            .composer
            .update(cx, |composer, cx| composer.set_generating(false, cx));
        self.sync_run(message_id, cx);
        self.retry_unsaved_run(window, cx);
    }

    pub(crate) fn retry_save(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.retry_unsaved_run(window, cx);
    }
}

impl MainView {
    pub(in crate::app) fn saved_provider_matches(&self, cx: &Context<'_, Self>) -> bool {
        let backend = crate::settings::active_backend(cx);
        self.tab
            .conversation
            .read(cx)
            .conversation_generation()
            .is_none_or(|generation| backend.matches(&generation.provider))
    }

    fn accepts_replay(
        &self,
        target: MessageId,
        override_config: Option<&GenerationConfig>,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let thread = self.tab.conversation.read(cx);
        let config = override_config
            .cloned()
            .or_else(|| thread.generation_for_message(target))
            .or_else(|| thread.conversation_generation());
        let project_enabled = !thread.is_agent_conversation()
            || crate::settings::active_backend(cx).supports_projects();
        project_enabled && config.is_some_and(|config| self.accepts_generation(&config, cx))
    }

    pub(super) fn accepts_generation(
        &self,
        config: &GenerationConfig,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let error = if !crate::settings::active_backend(cx).matches(&config.provider) {
            crate::backend::DIFFERENT_PROVIDER
        } else if self.model_catalog_state.is_loaded()
            && self.models.iter().any(|m| {
                (&m.provider, &m.id) == (&config.provider, &config.model)
                    && m.supported_efforts.contains(&config.effort)
            })
        {
            return true;
        } else {
            crate::ErrorPresentation {
                title: "Model or effort unavailable",
                message: "Reload models or choose an available model before sending a new message.",
                code: "MAG-PROVIDER-MODEL",
                severity: crate::ErrorSeverity::Warning,
            }
        };
        self.tab
            .composer
            .update(cx, |composer, cx| composer.set_inline_error(error, cx));
        false
    }
}
