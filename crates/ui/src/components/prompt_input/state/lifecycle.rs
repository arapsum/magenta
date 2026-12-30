use super::*;

impl PromptComposer {
    pub fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Ask a question or paste a snippet…")
                .auto_grow(1, 5)
                .submit_on_enter(true)
        });
        let preview = cx.new(|cx| TextViewState::markdown("", cx));
        let command_palette = cx.new(|cx| CommandState::new(window, cx));
        let model_picker = model_picker::ModelPicker::new(window, cx);

        let subscriptions = vec![
            cx.subscribe_in(
                &input,
                window,
                |composer, _, event: &InputEvent, window, cx| match event {
                    InputEvent::Change => {
                        composer.inline_error = None;
                        composer.retry_target = None;
                        composer.clear_text_file_picker();
                        composer.schedule_code_preview(window, cx);
                        composer.sync_command_input(window, cx);
                    }
                    InputEvent::Focus | InputEvent::Blur => cx.notify(),
                    InputEvent::PressEnter { shift: false, .. } => composer.submit(cx),
                    InputEvent::PressEnter { shift: true, .. } => {
                        composer.handle_shift_enter(window, cx);
                    }
                },
            ),
            cx.subscribe(&model_picker.search, |composer, _, event, cx| {
                match event {
                    InputEvent::Change => composer.filter_changed(cx),
                    InputEvent::Focus | InputEvent::Blur => {}
                    InputEvent::PressEnter { .. } => return,
                }
                cx.notify();
            }),
        ];

        Self {
            starters: super::super::StarterSet::First,
            placement: super::Placement::Reading,
            narrow_layout: false,
            model_label: ModelLabel::Full,
            input,
            quote_card: None,
            preview,
            preview_source: String::new(),
            preview_line_count: 0,
            models: Vec::new(),
            model_catalog_state: ModelCatalogState::NotLoaded,
            model_picker,
            model: None,
            effort: None,
            selection: GenerationSelection::Default,
            model_available: false,
            effort_available: false,
            generation_settings: GenerationSettings::default(),
            thread_state: ComposerThreadState::New,
            workspace_root: None,
            workspace_display_name: None,
            instructions: instructions::Instructions::default(),
            agent_capability: AgentCapability::Unavailable,
            generation_status: ComposerGenerationState::Idle,
            storage_status: ComposerReadiness::Ready,
            submission_status: SubmissionState::Ready,
            attachments: Vec::new(),
            project_excerpts: Vec::new(),
            project_excerpt_preview: None,
            project_excerpt_task: None,
            retry_target: None,
            inline_error: None,
            blocking_error: None,
            attachment_task: None,
            text_file_picker: None,
            workspace_task: None,
            preview_task: None,
            preview_generation: 0,
            subscriptions,
            command_catalog: None,
            command_palette,
            command_palette_state: CommandPaletteState::Closed,
            selected_command: None,
            slash_mode: SlashMode::default(),
        }
    }

    pub(crate) fn set_review_dock(&mut self, value: bool, cx: &mut Context<'_, Self>) {
        let placement = if value {
            super::Placement::Dock
        } else {
            super::Placement::Reading
        };
        if placement != self.placement {
            self.placement = placement;
            cx.notify();
        }
    }

    pub(crate) fn editor_focus(&self, cx: &App) -> gpui_kit::FocusHandle {
        self.quote_card
            .as_ref()
            .and_then(|card| card.editor.as_ref())
            .unwrap_or(&self.input)
            .focus_handle(cx)
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.editor_focus(cx).focus(window, cx);
    }

    pub(crate) fn prompt_selection(&self, cx: &App) -> std::ops::Range<usize> {
        self.input.read(cx).selected_range()
    }

    /// Append an explicit follow-up without replacing a selected passage in the draft.
    pub(crate) fn append_follow_up(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.is_model_retry() || text.trim().is_empty() {
            return;
        }
        let separator = quotes::separator(&self.prompt_text(cx));
        let end = self.input.read(cx).text().len();
        self.input
            .update(cx, |input, cx| input.set_selected_range(end..end, cx));
        self.insert_prompt(&format!("{separator}{text}"), window, cx);
    }

    pub(crate) fn quoted_text(text: &str) -> String {
        let mut quote = String::new();
        for line in text.lines() {
            quote.push('>');
            if !line.is_empty() {
                quote.push(' ');
                quote.push_str(line);
            }
            quote.push('\n');
        }
        quote.push('\n');
        quote
    }

    pub(crate) fn insert_prompt(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if text.is_empty() {
            self.focus(window, cx);
            return;
        }
        self.input
            .update(cx, |input, cx| input.replace(text, window, cx));
        self.after_insertion(window, cx);
    }

    pub(super) fn after_insertion(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        // Keep a slash-prefixed template literal through edits, including undo and redo.
        if self.input.read(cx).text().bytes().next() == Some(b'/') {
            self.slash_mode = SlashMode::Literal(self.input.read(cx).value());
        }
        self.retry_target = None;
        self.dismiss_command_palette(window, cx);
        self.focus(window, cx);
    }

    pub fn set_configuration(
        &mut self,
        configuration: &GenerationConfig,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_persisted_generation(configuration, cx);
    }

    pub fn set_generating(&mut self, generating: bool, cx: &mut Context<'_, Self>) {
        let next = if generating {
            ComposerGenerationState::Generating
        } else {
            ComposerGenerationState::Idle
        };
        if self.generation_status != next {
            self.generation_status = next;
            cx.notify();
        }
    }

    pub(crate) fn set_thread_active(&mut self, thread_active: bool, cx: &mut Context<'_, Self>) {
        let next = if thread_active {
            ComposerThreadState::Active
        } else {
            ComposerThreadState::New
        };
        if self.thread_state != next {
            self.thread_state = next;
            cx.notify();
        }
    }

    pub(crate) const fn is_generating(&self) -> bool {
        self.generation_status.is_generating()
    }

    pub(crate) const fn thread_is_active(&self) -> bool {
        self.thread_state.is_active()
    }

    pub(crate) fn set_command_catalog(
        &mut self,
        catalog: Arc<dyn CommandCatalog>,
        cx: &mut Context<'_, Self>,
    ) {
        self.command_catalog = Some(catalog);
        cx.notify();
    }

    pub(crate) fn set_agent_capability(
        &mut self,
        capability: AgentCapability,
        cx: &mut Context<'_, Self>,
    ) {
        self.agent_capability = capability;
        cx.notify();
    }

    pub(crate) const fn agent_capability(&self) -> AgentCapability {
        self.agent_capability
    }

    pub(crate) fn workspace_root(&self) -> Option<PathBuf> {
        self.workspace_root.clone()
    }

    pub(crate) fn set_workspace_display_name(&mut self, name: &str, cx: &mut Context<'_, Self>) {
        if self.workspace_root.is_some() && self.workspace_display_name.as_deref() != Some(name) {
            self.workspace_display_name = Some(name.to_owned());
            cx.notify();
        }
    }

    pub(crate) fn set_workspace(&mut self, root: Option<PathBuf>, cx: &mut Context<'_, Self>) {
        self.workspace_task.take();
        self.retry_target = None;
        self.inline_error = None;
        if self.workspace_root != root {
            self.clear_text_file_picker();
            self.clear_project_excerpts();
            self.workspace_root = root;
            self.workspace_display_name = None;
            self.reset_instructions(None, cx);
            self.refresh_generation();
        }
        cx.notify();
    }

    pub(crate) fn set_storage_ready(&mut self, ready: bool, cx: &mut Context<'_, Self>) {
        if self.storage_is_ready() == ready {
            return;
        }
        self.storage_status = if ready {
            ComposerReadiness::Ready
        } else {
            ComposerReadiness::NotReady
        };
        cx.notify();
    }

    pub(crate) fn set_submission_state(
        &mut self,
        status: SubmissionState,
        cx: &mut Context<'_, Self>,
    ) {
        if self.submission_status != status {
            self.submission_status = status;
            cx.notify();
        }
    }

    pub(crate) const fn storage_is_ready(&self) -> bool {
        self.storage_status.is_ready()
    }

    pub(crate) const fn submission_is_ready(&self) -> bool {
        matches!(self.submission_status, SubmissionState::Ready)
    }

    pub(crate) fn set_account_error(
        &mut self,
        error: Option<ErrorPresentation>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.blocking_error != error {
            self.blocking_error = error;
            cx.notify();
        }
    }

    pub(crate) fn prepare_model_retry(
        &mut self,
        message_id: MessageId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.retry_target = Some(message_id);
        self.focus(window, cx);
        cx.notify();
    }

    pub(crate) fn clear_model_retry(&mut self, cx: &mut Context<'_, Self>) {
        if self.retry_target.take().is_some() {
            cx.notify();
        }
    }

    pub(crate) fn set_inline_error(
        &mut self,
        error: ErrorPresentation,
        cx: &mut Context<'_, Self>,
    ) {
        if self.inline_error == Some(error) {
            cx.emit(PromptComposerEvent::ExplainError(error));
        }
        self.inline_error = Some(error);
        cx.notify();
    }

    pub(crate) const fn inline_error(&self) -> Option<ErrorPresentation> {
        self.inline_error
    }

    pub(crate) const fn blocking_error(&self) -> Option<ErrorPresentation> {
        self.blocking_error
    }

    pub(crate) const fn is_model_retry(&self) -> bool {
        self.retry_target.is_some()
    }

    pub(crate) fn prepare_continuation(
        &mut self,
        prompt: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.retry_target = None;
        self.slash_mode = SlashMode::Commands;
        self.input.update(cx, |input, cx| {
            input.set_value(prompt, window, cx);
        });
        self.focus(window, cx);
        cx.notify();
    }

    pub fn clear_after_submit(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.quote_card = None;
        self.clear_text_file_picker();
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.preview_generation = self.preview_generation.wrapping_add(1);
        self.preview_task.take();
        self.clear_code_preview(cx);
        self.attachments.clear();
        self.clear_project_excerpts();
        self.selected_command = None;
        self.instructions.turn = None;
        self.slash_mode = SlashMode::Commands;
        self.inline_error = None;
        cx.notify();
    }

    pub(crate) fn has_submitted_images(&self, submitted: &PromptRequest) -> bool {
        self.attachments
            .iter()
            .map(|image| &image.path)
            .eq(submitted.attachments.iter())
    }

    pub(crate) fn clear_submitted(
        &mut self,
        submitted: &PromptRequest,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.instructions.turn = None;
        let same_prompt = self.prompt_text(cx).trim() == submitted.prompt.as_ref();
        let same_attachments = self.has_submitted_images(submitted);
        let same_command = self.selected_command == submitted.command_id;
        let same_excerpts = self.project_excerpts == submitted.project_excerpts;
        if same_prompt && same_attachments && same_command && same_excerpts {
            self.clear_after_submit(window, cx);
        } else if same_excerpts {
            self.clear_project_excerpts();
            cx.notify();
        }
    }

    pub(crate) fn schedule_code_preview(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.preview_generation = self.preview_generation.wrapping_add(1);
        let generation = self.preview_generation;
        self.preview_task.take();

        let source = self.input.read(cx).value().to_string();
        if !source.contains("```") {
            self.clear_code_preview(cx);
            cx.notify();
            return;
        }

        self.preview_task = Some(cx.spawn_in(window, async move |composer, window| {
            window
                .background_executor()
                .timer(Duration::from_millis(60))
                .await;
            let blocks = window
                .background_executor()
                .spawn(async move { code_fence::fenced_blocks(&source) })
                .await;

            _ = composer.update_in(window, |composer, _, cx| {
                if composer.preview_generation != generation {
                    return;
                }
                composer.preview_task = None;
                composer.apply_code_preview(&blocks, cx);
            });
        }));
        cx.notify();
    }

    fn apply_code_preview(
        &mut self,
        blocks: &[code_fence::FencedCodeBlock],
        cx: &mut Context<'_, Self>,
    ) {
        let source = code_fence::preview_markdown(blocks);
        if self.preview_source == source {
            return;
        }

        self.preview_line_count = source.lines().count();
        self.preview_source.clone_from(&source);
        self.preview
            .update(cx, |preview, cx| preview.set_text(&source, cx));
        cx.notify();
    }

    fn clear_code_preview(&mut self, cx: &mut Context<'_, Self>) {
        if self.preview_source.is_empty() {
            return;
        }
        self.preview_source.clear();
        self.preview_line_count = 0;
        self.preview
            .update(cx, |preview, cx| preview.set_text("", cx));
    }

    pub(crate) fn handle_shift_enter(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let (value, cursor) = {
            let input = self.input.read(cx);
            (input.value(), input.cursor())
        };
        let Some(auto_close) = code_fence::opening_fence_after_newline(&value, cursor) else {
            self.schedule_code_preview(window, cx);
            return;
        };

        self.input.update(cx, |input, cx| {
            input.insert(auto_close.insertion, window, cx);
            input.set_selected_range(cursor..cursor, cx);
        });
        self.schedule_code_preview(window, cx);
    }
}
