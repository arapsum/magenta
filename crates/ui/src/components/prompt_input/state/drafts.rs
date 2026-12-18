use std::path::PathBuf;

use gpui_kit::{Context, SharedString, Window};
use magenta_core::{CommandId, Conversation, ConversationId};

use super::{GenerationSelection, PromptComposer, ReferenceImage};

// Unsent content belongs to its conversation for the lifetime of this window.
// None is the draft that has not received a conversation ID yet.
pub(super) struct Draft {
    prompt: SharedString,
    attachments: Vec<ReferenceImage>,
    command: Option<CommandId>,
    workspace_root: Option<PathBuf>,
    selection: GenerationSelection,
}

impl PromptComposer {
    pub(crate) fn forget_draft(&mut self, id: ConversationId) {
        self.drafts.remove(&Some(id));
    }

    pub(crate) fn switch_conversation(
        &mut self,
        previous: Option<ConversationId>,
        next: Option<&Conversation>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_generating(false, cx);
        self.clear_model_retry(cx);
        let destination = next.map(|conversation| conversation.id);
        if previous.is_some() && previous == destination {
            // Jumping between search results in the same thread is just paging.
            return;
        }

        self.dismiss_command_palette(window, cx);
        self.attachment_task.take();
        self.workspace_task.take();
        let prompt = self.input.read(cx).value();
        if !prompt.is_empty() || !self.attachments.is_empty() || self.selected_command.is_some() {
            self.drafts.insert(
                previous,
                Draft {
                    prompt,
                    attachments: std::mem::take(&mut self.attachments),
                    command: self.selected_command.take(),
                    workspace_root: self.workspace_root.clone(),
                    selection: self.selection.clone(),
                },
            );
        }
        self.clear_after_submit(window, cx);
        if let Some(draft) = self.drafts.remove(&destination) {
            self.workspace_root = draft.workspace_root;
            self.selection = draft.selection;
            self.refresh_generation();
            self.attachments = draft.attachments;
            self.selected_command = draft.command;
            self.input
                .update(cx, |input, cx| input.set_value(draft.prompt, window, cx));
            self.schedule_code_preview(window, cx);
        } else if let Some(conversation) = next {
            self.workspace_root.clone_from(&conversation.workspace_root);
            self.set_configuration(&conversation.generation, cx);
        } else {
            self.workspace_root = None;
            self.reset_for_new_conversation(cx);
        }
        cx.notify();
    }
}
