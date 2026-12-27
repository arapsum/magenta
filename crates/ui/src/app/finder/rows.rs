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
        let result = if selected {
            self.finder_matches.target(result)
        } else {
            result
        };
        let (prefix, id) = match (self.finder_scope, result.message_id) {
            (FinderScope::Bookmarks, Some(message)) => ("finder-bookmark", message.0),
            _ => ("finder-conversation", result.conversation_id.0),
        };
        let accessibility_label = if result.snippet.is_empty() {
            result.title.clone()
        } else {
            format!("{}. {}", result.title, result.snippet)
        };
        let accessibility_label = if self.finder_filter.archived {
            format!("Archived · {accessibility_label}")
        } else {
            accessibility_label
        };
        let title = highlighted_text(result.title.clone(), result.title_highlights.clone(), cx);
        let has_snippet = !result.snippet.is_empty();
        let snippet = highlighted_text(
            result.snippet.clone(),
            result.snippet_highlights.clone(),
            cx,
        );
        let selected_result = result;
        let content = self.finder_conversation_content(title, snippet, has_snippet, updated, cx);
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
            .pl(px(2.))
            .pr(px(10.))
            .justify_start()
            .rounded(px(8.))
            .when(selected, |this| {
                this.bg(cx.theme().accent)
                    .text_color(cx.theme().accent_foreground)
                    .child(crate::components::visual::selection_mark(cx))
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
        &self,
        title: StyledText,
        snippet: StyledText,
        has_snippet: bool,
        updated: SharedString,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        h_flex()
            .w_full()
            .pl(px(8.))
            .items_center()
            .gap(px(12.))
            .child(
                Icon::new(if self.finder_scope == FinderScope::Bookmarks {
                    gpui_kit::assets::IconName::Star
                } else if self.finder_filter.archived {
                    gpui_kit::assets::IconName::Archive
                } else {
                    gpui_kit::assets::IconName::MessageSquare
                })
                .size(px(16.))
                .text_color(cx.theme().muted_foreground),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    // Keep the timestamp beside the title so the match
                    // has the full second line, even in a compact Finder.
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_medium()
                                    .text_size(px(13.))
                                    .child(title),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .text_size(px(11.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(updated),
                            ),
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
            .into_any_element()
    }

    pub(super) fn finder_new_chat_row(
        scoped: bool,
        selected: bool,
        view: Entity<Self>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let label = if scoped {
            "New chat in this project"
        } else {
            "New chat"
        };
        Button::new("finder-new-chat")
            .debug_selector(|| "finder-new-chat".into())
            .ghost()
            .small()
            .role(Role::ListBoxOption)
            .selected(selected)
            .accessibility_label(label)
            .w_full()
            .h(px(40.))
            .pl(px(2.))
            .pr(px(10.))
            .justify_start()
            .rounded(px(8.))
            .when(selected, |this| {
                this.bg(cx.theme().accent)
                    .text_color(cx.theme().accent_foreground)
                    .child(crate::components::visual::selection_mark(cx))
            })
            .focus_visible(|this| this.border_1().border_color(cx.theme().ring))
            .child(
                h_flex()
                    .w_full()
                    .pl(px(8.))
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
                            .child(label),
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
