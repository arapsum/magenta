use super::*;

impl MainView {
    pub(super) fn finder_conversation_row(
        &self,
        row: FinderRow,
        selected: bool,
        view: Entity<Self>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let FinderRow { result, updated } = row;
        let (prefix, id) = match (self.finder_scope, result.message_id) {
            (FinderScope::Bookmarks, Some(message)) => ("finder-bookmark", message.0),
            _ => ("finder-conversation", result.conversation_id.0),
        };
        let accessibility_label = if result.snippet.is_empty() {
            result.title.clone()
        } else {
            format!("{}. {}", result.title, result.snippet)
        };
        let title = highlighted_text(result.title.clone(), result.title_highlights.clone());
        let has_snippet = !result.snippet.is_empty();
        let snippet = highlighted_text(result.snippet.clone(), result.snippet_highlights.clone());
        let selected_result = result;
        let content = Self::finder_conversation_content(title, snippet, has_snippet, updated, cx);
        Button::new((prefix, id))
            .ghost()
            .small()
            .debug_selector(move || format!("{prefix}-{id}"))
            .role(Role::ListBoxOption)
            .selected(selected)
            .accessibility_label(accessibility_label)
            .w_full()
            .flex_none()
            .min_h(if has_snippet { px(58.) } else { px(40.) })
            .px(px(10.))
            .justify_start()
            .rounded(px(8.))
            .when(selected, |this| {
                this.bg(cx.theme().accent)
                    .text_color(cx.theme().accent_foreground)
            })
            .focus_visible(|this| this.border_1().border_color(cx.theme().ring))
            .child(content)
            .on_click(move |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.select_finder_result(selected_result.clone(), window, cx);
                });
            })
            .into_any_element()
    }

    fn finder_conversation_content(
        title: StyledText,
        snippet: StyledText,
        has_snippet: bool,
        updated: SharedString,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        h_flex()
            .w_full()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .relative()
                    .flex_none()
                    .size(px(14.))
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        div()
                            .absolute()
                            .top(px(1.))
                            .left(px(1.))
                            .size(px(11.))
                            .rounded(px(3.))
                            .border_1()
                            .border_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .absolute()
                            .bottom(px(0.))
                            .left(px(3.))
                            .size(px(3.))
                            .border_l_1()
                            .border_b_1()
                            .border_color(cx.theme().muted_foreground),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .w_full()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .font_medium()
                            .text_size(px(13.))
                            .child(title),
                    )
                    .when(has_snippet, |this| {
                        this.child(
                            div()
                                .w_full()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .text_size(px(12.))
                                .text_color(cx.theme().muted_foreground)
                                .child(snippet),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground.opacity(0.8))
                    .child(updated),
            )
            .into_any_element()
    }

    pub(super) fn finder_new_chat_row(
        selected: bool,
        view: Entity<Self>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        Button::new("finder-new-chat")
            .ghost()
            .small()
            .role(Role::ListBoxOption)
            .selected(selected)
            .accessibility_label("New chat")
            .w_full()
            .h(px(40.))
            .px(px(10.))
            .justify_start()
            .rounded(px(8.))
            .when(selected, |this| {
                this.bg(cx.theme().accent)
                    .text_color(cx.theme().accent_foreground)
            })
            .focus_visible(|this| this.border_1().border_color(cx.theme().ring))
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        Icon::new(IconName::Plus)
                            .xsmall()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_medium()
                            .text_size(px(13.))
                            .child("New chat"),
                    )
                    .child(
                        div()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(11.))
                            .text_color(cx.theme().muted_foreground.opacity(0.8))
                            .child(if cfg!(target_os = "macos") {
                                "⌘N"
                            } else {
                                "Ctrl N"
                            }),
                    ),
            )
            .on_click(move |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.new_chat_from_finder(window, cx);
                });
            })
            .into_any_element()
    }
}
