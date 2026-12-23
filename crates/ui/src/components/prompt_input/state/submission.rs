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
        let workspace_ready = self.workspace_root.is_none() || self.agent_capability.available();
        let content_ready = self.has_turn_content(cx);
        let command_ready = self.command_submission_ready(cx);

        self.storage_is_ready()
            && self.submission_is_ready()
            && self.workspace_task.is_none()
            && self.project_excerpt_task.is_none()
            && self.text_file_picker.is_none()
            && !self.editing_quote()
            && (self.is_model_retry() || self.instructions.ready())
            && (self.attachments.is_empty() || crate::settings::active_backend(cx).accepts_images())
            && content_ready
            && command_ready
            && self.model.is_some()
            && self.effort.is_some()
            && self.active_model_available()
            && self.active_effort_available()
            && workspace_ready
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
        if !self.can_change_project() || !self.agent_capability.available() {
            return;
        }

        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Attach project".into()),
        });
        self.workspace_task = Some(cx.spawn_in(window, async move |composer, window| {
            let selection = picker.await;
            _ = composer.update_in(window, |composer, _, cx| {
                composer.workspace_task = None;
                match selection {
                    Ok(Ok(Some(paths))) if composer.can_change_project() => {
                        if let Some(root) = paths.into_iter().next() {
                            cx.emit(PromptComposerEvent::WorkspaceChanged(Some(root)));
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
        }
    }

    pub(crate) fn cancel(&self, cx: &mut Context<'_, Self>) {
        if self.is_generating() {
            cx.emit(PromptComposerEvent::Cancel);
        }
    }
}
