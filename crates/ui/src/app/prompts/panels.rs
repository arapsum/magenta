use super::{render::button, *};
use gpui_kit::component::Disableable as _;

impl PromptLibrary {
    pub(super) fn editor(&self, editor: &Editor, cx: &Context<'_, Self>) -> AnyElement {
        let busy = self.task.is_some();
        let theme = cx.theme();
        let content = v_flex()
            .gap(px(14.))
            .p(px(18.))
            .child(
                v_flex()
                    .gap(px(6.))
                    .child(div().font_medium().child("Name"))
                    .child(
                        div()
                            .id("library-name")
                            .debug_selector(|| "library-name".into())
                            .child(
                                Input::new(&editor.name)
                                    .w_full()
                                    .disabled(busy)
                                    .accessibility_id("template-name")
                                    .aria_label("Prompt name"),
                            ),
                    ),
            )
            .child(
                v_flex()
                    .gap(px(6.))
                    .child(div().font_medium().child("Prompt"))
                    .child(
                        div()
                            .id("library-body")
                            .debug_selector(|| "library-body".into())
                            .child(
                                Textarea::new(&editor.body)
                                    .w_full()
                                    .disabled(busy)
                                    .text_size(px(14.))
                                    .line_height(px(21.))
                                    .aria_label("Prompt template"),
                            ),
                    )
                    .child(
                        div()
                            .text_color(theme.muted_foreground)
                            .text_size(px(12.))
                            .child(
                                "Use {{name}} for a variable. Repeat it to reuse the same value.",
                            ),
                    ),
            );
        v_flex()
            .min_h_0()
            .flex_1()
            .child(
                div()
                    .id("library-editor")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(content),
            )
            .child(
                Self::footer(cx).child(self.cancel(cx)).child(
                    button(
                        "library-save",
                        if busy {
                            "Saving…"
                        } else {
                            "Save and preview"
                        },
                    )
                    .primary()
                    .disabled(busy)
                    .on_click(
                        cx.listener(|library, _, window, cx| library.save_editor(window, cx)),
                    ),
                ),
            )
            .into_any_element()
    }

    pub(super) fn preview_panel(
        &self,
        preview: &Preview,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let values = preview.values(cx);
        let (text, issue) = match preview.pattern.try_expand(&values) {
            Ok(text) => (text, None),
            Err(error) => (preview.pattern.preview(&values), Some(error)),
        };
        let theme = cx.theme();
        let disabled = issue.is_some();
        let insert_label = match (!self.source.selection.is_empty(), compact) {
            (true, false) => "Replace selection",
            (true, true) => "Replace",
            (false, false) => "Insert at cursor",
            (false, true) => "Insert",
        };
        v_flex()
            .min_h_0()
            .flex_1()
            .child(
                div()
                    .id(("library-preview-panel", preview.index))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(Self::preview_content(preview, text, cx)),
            )
            .child(
                div()
                    .px(px(18.))
                    .py(px(9.))
                    .text_size(px(12.))
                    .text_color(match issue {
                        Some(PromptExpansionError::MissingValues) | None => theme.muted_foreground,
                        Some(_) => theme.danger,
                    })
                    .child(issue.map_or_else(
                        || {
                            if self.source.can_insert {
                                "You can edit the draft before sending.".to_owned()
                            } else {
                                "This chat is unavailable for insertion. Open a new tab instead."
                                    .to_owned()
                            }
                        },
                        |error| error.to_string(),
                    )),
            )
            .child(
                Self::footer(cx)
                    .child(
                        button(
                            "library-review-task",
                            if compact { "Run…" } else { "Run task…" },
                        )
                        .outline()
                        .disabled(disabled)
                        .on_click(
                            cx.listener(|library, _, window, cx| library.review_task(window, cx)),
                        ),
                    )
                    .child(
                        button(
                            "library-new-tab",
                            if compact {
                                "New tab"
                            } else {
                                "Open in new tab"
                            },
                        )
                        .outline()
                        .disabled(disabled)
                        .on_click(cx.listener(|library, _, _, cx| library.insert(true, cx))),
                    )
                    .child(
                        button("library-insert", insert_label)
                            .primary()
                            .disabled(disabled || !self.source.can_insert)
                            .on_click(cx.listener(|library, _, _, cx| library.insert(false, cx))),
                    ),
            )
            .into_any_element()
    }

    fn preview_content(
        preview: &Preview,
        text: String,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .min_w_0()
            .gap(px(14.))
            .p(px(18.))
            .children(
                preview
                    .pattern
                    .variables()
                    .iter()
                    .zip(&preview.fields)
                    .enumerate()
                    .map(|(index, (name, input))| {
                        v_flex()
                            .gap(px(5.))
                            .min_w_0()
                            .child(
                                div()
                                    .font_medium()
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(name.clone()),
                            )
                            .child(
                                div()
                                    .id(("library-variable", index))
                                    .debug_selector(move || format!("library-variable-{index}"))
                                    .child(Textarea::new(input).aria_label(name.clone()).w_full()),
                            )
                    }),
            )
            .child(
                v_flex()
                    .gap(px(6.))
                    .min_w_0()
                    .child(div().font_medium().child("Insertion preview"))
                    .child(
                        div()
                            .id("library-preview")
                            .debug_selector(|| "library-preview".into())
                            .min_w_0()
                            .p(px(13.))
                            .text_size(px(14.))
                            .line_height(px(22.))
                            .bg(theme.background.opacity(0.65))
                            .border_1()
                            .border_color(theme.border)
                            .rounded(px(8.))
                            .whitespace_normal()
                            .child(text),
                    ),
            )
    }

    pub(super) fn confirm_delete(&self, index: usize, cx: &Context<'_, Self>) -> AnyElement {
        let message = "This removes the template from this device. Existing messages and drafts stay unchanged.";
        v_flex()
            .min_h_0()
            .flex_1()
            .child(
                v_flex()
                    .p(px(24.))
                    .gap(px(12.))
                    .flex_1()
                    .justify_center()
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_semibold()
                            .child(self.prompts[index].name.clone()),
                    )
                    .child(div().text_color(cx.theme().muted_foreground).child(message)),
            )
            .child(
                Self::footer(cx).child(self.cancel(cx)).child(
                    button("library-confirm-delete", "Delete prompt")
                        .danger()
                        .disabled(self.task.is_some())
                        .on_click(cx.listener(|library, _, window, cx| library.delete(window, cx))),
                ),
            )
            .into_any_element()
    }

    pub(super) fn cancel(&self, cx: &Context<'_, Self>) -> Button {
        button("library-cancel", "Cancel")
            .ghost()
            .disabled(self.task.is_some())
            .on_click(cx.listener(|library, _, window, cx| library.back(window, cx)))
    }

    pub(super) fn footer(cx: &Context<'_, Self>) -> gpui_kit::Div {
        h_flex()
            .justify_end()
            .gap(px(8.))
            .flex_none()
            .h(px(62.))
            .border_t_1()
            .border_color(cx.theme().border)
            .px(px(16.))
    }
}
