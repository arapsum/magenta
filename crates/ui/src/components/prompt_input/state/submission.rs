use super::*;

impl PromptComposer {
    pub(crate) const fn mode(&self) -> ConversationMode {
        if self.workspace_root.is_some() {
            ConversationMode::Agent
        } else {
            ConversationMode::Chat
        }
    }

    fn has_content(&self, cx: &App) -> bool {
        !self.input.read(cx).value().trim().is_empty() || !self.attachments.is_empty()
    }

    pub(crate) fn has_draft(&self, cx: &App) -> bool {
        self.has_turn_content(cx) || !self.project_excerpts.is_empty()
    }

    fn has_turn_content(&self, cx: &App) -> bool {
        self.has_content(cx) || self.selected_command.is_some() || self.retry_target.is_some()
    }

    pub(crate) fn is_ready(&self, cx: &App) -> bool {
        self.submission_blocker(cx).is_none()
    }

    pub(in crate::components::prompt_input) const fn preparation_label(
        &self,
    ) -> Option<&'static str> {
        match self.submission_status {
            SubmissionState::OpeningProject => Some("Opening project…"),
            SubmissionState::Preparing if self.workspace_root.is_some() => {
                Some("Preparing project…")
            }
            SubmissionState::Preparing => Some("Preparing message…"),
            SubmissionState::Ready | SubmissionState::Blocked => None,
        }
    }

    // Keep the send button, its explanation and Enter on the same checks.
    pub(in crate::components::prompt_input) fn submission_blocker(
        &self,
        cx: &App,
    ) -> Option<&'static str> {
        if let Some(label) = self.preparation_label() {
            return Some(label);
        }
        if !self.storage_is_ready() {
            return Some("Chat history is unavailable");
        }
        if !self.submission_is_ready() {
            return Some(
                self.blocking_error
                    .map_or("Sending is unavailable in this chat", |error| error.message),
            );
        }
        if self.workspace_task.is_some() {
            return Some("Finish choosing a project");
        }
        if self.project_excerpt_task.is_some() {
            return Some("Preparing the selected project context…");
        }
        if self.text_file_picker.is_some() {
            return Some("Insert or dismiss the text file");
        }
        if self.editing_quote() {
            return Some("Apply or cancel the quote edit before sending");
        }
        if !self.is_model_retry() && !self.instructions.ready() {
            return Some(self.instructions.label());
        }
        if !self.attachments.is_empty() && !crate::settings::active_backend(cx).accepts_images() {
            return Some("Remove images to use this provider");
        }
        if !self.has_turn_content(cx) {
            return Some("Add a message before sending");
        }
        if !self.command_submission_ready(cx) {
            return Some("Finish the command before sending");
        }
        if self.model.is_none() || !self.active_model_available() {
            return Some(
                self.blocking_error
                    .map_or("Choose an available model", |error| error.message),
            );
        }
        if self.effort.is_none() || !self.active_effort_available() {
            return Some("Choose an available effort level");
        }
        if self.workspace_root.is_some() && !self.agent_capability.available() {
            return Some("This provider does not support projects");
        }
        None
    }

    pub(crate) const fn can_change_project(&self) -> bool {
        self.storage_is_ready()
            && self.submission_is_ready()
            && !self.is_generating()
            && !self.saving_instructions()
            && self.workspace_task.is_none()
    }

    pub(crate) fn detach_project(&self, cx: &mut Context<'_, Self>) {
        if self.can_change_project() && self.workspace_root.is_some() {
            cx.emit(PromptComposerEvent::WorkspaceChanged(None));
        }
    }

    pub(crate) fn open_workspace_panel(
        &self,
        panel: PromptWorkspacePanel,
        cx: &mut Context<'_, Self>,
    ) {
        if self.workspace_root.is_some() {
            cx.emit(PromptComposerEvent::OpenWorkspacePanel(panel));
        }
    }

    pub(crate) fn choose_workspace(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.pick_workspace(
            "Attach project",
            |root| PromptComposerEvent::WorkspaceChanged(Some(root)),
            window,
            cx,
        );
    }

    pub(crate) fn choose_new_project(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.pick_workspace(
            "Add project",
            PromptComposerEvent::RegisterProject,
            window,
            cx,
        );
    }

    fn pick_workspace(
        &mut self,
        label: &'static str,
        on_pick: fn(PathBuf) -> PromptComposerEvent,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_change_project() || !self.agent_capability.available() {
            return;
        }

        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(label.into()),
        });
        self.workspace_task = Some(cx.spawn_in(window, async move |composer, window| {
            let selection = picker.await;
            _ = composer.update_in(window, |composer, _, cx| {
                composer.workspace_task = None;
                match selection {
                    Ok(Ok(Some(paths))) if composer.can_change_project() => {
                        if let Some(root) = paths.into_iter().next() {
                            cx.emit(on_pick(root));
                        }
                    }
                    Ok(Err(source)) => {
                        let error = MagentaError::ProjectPicker { source };
                        composer.set_inline_error(error.presentation(), cx);
                    }
                    _ => {}
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(crate) fn selected_generation(&self) -> Option<GenerationConfig> {
        let model = self.model.as_ref()?;
        let effort = self.effort.clone()?;
        Some(self.active_persisted_generation().unwrap_or_else(|| {
            GenerationConfig::new(model.provider.clone(), model.id.clone(), effort)
                .with_limits(model.limits)
        }))
    }

    pub(crate) fn request(&self, cx: &App) -> Option<PromptRequest> {
        if !self.is_ready(cx) {
            return None;
        }
        let generation = self.selected_generation()?;
        Some(PromptRequest {
            retry_target: self.retry_target,
            prompt: self.prompt_text(cx).trim().to_owned().into(),
            command_id: self.selected_command.clone(),
            generation,
            attachments: self
                .attachments
                .iter()
                .map(|attachment| attachment.path.clone())
                .collect(),
            workspace_root: self.workspace_root.clone(),
            project_excerpts: if self.is_model_retry() {
                Vec::new()
            } else {
                self.project_excerpts.clone()
            },
            project_instructions: self.project_instructions().map(str::to_owned),
        })
    }

    pub(crate) fn submit(&self, cx: &mut Context<'_, Self>) {
        if !self.is_generating()
            && let Some(request) = self.request(cx)
        {
            cx.emit(PromptComposerEvent::Submit(Box::new(request)));
        } else if !self.is_generating()
            && self.has_draft(cx)
            && let Some(error) = self.blocking_error
        {
            cx.emit(PromptComposerEvent::ExplainError(error));
        }
    }

    pub(crate) fn cancel(&self, cx: &mut Context<'_, Self>) {
        if self.is_generating() {
            cx.emit(PromptComposerEvent::Cancel);
        }
    }
}
