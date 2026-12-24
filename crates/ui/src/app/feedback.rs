//! Keep transient errors in the window. The composer still owns validation.
use super::{AccountState, Context, MainView, Window};
use crate::{ErrorPresentation, error::error_toast};
use gpui_kit::component::WindowExt as _;

struct AccountNotice;
struct DraftNotice;

#[derive(Default)]
pub(super) struct PromptFeedback {
    account: Option<(ErrorPresentation, bool)>,
    draft: Option<(u64, ErrorPresentation)>,
}

impl MainView {
    pub(super) fn sync_prompt_feedback(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let composer = self.tab.composer.read(cx);
        let draft = composer.inline_error().map(|error| (self.tab.key(), error));
        let account = composer.blocking_error().map(|error| {
            // Setup provides recovery instructions. An intentional sign-out
            // needs no alert. Still track both to clear explicit reminders.
            let announce = (self.tab.id.is_some() || crate::settings::setup_acknowledged(cx))
                && !matches!(self.account_state, AccountState::SignedOut);
            (error, announce)
        });

        if self.feedback.account != account {
            self.feedback.account = account;
            if let Some((error, true)) = account {
                window.push_notification(error_toast(error).id::<AccountNotice>(), cx);
            } else {
                window.remove_notification::<AccountNotice>(cx);
            }
        }
        if self.feedback.draft != draft {
            self.feedback.draft = draft;
            if let Some((_, error)) = draft {
                window.push_notification(error_toast(error).id::<DraftNotice>(), cx);
            } else {
                window.remove_notification::<DraftNotice>(cx);
            }
        }
    }

    /// An explicit retry should explain the failure even after a toast timed out.
    pub(super) fn explain_prompt_error(
        &self,
        error: ErrorPresentation,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let composer = self.tab.composer.read(cx);
        if composer.blocking_error() == Some(error) {
            window.push_notification(error_toast(error).id::<AccountNotice>(), cx);
        } else if composer.inline_error() == Some(error) {
            window.push_notification(error_toast(error).id::<DraftNotice>(), cx);
        }
    }
}
