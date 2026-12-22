use super::*;
use crate::components::{provider_icon, sidebar::ConversationSummary};

impl MainView {
    pub(super) fn recent_chats(
        &self,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let viewport = window.viewport_size();
        if viewport.height < px(700.)
            || self.panel_width(viewport.width, cx) < px(680.)
            || self.other_pane_key().is_some()
            || self.tab.workbench_open
        {
            return None;
        }
        let composer = self.tab.composer.read(cx);
        let root = composer.workspace_root();
        let chats = self.sidebar.read(cx).recent_chats(root.as_deref());
        if chats.is_empty() {
            return None;
        }
        // Reserve the same height while typing, with no hidden focus targets.
        let recent = v_flex()
            .w_full()
            .max_w(px(660.))
            .flex_none()
            .h(px(134.))
            .pt(px(24.))
            .gap(px(8.));
        if composer.has_draft(cx) {
            return Some(recent.into_any_element());
        }
        Some(
            recent
                .id("recent-chats")
                .debug_selector(|| "recent-chats".into())
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .h(px(28.))
                        .child(
                            div()
                                .font_medium()
                                .text_size(px(13.))
                                .child(if root.is_some() {
                                    "Recent in this project"
                                } else {
                                    "Recent chats"
                                }),
                        )
                        .child(
                            Button::new("recent-search")
                                .ghost()
                                .small()
                                .text_color(cx.theme().muted_foreground)
                                .label("Search all chats")
                                .icon(IconName::Search)
                                .on_click(
                                    cx.listener(|main, _, window, cx| main.open_finder(window, cx)),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .w_full()
                        .gap(px(10.))
                        .children(chats.into_iter().map(|chat| Self::recent_card(chat, cx))),
                )
                .into_any_element(),
        )
    }

    fn recent_card(chat: &ConversationSummary, cx: &Context<'_, Self>) -> Button {
        let id = chat.id;
        let status = chat.activity.map_or_else(
            || chat.updated.clone(),
            |activity| activity.label().to_owned(),
        );
        Button::new(("resume-chat", id.0))
            .debug_selector(move || format!("resume-chat-{}", id.0))
            .accessibility_label(format!("Resume {}, {status}", chat.title))
            .tooltip(chat.title.clone())
            .ghost()
            .flex_1()
            .min_w_0()
            .h(px(74.))
            .px(px(13.))
            .border_1()
            .border_color(cx.theme().border)
            .rounded(px(10.))
            .bg(cx.theme().secondary.opacity(0.55))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(9.))
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(
                                provider_icon(Some(&chat.provider))
                                    .size(px(15.))
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(status),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_size(px(13.))
                            .child(chat.title.clone()),
                    ),
            )
            .on_click(cx.listener(move |main, _, window, cx| {
                let composer = main.tab.composer.read(cx);
                if main.tab.id.is_none()
                    && !composer.has_draft(cx)
                    && main
                        .sidebar
                        .read(cx)
                        .recent_chats(composer.workspace_root().as_deref())
                        .iter()
                        .any(|chat| chat.id == id)
                {
                    main.navigate(Some(id), window, cx);
                }
            }))
    }
}
