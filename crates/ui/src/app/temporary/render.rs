use super::*;
use crate::components::{motion, tabbable_button, visual};
use gpui_kit::component::{Disableable as _, clipboard::Clipboard, input::Textarea};
use std::fmt::Write as _;

impl TemporaryChat {
    pub(in crate::app) fn render(
        &self,
        main: &MainView,
        width: gpui_kit::Pixels,
        window: &mut Window,
        cx: &mut Context<'_, MainView>,
    ) -> AnyElement {
        let focus = motion::phase(
            "temporary-focus",
            self.input.focus_handle(cx).is_focused(window) && !self.running(),
            motion::FOCUS,
            window,
            cx,
        );
        let theme = cx.theme();
        let compact = width < px(500.);
        let floating = width >= px(1040.);
        let dialog = v_flex()
            .id("temporary-chat")
            .debug_selector(|| "temporary-chat".into())
            .track_focus(&self.focus)
            .key_context("TemporaryChat")
            .focus_trap("temporary-chat-focus", &self.focus)
            .role(Role::Dialog)
            .aria_label(self.title())
            .size_full()
            .max_w(px(if floating { 602. } else { 724. }))
            .max_h(px(760.))
            .min_h_0()
            .min_w_0()
            .rounded(px(14.))
            .shadow(visual::floating_shadow(cx))
            .border_1()
            .border_color(theme.input)
            .bg(theme.background)
            .text_size(px(13.))
            .overflow_hidden()
            .child(self.header(cx))
            .child(
                div()
                    .px(px(18.))
                    .py(px(10.))
                    .text_color(theme.muted_foreground)
                    .bg(theme.muted.opacity(0.45))
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .child(if self.side.is_some() {
                        "This chat stays out of history. Your provider receives the quoted passage and side messages and may retain them."
                    } else {
                        "Magenta keeps this chat in memory until you close it. Your provider receives the messages and may retain them."
                    }),
            )
            .child(self.thread(main, cx))
            .child(if self.confirming {
                self.confirm_discard(compact, cx)
            } else {
                self.composer(main, focus, cx)
            });
        div()
            .absolute()
            .inset_0()
            .occlude()
            .p(px(if floating { 24. } else { 12. }))
            .when(floating, |overlay| {
                overlay.pt(crate::components::titlebar::TITLE_BAR_HEIGHT + px(16.))
            })
            .flex()
            .items_center()
            .justify_center()
            .when(floating, gpui_kit::Styled::justify_end)
            .bg(theme.background.opacity(if floating { 0.38 } else { 0.72 }))
            .child(dialog)
            .into_any_element()
    }

    fn header(&self, cx: &Context<'_, MainView>) -> impl IntoElement {
        let backend = crate::backend::label(crate::settings::active_backend(cx));
        let destination = self.generation.as_ref().map_or_else(
            || "No model connected".to_owned(),
            |generation| format!("{backend} · {}", generation.model.0),
        );
        h_flex()
            .px(px(18.))
            .h(px(58.))
            .flex_none()
            .items_center()
            .bg(cx.theme().secondary)
            .border_b_1()
            .border_color(cx.theme().border)
            .gap(px(10.))
            .child(
                Icon::new(if self.side.is_some() {
                    gpui_kit::assets::IconName::MessageCircleQuestionMark
                } else {
                    gpui_kit::assets::IconName::MessageSquarePlus
                })
                .size(px(17.))
                .text_color(cx.theme().magenta),
            )
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .child(div().text_size(px(14.)).font_semibold().child(self.title()))
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .text_size(px(12.))
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .overflow_hidden()
                            .child(destination),
                    ),
            )
            .when(!self.confirming, |row| {
                row.child(tabbable_button(
                    Button::new("temporary-close")
                        .debug_selector(|| "temporary-close".into())
                        .ghost()
                        .small()
                        .icon(IconName::Close)
                        .accessibility_label("Close chat")
                        .tooltip("Close chat (Esc)")
                        .on_click(
                            cx.listener(|main, _, window, cx| main.temporary_back(window, cx)),
                        ),
                    true,
                ))
            })
    }

    fn empty(cx: &App) -> AnyElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .items_center()
            .justify_center()
            .text_center()
            .gap(px(6.))
            .px(px(18.))
            .child(
                div()
                    .font_family(crate::settings::display_font(cx))
                    .text_size(px(24.))
                    .child("What’s on your mind?"),
            )
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .child("Text only. Saved chats, project files and tools stay out."),
            )
            .into_any_element()
    }

    fn thread(&self, main: &MainView, cx: &Context<'_, MainView>) -> AnyElement {
        if self.turns.is_empty() {
            return self
                .side
                .as_ref()
                .map_or_else(|| Self::empty(cx), |side| side.preview(cx));
        }
        v_flex()
            .id("temporary-messages")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .px(px(18.))
            .py(px(14.))
            .gap(px(22.))
            .children(self.turns.iter().enumerate().map(|(index, turn)| {
                let reply = &turn.answer;
                v_flex()
                    .flex_none()
                    .w_full()
                    .gap(px(10.))
                    .child(
                        v_flex()
                            .when(
                                turn.segments.iter().any(RenderedUserSegment::is_quote),
                                gpui_kit::Styled::w_full,
                            )
                            .gap(px(8.))
                            .ml_auto()
                            .max_w(gpui_kit::relative(0.88))
                            .rounded(px(10.))
                            .px(px(12.))
                            .py(px(8.))
                            .bg(cx.theme().sidebar_accent)
                            .text_size(px(14.))
                            .line_height(px(21.))
                            .whitespace_normal()
                            .children(turn.segments.iter().map(|segment| segment.render(cx))),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(8.))
                            .child(visual::brand_mark(18.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_semibold()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .overflow_hidden()
                                    .child(reply.model.clone()),
                            )
                            .when_some(
                                self.bring_back(index, main, cx),
                                gpui_kit::ParentElement::child,
                            )
                            .when(!reply.text.is_empty(), |row| {
                                row.child(
                                    Clipboard::new(("temporary-copy", index))
                                        .value(reply.text.clone())
                                        .tooltip("Copy reply"),
                                )
                            }),
                    )
                    .when_some(reply.formatted.as_ref(), |column, body| {
                        column.child(
                            div()
                                .debug_selector(move || format!("temporary-answer-{index}"))
                                .child(body.render(cx)),
                        )
                    })
                    .when(reply.status != Status::Complete, |column| {
                        column.child(
                            div()
                                .id(("temporary-status", index))
                                .role(Role::Status)
                                .text_size(px(12.))
                                .text_color(cx.theme().muted_foreground)
                                .child(reply.status.label()),
                        )
                    })
            }))
            .into_any_element()
    }

    fn footer(cx: &App) -> gpui_kit::Div {
        v_flex()
            .flex_none()
            .px(px(16.))
            .py(px(14.))
            .gap(px(10.))
            .border_t_1()
            .border_color(cx.theme().border)
    }

    fn composer(&self, main: &MainView, focus: f32, cx: &Context<'_, MainView>) -> AnyElement {
        let running = self.running();
        let send_key = if cfg!(target_os = "macos") {
            "⌘Enter"
        } else {
            "Ctrl+Enter"
        };
        let (hint, enabled) = if running {
            ("Wait for the reply or stop it to send again.".into(), false)
        } else if let Err(error) = self.destination(main, cx) {
            (error.to_owned(), false)
        } else if self.input.read(cx).value().trim().is_empty() {
            (format!("{send_key} to send"), false)
        } else {
            match self.budget(main, cx) {
                Ok(report) => {
                    let mut hint = format!(
                        "~{} of {} input tokens",
                        report.estimated_input_tokens, report.input_budget_tokens
                    );
                    if report.omitted_messages > 0 {
                        let _ = write!(
                            hint,
                            " · {} earlier messages omitted",
                            report.omitted_messages
                        );
                    }
                    (hint, true)
                }
                Err(error) => (error.to_owned(), false),
            }
        };
        let action = if running {
            tabbable_button(
                Button::new("temporary-stop")
                    .debug_selector(|| "temporary-stop".into())
                    .outline()
                    .label("Stop")
                    .on_click(cx.listener(|main, _, window, cx| {
                        if let Some(chat) = &mut main.temporary {
                            chat.stop();
                            chat.input.focus_handle(cx).focus(window, cx);
                            cx.notify();
                        }
                    })),
                true,
            )
        } else {
            tabbable_button(
                visual::send_button(Button::new("temporary-send"), enabled, cx)
                    .debug_selector(|| "temporary-send".into())
                    .accessibility_label("Send message")
                    .tooltip(format!("Send ({send_key})"))
                    .disabled(!enabled)
                    .on_click(cx.listener(|main, _, window, cx| main.send_temporary(window, cx))),
                enabled,
            )
        };
        visual::composer_surface(focus, cx)
            .flex_none()
            .w_auto()
            .m(px(14.))
            .child(
                div().debug_selector(|| "temporary-input".into()).child(
                    Textarea::new(&self.input)
                        .appearance(false)
                        .bordered(false)
                        .text_size(px(14.))
                        .line_height(px(22.))
                        .w_full()
                        .aria_label("Temporary message"),
                ),
            )
            .child(
                h_flex()
                    .items_center()
                    .pl(px(8.))
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .child(hint),
                    )
                    .child(action),
            )
            .into_any_element()
    }

    fn confirm_discard(&self, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let label = if self.running() {
            "Stop and discard"
        } else {
            "Discard chat"
        };
        Self::footer(cx)
            .child(div().font_medium().child(if self.side.is_some() {
                "Discard this side chat? Quotes added to your draft will stay there."
            } else {
                "Discard this temporary chat and draft? You can’t recover them."
            }))
            .child(
                h_flex()
                    .gap(px(8.))
                    .justify_end()
                    .child(tabbable_button(
                        Button::new("temporary-keep")
                            .debug_selector(|| "temporary-keep".into())
                            .outline()
                            .label(if compact { "Keep" } else { "Keep chatting" })
                            .on_click(
                                cx.listener(|main, _, window, cx| main.temporary_back(window, cx)),
                            ),
                        true,
                    ))
                    .child(tabbable_button(
                        Button::new("temporary-discard")
                            .debug_selector(|| "temporary-discard".into())
                            .danger()
                            .label(label)
                            .on_click(cx.listener(|main, _, window, cx| {
                                main.discard_temporary(window, cx);
                            })),
                        true,
                    )),
            )
            .into_any_element()
    }
}
