use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, WindowExt as _,
    button::Button,
    h_flex,
    notification::{Notification, NotificationType},
};
use gpui_kit::{AnyElement, Context, Role, Window, div, prelude::*, px};
use magenta_core::ConversationId;

use super::{MainView, Operation};
use crate::MagentaError;

impl MainView {
    pub(in crate::app) fn set_conversation_archived(
        &mut self,
        id: ConversationId,
        archived: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_edit_history()
            || self.close_requested.is_requested()
            || self.sidebar.read(cx).is_archived(id) == archived
        {
            return;
        }
        if archived
            && (self.history_task.is_some()
                || self.response_runs.blocks_deletion(id)
                || self.response_runs.has_unfinalized_for(Some(id)))
        {
            cx.defer_in(window, |_, window, cx| {
                window.push_notification(
                    Notification::new()
                        .title("Conversation couldn’t be archived")
                        .message(
                            "Finish any response or review and wait for history to finish loading.",
                        )
                        .with_type(NotificationType::Warning)
                        .autohide(true),
                    cx,
                );
            });
            return;
        }
        let history = self.history.clone();
        self.operation = Operation::Archiving;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = history.set_archived(id, archived).await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(()) => {
                        main.sidebar
                            .update(cx, |sidebar, cx| sidebar.move_archived(id, archived, cx));
                        main.refresh_summaries(window, cx);
                    }
                    Err(source) => Self::present_storage_error(
                        &MagentaError::StorageWrite { source },
                        window,
                        cx,
                    ),
                }
                main.continue_navigation(window, cx);
                main.update_composer_availability(cx);
                main.close_if_run_work_done(window);
                cx.notify();
            });
        }));
    }

    pub(in crate::app) fn render_archived_banner(
        &self,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let id = self
            .tab
            .id
            .filter(|id| self.sidebar.read(cx).is_archived(*id))?;
        Some(
            h_flex()
                .id("archived-conversation-banner")
                .role(Role::Group)
                .aria_label("Archived conversation")
                .flex_none()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .px(px(12.))
                .py(px(6.))
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .gap(px(8.))
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(Icon::new(gpui_kit::assets::IconName::Archive).xsmall())
                        .child(div().child("Archived conversation")),
                )
                .child(
                    Button::new("restore-conversation")
                        .debug_selector(|| "restore-conversation".into())
                        .accessibility_id("restore-conversation")
                        .outline()
                        .small()
                        .label("Restore")
                        .disabled(!self.can_edit_history())
                        .on_click(cx.listener(move |main, _, window, cx| {
                            main.set_conversation_archived(id, false, window, cx);
                        })),
                )
                .into_any_element(),
        )
    }
}
