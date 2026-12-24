//! Keep transient errors in the window. The composer still owns validation.
use super::{AccountState, Context, MainView, Window, history::Operation};
use crate::{
    ErrorPresentation, MagentaError, components::prompt_input::PromptRequest, error::error_toast,
};
use gpui_kit::component::WindowExt as _;

#[derive(Default, PartialEq, Eq)]
pub(super) struct PromptFeedback {
    account: Option<(ErrorPresentation, bool)>,
    draft: Option<(u64, ErrorPresentation)>,
    previous_image_owner: Option<u64>,
}

struct PreviousImageSelection;

impl MainView {
    pub(super) fn report_submit_failure(
        &mut self,
        error: &MagentaError,
        submitted: &PromptRequest,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let presentation = error.presentation();
        if presentation.code.starts_with("MAG-ATTACHMENT-")
            && !self.tab.composer.read(cx).has_submitted_images(submitted)
        {
            // The store validated an earlier selection. Report the failed
            // attempt once without attaching its error to the revised draft.
            self.feedback.previous_image_owner = Some(self.tab.key());
            window.push_notification(
                error_toast(ErrorPresentation {
                    title: "Message not sent",
                    message: "An image in the previous selection failed. Check the draft and try again.",
                    ..presentation
                })
                .id1::<PreviousImageSelection>(self.tab.key()),
                cx,
            );
            return;
        }
        self.present_composer_error(error, cx);
    }

    pub(super) fn sync_prompt_feedback(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.update_prompt_notice(None, window, cx);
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
            && (owner != self.tab.key() || self.operation == Operation::Preparing)
        {
            self.feedback.previous_image_owner = None;
            cx.defer_in(window, move |_, window, cx| {
                window.remove_notification1::<PreviousImageSelection>(owner, cx);
            });
        }
        let composer = self.tab.composer.read(cx);
        let draft = composer.inline_error().map(|error| (self.tab.key(), error));
        let account = composer.blocking_error().map(|error| {
            // Setup provides recovery instructions. An intentional sign-out
            // needs no alert. Still track both to clear explicit reminders.
            let announce = (self.tab.id.is_some() || crate::settings::setup_acknowledged(cx))
                && !matches!(self.account_state, AccountState::SignedOut);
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
            (Some((_, error)), Some(blocker)) => error_toast(error).message(format!(
                "{}\n{}. {}",
                error.message, blocker.title, blocker.message
            )),
            (Some((_, error)), None) | (None, Some(error)) => error_toast(error),
            (None, None) => {
                window.remove_notification::<PromptFeedback>(cx);
                return;
            }
        };
        window.push_notification(notice.id::<PromptFeedback>(), cx);
    }
}
