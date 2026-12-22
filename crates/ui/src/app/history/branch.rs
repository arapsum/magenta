use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    notification::{Notification, NotificationType},
};
use gpui_kit::{AnyElement, Context, Window, div, prelude::*, px};
use magenta_core::{ConversationId, ConversationPage, MessageId};

use super::{MainView, Navigation, Operation};
use crate::MagentaError;

enum BranchTarget {
    Reply(MessageId),
    Question(MessageId),
}

impl MainView {
    pub(in crate::app) fn branch(
        &mut self,
        id: ConversationId,
        through: MessageId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_branch(id, BranchTarget::Reply(through), window, cx);
    }

    pub(in crate::app) fn edit_branch(
        &mut self,
        id: ConversationId,
        question: MessageId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_branch(id, BranchTarget::Question(question), window, cx);
    }

    fn start_branch(
        &mut self,
        id: ConversationId,
        target: BranchTarget,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.tab.id != Some(id)
            || !self.can_edit_history()
            || self.close_requested.is_requested()
        {
            return;
        }
        if self.response_runs.blocks_deletion(id)
            || self.response_runs.has_unfinalized_for(Some(id))
        {
            window.push_notification(
                Notification::new()
                    .title("Finish this conversation’s current turn first")
                    .message(
                        "Wait for the reply to save and resolve any project review before branching.",
                    )
                    .with_type(NotificationType::Warning)
                    .autohide(true),
                cx,
            );
            return;
        }
        self.close_thread_find(false, window, cx);
        if self.page_task.take().is_some() {
            self.tab.conversation.update(
                cx,
                crate::components::conversation::ConversationView::cancel_page_load,
            );
        }
        self.operation = Operation::Branching;
        self.update_composer_availability(cx);
        let history = self.history.clone();
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = match target {
                BranchTarget::Reply(through) => history
                    .branch(id, through)
                    .await
                    .map(|page| (Some(page), None)),
                BranchTarget::Question(question) => history
                    .edit_branch(id, question)
                    .await
                    .map(|(page, prompt)| (page, Some(prompt))),
            };
            _ = view.update_in(window, |main, window, cx| {
                main.operation = Operation::Idle;
                main.operation_task = None;
                match result {
                    Ok((page, prompt)) => main.show_branch(page, prompt, window, cx),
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
        cx.notify();
    }

    fn show_branch(
        &mut self,
        page: Option<ConversationPage>,
        prompt: Option<String>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if page.is_some() {
            self.refresh_summaries(window, cx);
        }
        // Honor newer navigation and close requests while the store is busy.
        if self.deferred_navigation.is_some() || self.close_requested.is_requested() {
            return;
        }
        if let Some(page) = page {
            self.activate_loaded(&page.conversation, window, cx);
            self.tab.conversation.update(cx, |conversation, cx| {
                conversation.load_page(page, cx);
            });
            if let Some(prompt) = prompt {
                self.tab.composer.update(cx, |composer, cx| {
                    composer.insert_prompt(&prompt, window, cx);
                });
            }
        } else if let Some(prompt) = prompt {
            self.open_prompt_in_new_tab(prompt, window, cx);
        }
    }

    pub(in crate::app) fn load_branch_origin(&self, id: ConversationId, cx: &Context<'_, Self>) {
        let history = self.history.clone();
        cx.spawn(async move |view, cx| {
            if let Ok(Some(origin)) = history.branch_origin(id).await {
                _ = view.update(cx, |main, cx| {
                    if let Some(tab) = main.tab_for_conversation_mut(id) {
                        tab.origin = Some(origin);
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    pub(in crate::app) fn branch_banner(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        if self.operation == Operation::Branching {
            return Some(
                div()
                    .px(px(14.))
                    .py(px(6.))
                    .text_size(px(12.))
                    .child("Preparing new branch…")
                    .into_any_element(),
            );
        }
        let origin = self.tab.origin.clone()?;
        let title = self.sidebar.read(cx).title_for(origin.conversation_id);
        let label = format!("Branched from {}", title.as_ref().unwrap_or(&origin.title));
        Some(
            h_flex()
                .debug_selector(|| "branch-origin".into())
                .flex_none()
                .px(px(12.))
                .py(px(5.))
                .gap(px(8.))
                .items_center()
                .border_b_1()
                .border_color(cx.theme().border)
                .text_size(px(12.))
                .text_color(cx.theme().muted_foreground)
                .child(Icon::new(gpui_kit::assets::IconName::GitBranch).xsmall())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(label),
                )
                .when(title.is_some(), |row| {
                    row.child(
                        Button::new("branch-source")
                            .debug_selector(|| "branch-source".into())
                            .accessibility_label("Open source message")
                            .label("View source")
                            .small()
                            .ghost()
                            .on_click(cx.listener(move |main, _, window, cx| {
                                main.start_navigation(
                                    Navigation::Origin(origin.clone()),
                                    window,
                                    cx,
                                );
                            })),
                    )
                })
                .into_any_element(),
        )
    }
}
