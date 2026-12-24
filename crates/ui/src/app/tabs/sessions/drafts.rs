use gpui_kit::component::input::TextareaState;

use super::*;

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Recipient {
    tab: u64,
    conversation: Option<ConversationId>,
    pub(super) workspace: Option<PathBuf>,
}

impl Recipient {
    pub(super) fn for_tab(tab: &ConversationTab, cx: &App) -> Self {
        Self {
            tab: tab.key(),
            conversation: tab.id,
            workspace: tab.composer.read(cx).workspace_root(),
        }
    }
}

pub(super) struct MultiChatDraft {
    pub(super) input: Entity<TextareaState>,
    pub(super) recipients: Vec<Recipient>,
    pub(super) error: Option<&'static str>,
    _subscription: Subscription,
}

impl MainView {
    pub(super) fn draft_blocker(&self, tab: &ConversationTab, cx: &App) -> Option<&'static str> {
        if let Some(id) = tab.id {
            if self.sidebar.read(cx).is_archived(id) {
                return Some("Archived");
            }
            if self.response_runs.has_active_for(Some(id))
                || self.response_runs.has_unfinalized_for(Some(id))
                || self.response_runs.has_workspace_review_for(Some(id))
            {
                return Some("Work in progress");
            }
            if tab.conversation.read(cx).is_viewing_older_messages() {
                return Some("Viewing earlier messages");
            }
        }
        tab.composer.read(cx).prepared_draft_blocker(cx)
    }

    pub(super) fn begin_multi_chat_drafts(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(board) = &mut self.tabs.sessions else {
            return;
        };
        if board.draft.is_some() {
            return;
        }
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 5)
                .placeholder("Write a shared instruction…")
        });
        let subscription = cx.subscribe(&input, |_, _, _: &InputEvent, cx| cx.notify());
        input.read(cx).focus_handle(cx).focus(window, cx);
        board.draft = Some(MultiChatDraft {
            input,
            recipients: Vec::new(),
            error: None,
            _subscription: subscription,
        });
        board.notice = None;
        cx.notify();
    }

    pub(super) fn discard_multi_chat_drafts(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(board) = &mut self.tabs.sessions {
            board.draft = None;
            board.entry_focus.focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn select_draft_recipient(
        &mut self,
        recipient: &Recipient,
        checked: bool,
        cx: &mut Context<'_, Self>,
    ) {
        let eligible = !checked
            || self.open_tabs().any(|tab| {
                tab.key() == recipient.tab
                    && &Recipient::for_tab(tab, cx) == recipient
                    && self.draft_blocker(tab, cx).is_none()
            });
        let Some(draft) = self
            .tabs
            .sessions
            .as_mut()
            .and_then(|board| board.draft.as_mut())
        else {
            return;
        };
        draft
            .recipients
            .retain(|selected| selected.tab != recipient.tab);
        if checked && eligible {
            draft.recipients.push(recipient.clone());
        } else if checked {
            draft.error = Some("This tab changed. Review its details before selecting it.");
        }
        cx.notify();
    }

    pub(super) fn prepare_multi_chat_drafts(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(draft) = self
            .tabs
            .sessions
            .as_ref()
            .and_then(|board| board.draft.as_ref())
        else {
            return;
        };
        let text = draft.input.read(cx).value();
        if text.trim().is_empty() || draft.recipients.is_empty() || !self.can_edit_history() {
            return;
        }
        // The original tab, saved conversation and project all have to match.
        // Check every recipient before editing any composer.
        let matching = self
            .open_tabs()
            .filter(|tab| self.draft_blocker(tab, cx).is_none())
            .map(|tab| (Recipient::for_tab(tab, cx), &tab.composer))
            .filter(|(target, _)| draft.recipients.contains(target))
            .map(|(target, composer)| (target, composer.clone()))
            .collect::<Vec<_>>();
        if matching.len() != draft.recipients.len() {
            if let Some(draft) = self
                .tabs
                .sessions
                .as_mut()
                .and_then(|board| board.draft.as_mut())
            {
                draft.recipients = matching.into_iter().map(|(target, _)| target).collect();
                draft.error =
                    Some("Some selected chats changed. Review the recipients and try again.");
                cx.notify();
            }
            return;
        }
        for (_, composer) in &matching {
            composer.update(cx, |composer, cx| composer.prepare_draft(&text, window, cx));
        }
        self.discard_multi_chat_drafts(window, cx);
        if let Some(board) = &mut self.tabs.sessions {
            board.notice = Some(if matching.len() == 1 {
                "Prepared one draft. Open the chat to review and send.".to_owned()
            } else {
                format!(
                    "Prepared {} drafts. Open each chat to review and send separately.",
                    matching.len()
                )
            });
        }
    }
}
