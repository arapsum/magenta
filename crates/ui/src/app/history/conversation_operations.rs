use gpui_kit::{Context, Window};
use magenta_core::ConversationId;

use super::{MainView, Operation};
use crate::MagentaError;

impl MainView {
    pub(in crate::app) fn set_message_bookmark(
        &mut self,
        id: ConversationId,
        message: magenta_core::MessageId,
        marked: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_edit_history()
            || self.tab.id != Some(id)
            || self.close_requested.is_requested()
        {
            return;
        }
        let history = self.history.clone();
        self.operation = Operation::Bookmarking;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = history.set_bookmarked(id, message, marked).await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(()) => {
                        if let Some(tab) = main.tab_for_conversation(id) {
                            tab.conversation
                                .update(cx, |view, cx| view.mark_bookmark(message, marked, cx));
                        }
                        if main.finder_open.is_open() {
                            main.schedule_finder_search(window, cx);
                        }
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
            });
        }));
    }

    pub(crate) fn set_pinned(
        &mut self,
        id: ConversationId,
        pinned: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_edit_history() {
            return;
        }
        let history = self.history.clone();
        self.operation = Operation::Pinning;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = history.set_pinned(id, pinned).await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(()) => main.refresh_summaries(window, cx),
                    Err(source) => Self::present_storage_error(
                        &MagentaError::StorageWrite { source },
                        window,
                        cx,
                    ),
                }
                main.continue_navigation(window, cx);
                main.update_composer_availability(cx);
                main.close_if_run_work_done(window);
            });
        }));
    }

    pub(crate) fn rename_conversation(
        &mut self,
        id: ConversationId,
        title: String,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_edit_history() {
            return;
        }
        let history = self.history.clone();
        self.operation = Operation::Renaming;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = history.rename(id, title.clone()).await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(()) => {
                        if let Some(tab) = main.tab_for_conversation(id) {
                            tab.conversation.update(cx, |conversation, cx| {
                                conversation.rename(id, title, cx);
                            });
                        }
                        main.sidebar.update(cx, |sidebar, cx| {
                            sidebar.rename_succeeded(id, cx);
                        });
                        main.refresh_summaries(window, cx);
                    }
                    Err(source) => {
                        main.sidebar.update(cx, |sidebar, cx| {
                            sidebar.rename_failed(id, window, cx);
                        });
                        Self::present_storage_error(
                            &MagentaError::StorageWrite { source },
                            window,
                            cx,
                        );
                    }
                }
                main.continue_navigation(window, cx);
                main.update_composer_availability(cx);
                main.close_if_run_work_done(window);
            });
        }));
    }

    pub(crate) fn confirm_delete_conversation(
        &mut self,
        id: ConversationId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.has_review_or_notes()
            || !self.can_edit_history()
            || self.response_runs.blocks_deletion(id)
        {
            return;
        }
        let Some(title) = self.sidebar.read(cx).title_for(id) else {
            return;
        };
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        self.pending_deletion = Some(super::super::PendingDeletion {
            id,
            title,
            focus_handle,
        });
        cx.notify();
    }

    pub(crate) fn cancel_delete_conversation(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.pending_deletion.take().is_some() {
            self.focus_handle.focus(window, cx);
            cx.notify();
        }
    }

    pub(crate) fn confirm_pending_deletion(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if !self.can_edit_history() {
            return;
        }
        let Some(pending) = self.pending_deletion.take() else {
            return;
        };
        self.delete_conversation(pending.id, window, cx);
    }

    pub(super) fn delete_conversation(
        &mut self,
        id: ConversationId,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_edit_history() || self.response_runs.blocks_deletion(id) {
            return;
        }
        let history = self.history.clone();
        self.operation = Operation::Deleting;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = history.delete(id).await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(()) => {
                        main.sidebar
                            .update(cx, |sidebar, cx| sidebar.delete_succeeded(id, cx));
                        main.forget_conversation(id, window, cx);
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
}
