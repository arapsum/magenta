use std::path::PathBuf;

use gpui_kit::component::input::InputContent;
use gpui_kit::{App, Context, SharedString, Window};
use magenta_application::ProjectExcerpt;
use magenta_core::CommandId;

use super::{GenerationSelection, PromptComposer, ReferenceImage, SlashMode};

/// Only the unsent input survives closing a tab. Never restore a retry
/// target or the live view and its background tasks.
pub struct Draft {
    prompt: InputContent,
    slash_mode: SlashMode,
    attachments: Vec<ReferenceImage>,
    project_excerpts: Vec<ProjectExcerpt>,
    command: Option<CommandId>,
    workspace_root: Option<PathBuf>,
    instruction_override: Option<String>,
    selection: GenerationSelection,
}

impl Draft {
    pub(crate) fn from_prompt(prompt: impl Into<SharedString>) -> Self {
        let prompt = prompt.into();
        Self {
            slash_mode: SlashMode::for_prompt(&prompt),
            prompt: prompt.into(),
            attachments: Vec::new(),
            project_excerpts: Vec::new(),
            command: None,
            workspace_root: None,
            instruction_override: None,
            selection: GenerationSelection::Default,
        }
    }
}

impl PromptComposer {
    pub(crate) fn draft_title(&self, cx: &App) -> String {
        let prompt = self.prompt_text(cx);
        if let Some(line) = prompt.trim_start().lines().next() {
            return line.chars().take(64).collect();
        }
        if let Some(command) = &self.selected_command {
            return format!("/{}", command.0);
        }
        if let Some(image) = self.attachments.first() {
            return image.name.to_string();
        }
        self.workspace_root
            .as_deref()
            .and_then(std::path::Path::file_name)
            .map_or_else(
                || "New chat".to_owned(),
                |name| name.to_string_lossy().into_owned(),
            )
    }

    pub(crate) fn is_pristine(&self, cx: &App) -> bool {
        self.input.read(cx).value().is_empty()
            && !self.has_draft(cx)
            && self.workspace_root.is_none()
            && self.workspace_task.is_none()
            && self.attachment_task.is_none()
            && self.text_file_picker.is_none()
            && matches!(self.selection, GenerationSelection::Default)
    }

    pub(crate) fn prepared_draft_blocker(&self, cx: &App) -> Option<&'static str> {
        if self.has_draft(cx)
            || !self.input.read(cx).value().is_empty()
            || self.quote_card.is_some()
        {
            return Some("Existing draft");
        }
        if self.is_generating()
            || self.workspace_task.is_some()
            || self.attachment_task.is_some()
            || self.project_excerpt_task.is_some()
            || self.text_file_picker.is_some()
            || self.saving_instructions()
        {
            return Some("Composer busy");
        }
        None
    }

    pub(crate) fn prepare_draft(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        debug_assert!(self.prepared_draft_blocker(cx).is_none());
        self.slash_mode = SlashMode::for_prompt(&text.into());
        self.inline_error = None;
        self.input
            .update(cx, |input, cx| input.replace(text, window, cx));
        self.schedule_code_preview(window, cx);
        cx.notify();
    }

    pub(crate) fn suspend(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.toggle_instructions(false, window, cx);
        self.dismiss_command_palette(window, cx);
        self.attachment_task.take();
        self.clear_text_file_picker();
        self.project_excerpt_task.take();
        self.workspace_task.take();
        self.clear_model_retry(cx);
    }

    pub(crate) fn snapshot_draft(&self, cx: &App) -> Draft {
        Draft {
            prompt: self.input.read(cx).content(),
            slash_mode: match &self.slash_mode {
                SlashMode::Literal(text) => SlashMode::Literal(text.clone()),
                SlashMode::Restorable(_) | SlashMode::Commands => SlashMode::Commands,
            },
            attachments: self.attachments.clone(),
            project_excerpts: self.project_excerpts.clone(),
            command: self.selected_command.clone(),
            workspace_root: self.workspace_root.clone(),
            instruction_override: self.instructions.turn.clone(),
            selection: self.selection.clone(),
        }
    }

    pub(crate) fn restore_draft(
        &mut self,
        draft: Draft,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.clear_text_file_picker();
        self.quote_card = None;
        self.clear_project_excerpts();
        self.workspace_root = draft.workspace_root;
        self.reset_instructions(draft.instruction_override, cx);
        self.selection = draft.selection;
        self.refresh_generation();
        self.attachments = draft.attachments;
        self.project_excerpts = draft.project_excerpts;
        self.selected_command = draft.command;
        self.slash_mode = draft.slash_mode;
        self.input
            .update(cx, |input, cx| input.set_value(draft.prompt, window, cx));
        self.schedule_code_preview(window, cx);
        cx.notify();
    }
}
