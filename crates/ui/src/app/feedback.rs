//! Keep transient errors in the window. The composer still owns validation.
use super::{AccountState, Context, MainView, Window, history::Operation};
use crate::{
    ErrorPresentation, MagentaError,
    components::prompt_input::PromptRequest,
    error::{error_toast, error_toast_with_message},
};
use gpui_kit::component::WindowExt as _;

#[derive(Default, PartialEq, Eq)]
pub(super) struct PromptFeedback {
    account: Option<(ErrorPresentation, bool)>,
    draft: Option<(u64, ErrorPresentation)>,
    previous_image_owner: Option<(u64, Option<magenta_core::ConversationId>)>,
}

struct PreviousImageSelection;

impl MainView {
    pub(super) fn report_submit_failure(
        &mut self,
        error: &MagentaError,
        submitted: &PromptRequest,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let presentation = error.presentation();
        if presentation.code.starts_with("MAG-ATTACHMENT-")
            && !self.tab.composer.read(cx).has_submitted_images(submitted)
        {
            // The store validated an earlier selection. Report the failed
            // attempt once without attaching its error to the revised draft.
            self.tab.pending_send_notice = Some(ErrorPresentation {
                title: "Message not sent",
                message: "An image in the previous selection failed. Check the draft and try again.",
                ..presentation
            });
            // Queued navigation runs as preparation finishes. Leave an
            // unseen notice with its tab until that draft is visible.
            cx.defer_in(window, Self::sync_prompt_feedback);
            return;
        }
        self.present_composer_error(error, cx);
    }

    pub(super) fn suspend_prompt_feedback(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.finder_open.is_open() {
            window.remove_notification::<PromptFeedback>(cx);
            if let Some((key, _)) = self.feedback.previous_image_owner.take() {
                window.remove_notification1::<PreviousImageSelection>(key, cx);
            }
        }
    }

    pub(super) fn sync_prompt_feedback(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        // Search owns the top of the window. Deliver new errors when it closes.
        if self.finder_open.is_open() {
            return;
        }
        self.update_prompt_notice(None, window, cx);
        if self.deferred_navigation.is_none()
            && self.loading_conversation.is_none()
            && let Some(notice) = self.tab.pending_send_notice.take()
        {
            let key = self.tab.key();
            self.feedback.previous_image_owner = Some((key, self.tab.id));
            window.push_notification(error_toast(notice).id1::<PreviousImageSelection>(key), cx);
        }
    }

    pub(super) fn update_prompt_notice(
        &mut self,
        reminder: Option<ErrorPresentation>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        // A new attempt or a different tab ends the old send notice.
        // Tab changes can run inside an update of the window root.
        if let Some(owner) = self.feedback.previous_image_owner
            && (owner != (self.tab.key(), self.tab.id) || self.operation == Operation::Preparing)
        {
            self.feedback.previous_image_owner = None;
            cx.defer_in(window, move |_, window, cx| {
                window.remove_notification1::<PreviousImageSelection>(owner.0, cx);
            });
        }
        let composer = self.tab.composer.read(cx);
        let draft = composer.inline_error().map(|error| (self.tab.key(), error));
        let account = composer.blocking_error().map(|error| {
            // Setup provides recovery instructions. An intentional sign-out
            // needs no alert. Still track both to clear explicit reminders.
            // Compare already shows a persistent catalog error and a retry.
            // Announce it in chat if the failure still exists on dismissal.
            let in_comparison = self.comparison.as_ref().is_some_and(|d| d.round.is_none())
                && matches!(self.model_catalog_state, super::ModelCatalogState::Failed(e) if e == error)
                && self.account_state.connected().is_some();
            let announce = (self.tab.id.is_some() || crate::settings::setup_acknowledged(cx))
                && !matches!(self.account_state, AccountState::SignedOut)
                && !in_comparison;
            (error, announce)
        });

        let state = PromptFeedback {
            account,
            draft,
            ..self.feedback
        };
        let retry = reminder.is_some_and(|error| {
            composer.blocking_error() == Some(error) || composer.inline_error() == Some(error)
        });
        if state == self.feedback && !retry {
            return;
        }
        self.feedback = state;
        let account = account
            .and_then(|(error, announce)| (announce || reminder == Some(error)).then_some(error));
        let notice = match (draft, account) {
            // The native stack collapses older notices. Keep both recovery
            // instructions readable without moving focus out of the editor.
            (Some((_, error)), Some(blocker)) => error_toast_with_message(
                error,
                format!("{}\n{}. {}", error.message, blocker.title, blocker.message),
            ),
            (Some((_, error)), None) | (None, Some(error)) => error_toast(error),
            (None, None) => {
                window.remove_notification::<PromptFeedback>(cx);
                return;
            }
        };
        window.push_notification(notice.id::<PromptFeedback>(), cx);
    }
}
