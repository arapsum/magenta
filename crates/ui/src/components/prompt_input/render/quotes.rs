use super::*;
use crate::components::tabbable_button;
use gpui_kit::{StatefulInteractiveElement as _, component::scroll::ScrollableElement as _};

impl PromptComposer {
    pub(super) fn render_quote(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let card = self.quote_card.as_ref()?;
        let index = card.index;
        let count = self.input.read(cx).tokens().len();
        let overflow = card.scroll.max_offset().y > px(1.);
        let label = quote_label(index, count, overflow && card.editor.is_none());
        let header = h_flex()
            .w_full()
            .min_w_0()
            .gap(px(4.))
            .items_center()
            .text_size(px(12.))
            .text_color(cx.theme().muted_foreground)
            .child(
                Icon::new(gpui_kit::assets::IconName::Quote)
                    .small()
                    .text_color(cx.theme().magenta),
            )
            .child(div().flex_1().min_w_0().truncate().child(label));
        let card_view = v_flex()
            .w_full()
            .min_w_0()
            .gap(px(5.))
            .debug_selector(|| "draft-quote".into())
            .bg(cx.theme().background.opacity(0.5))
            .border_l_2()
            .border_color(cx.theme().magenta.opacity(0.75))
            .rounded_r(px(6.))
            .px(px(10.))
            .py(px(6.));
        if let Some(editor) = &card.editor {
            return Some(Self::source_editor(card_view, header, editor, cx));
        }

        let scroll = card.scroll.clone();
        let keys = scroll.clone();
        let ring = cx.theme().ring;
        let edit = Button::new("quote-edit")
            .debug_selector(|| "quote-edit".into())
            .ghost()
            .xsmall()
            .icon(Icon::new(gpui_kit::assets::IconName::Pencil))
            .when(!self.narrow_layout, |button| button.label("Edit source"))
            .tooltip("Edit quote source")
            .accessibility_label("Edit quote source")
            .on_click(cx.listener(|composer, _, window, cx| composer.edit_quote(window, cx)));
        let remove = Button::new("quote-remove")
            .debug_selector(|| "quote-remove".into())
            .ghost()
            .xsmall()
            .icon(IconName::Close)
            .tooltip("Remove quote")
            .accessibility_label("Remove quote")
            .on_click(cx.listener(|composer, _, window, cx| composer.remove_quote(window, cx)));
        Some(
            card_view
                .child(
                    header
                        .when(count > 1, |row| {
                            Self::quote_navigation(row, index, count, cx)
                        })
                        .child(tabbable_button(edit, true))
                        .child(
                            Clipboard::new("draft-quote-copy")
                                .value(card.source.clone())
                                .tooltip("Copy quote as Markdown"),
                        )
                        .child(tabbable_button(remove, true)),
                )
                .child(
                    div()
                        .id(("draft-passage", index))
                        .w_full()
                        .min_w_0()
                        .max_h(px(if self.narrow_layout { 66. } else { 110. }))
                        .track_scroll(&card.scroll)
                        .overflow_y_scroll()
                        .when(overflow, |v| {
                            v.focusable()
                                .tab_stop(true)
                                .aria_label("Quoted Markdown. Use Page Up or Page Down to scroll.")
                                .focus_visible(move |v| v.bg(ring.opacity(0.08)))
                                .on_key_down(move |event, _, cx| {
                                    visual::page_scroll(event, &keys, cx);
                                })
                        })
                        .on_prepaint(move |_, window, _| {
                            if (scroll.max_offset().y > px(1.)) != overflow {
                                window.request_animation_frame();
                            }
                        })
                        .child(card.body.render(cx))
                        .vertical_scrollbar(&card.scroll),
                )
                .into_any_element(),
        )
    }

    fn quote_navigation(
        row: gpui_kit::Div,
        index: usize,
        count: usize,
        cx: &Context<'_, Self>,
    ) -> gpui_kit::Div {
        let nav = |name: &'static str, icon, next| {
            let button = Button::new(name)
                .ghost()
                .xsmall()
                .icon(icon)
                .debug_selector(move || name.into())
                .accessibility_label(name)
                .tooltip(name)
                .on_click(cx.listener(move |composer, _, _, cx| {
                    composer.show_quote(next, cx);
                    cx.notify();
                }));
            tabbable_button(button, true)
        };
        row.child(nav(
            "Previous quote",
            IconName::ChevronLeft,
            (index + count - 1) % count,
        ))
        .child(nav(
            "Next quote",
            IconName::ChevronRight,
            (index + 1) % count,
        ))
    }

    fn source_editor(
        card_view: gpui_kit::Div,
        header: gpui_kit::Div,
        editor: &Entity<gpui_kit::component::input::TextareaState>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let cancel = Button::new("quote-cancel")
            .debug_selector(|| "quote-cancel".into())
            .ghost()
            .xsmall()
            .label("Cancel")
            .on_click(
                cx.listener(|composer, _, window, cx| composer.finish_quote(false, window, cx)),
            );
        let apply = Button::new("quote-apply")
            .debug_selector(|| "quote-apply".into())
            .outline()
            .xsmall()
            .label("Apply")
            .on_click(
                cx.listener(|composer, _, window, cx| composer.finish_quote(true, window, cx)),
            );
        card_view
            .on_key_down(
                cx.listener(|composer, event: &gpui_kit::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        composer.finish_quote(false, window, cx);
                    }
                }),
            )
            .child(
                header
                    .child(tabbable_button(cancel, true))
                    .child(tabbable_button(apply, true)),
            )
            .child(
                Textarea::new(editor)
                    .aria_label("Quote Markdown source")
                    .appearance(false)
                    .bordered(false)
                    .w_full()
                    .p_0()
                    .text_size(px(13.))
                    .line_height(px(20.)),
            )
            .into_any_element()
    }

    pub(super) fn message_input(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let positions: Vec<_> = self
            .input
            .read(cx)
            .tokens()
            .iter()
            .map(|span| span.range().start)
            .collect();
        let active = self.quote_card.as_ref().map(|card| card.index);
        div()
            .w_full()
            .flex_1()
            // The textarea emits PressEnter before bubbling a submission.
            // Consume it here so the platform does not also insert a newline.
            .on_action(|_: &gpui_kit::component::input::Enter, _, cx| cx.stop_propagation())
            .capture_action(cx.listener(
                |composer, _: &gpui_kit::component::input::Copy, window, cx| {
                    composer.copy_quote_selection(false, window, cx);
                },
            ))
            .capture_action(cx.listener(
                |composer, _: &gpui_kit::component::input::Cut, window, cx| {
                    composer.copy_quote_selection(true, window, cx);
                },
            ))
            .child(
                Textarea::new(&self.input)
                    .disabled(self.editing_quote())
                    .token(move |token, _, cx| {
                        let index = positions.partition_point(|start| *start < token.range().start);
                        let selected = token.is_selected();
                        let accent = cx.theme().magenta;
                        let multiple = positions.len() > 1;
                        let chip = h_flex()
                            .h(token.line_height())
                            .max_w(token.available_width())
                            .px(px(5.))
                            .gap(px(4.))
                            .rounded(px(5.))
                            .text_size(px(12.))
                            .font_medium()
                            .bg(if selected {
                                cx.theme().selection
                            } else {
                                accent.opacity(0.10)
                            })
                            .text_color(cx.theme().foreground)
                            .when(multiple && active == Some(index), |chip| {
                                chip.border_1().border_color(accent.opacity(0.6))
                            })
                            .child(
                                Icon::new(gpui_kit::assets::IconName::Quote)
                                    .xsmall()
                                    .text_color(accent),
                            )
                            .child(if multiple {
                                format!("Quote {}", index + 1)
                            } else {
                                "Quote".to_owned()
                            });
                        div().px(px(3.)).child(chip)
                    })
                    .on_token_click(cx.listener(
                        |composer,
                         event: &gpui_kit::component::input::InlineTokenClickEvent,
                         _,
                         cx| {
                            if let Some(index) = composer
                                .input
                                .read(cx)
                                .tokens()
                                .iter()
                                .position(|span| span.range() == event.range())
                            {
                                composer.show_quote(index, cx);
                                cx.notify();
                            }
                        },
                    ))
                    .appearance(false)
                    .bordered(false)
                    .aria_label("Chat message composer")
                    .w_full()
                    .flex_1()
                    .min_h(px(if self.thread_is_active() || self.narrow_layout {
                        34.
                    } else {
                        76.
                    }))
                    .p_0()
                    .text_size(px(if self.narrow_layout || self.thread_is_active() {
                        17.
                    } else {
                        21.
                    }))
                    .line_height(px(if self.narrow_layout || self.thread_is_active() {
                        25.
                    } else {
                        30.
                    })),
            )
    }
}

fn quote_label(index: usize, count: usize, overflow: bool) -> String {
    let mut label = if count == 1 {
        "Quote".to_owned()
    } else {
        format!("Quote {} of {count}", index + 1)
    };
    if overflow {
        label.push_str(" · Scroll ↕");
    }
    label
}
