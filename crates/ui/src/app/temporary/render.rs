use super::*;
use crate::components::visual::FloatingSurface as _;
use crate::components::{motion, tabbable_button, visual};
use gpui_kit::component::{Disableable as _, clipboard::Clipboard, input::Textarea};
use std::fmt::Write as _;

fn suggested_title(reply: &str) -> Option<&str> {
    let line = reply.lines().next()?.trim();
    let title = line.strip_prefix("**")?.strip_suffix("**")?.trim();
    (!title.is_empty() && !title.contains('*') && title.chars().count() <= 140).then_some(title)
}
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
        let floating = width >= px(1040.) && window.viewport_size().height >= px(740.);
        let destination = self.destination_label(main, cx);
        let notice = if self.side.is_some() {
            "This chat stays out of history. If you send, your provider receives the quoted passage and side messages and may retain them."
        } else {
            "This chat stays in memory and has no project access. If you send, your provider receives the messages and may retain them."
        };
        let disclosure = format!("{destination}. {notice}");
        let dialog = v_flex()
            .id("temporary-chat")
            .debug_selector(|| "temporary-chat".into())
            .track_focus(&self.focus)
            .key_context("TemporaryChat")
            .focus_trap("temporary-chat-focus", &self.focus)
            .role(Role::Dialog)
            .aria_label(self.title())
            .size_full()
            .max_w(px(if floating { 660. } else { 724. }))
            .max_h(px(744.))
            .min_h_0()
            .min_w_0()
            .floating_panel(cx)
            .rounded(px(20.))
            .bg(theme.sidebar)
            .text_size(px(13.))
            .overflow_hidden()
            .child(self.header(destination, cx))
            .child(
                div()
                    .id("temporary-privacy")
                    .role(Role::Note)
                    .aria_label(disclosure.clone())
                    .pl(px(if floating { 96. } else { 18. }))
                    .pr(px(18.))
                    .pb(px(if floating { 21. } else { 10. }))
                    .text_color(theme.muted_foreground)
                    .bg(theme.popover)
                    .text_size(px(if floating { 16. } else { 12. }))
                    .line_height(px(if floating { 26. } else { 18. }))
                    .child(notice),
            )
            .child(self.thread(main, cx))
            .child(if self.confirming {
                self.confirm_discard(compact, cx)
            } else {
                self.composer(main, focus, &disclosure, cx)
            });
        div()
            .absolute()
            .inset_0()
            .when(floating, |v| {
                v.top(crate::components::titlebar::TITLE_BAR_HEIGHT)
            })
            .occlude()
            .p(px(if floating { 28. } else { 12. }))
            .when(floating, |overlay| overlay.pt(px(14.)))
            .flex()
            .items_center()
            .justify_center()
            .when(floating, gpui_kit::Styled::justify_end)
            .child(dialog)
            .into_any_element()
    }

    fn destination_label(&self, main: &MainView, cx: &App) -> String {
        let backend = crate::backend::label(crate::settings::active_backend(cx));
        self.generation.as_ref().map_or_else(
            || "No model connected".to_owned(),
            |generation| {
                let model = crate::components::model_label(generation, &main.models);
                let mut label = format!("{backend}  ·  {model}");
                if generation.effort != magenta_core::EffortLevel::None {
                    let _ = write!(label, "  ·  {}", generation.effort.label());
                }
                label
            },
        )
    }

    fn header(&self, destination: String, cx: &Context<'_, MainView>) -> impl IntoElement {
        h_flex()
            .px(px(28.))
            .h(px(88.))
            .flex_none()
            .items_center()
            .bg(cx.theme().popover)
            .rounded_t(px(20.))
            .gap(px(10.))
            .child(
                div()
                    .flex_none()
                    .p(px(10.))
                    .rounded(px(12.))
                    .bg(cx.theme().sidebar_accent)
                    .shadow(visual::elevation(visual::Elevation::Control, cx))
                    .child(
                        Icon::new(if self.side.is_some() {
                            gpui_kit::assets::IconName::MessageCircleQuestionMark
                        } else {
                            gpui_kit::assets::IconName::Ghost
                        })
                        .size(px(28.))
                        .text_color(cx.theme().magenta),
                    ),
            )
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .child(div().text_size(px(23.)).font_semibold().child(self.title()))
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .text_size(px(12.))
                            .line_clamp(2)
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

    fn render_turn(
        &self,
        main: &MainView,
        turn: &Turn,
        index: usize,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let reply = &turn.answer;
        let model = crate::components::model_label(&turn.origin, &main.models);
        v_flex()
            .flex_none()
            .w_full()
            .gap(px(10.))
            .child(
                visual::dialogue(("temporary-question", index), true, cx)
                    .text_size(visual::body_size(cx))
                    .line_height(visual::body_leading(cx))
                    .whitespace_normal()
                    .children(turn.segments.iter().map(|segment| segment.render(cx))),
            )
            .child(
                visual::reply(("temporary-response", index), &model, cx)
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(8.))
                            .child(crate::components::model_icon(&turn.origin).size(px(18.)))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_semibold()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .overflow_hidden()
                                    .child(model),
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
                                .font_family(crate::settings::reading_font(cx))
                                .text_size(visual::body_size(cx))
                                .line_height(visual::body_leading(cx))
                                .child(body.render(cx)),
                        )
                    })
                    .when_some(
                        suggested_title(&reply.text).filter(|_| reply.status == Status::Complete),
                        |column, title| {
                            let value = title.to_owned();
                            column.child(tabbable_button(
                                Button::new(("temporary-title", index))
                                    .ghost()
                                    .debug_selector(move || format!("temporary-copy-title-{index}"))
                                    .icon(Icon::new(IconName::Copy))
                                    .label("Copy title")
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                            value.clone(),
                                        ));
                                    }),
                                true,
                            ))
                        },
                    ),
            )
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
            .px(px(32.))
            .py(px(32.))
            .gap(px(32.))
            .text_size(px(18.))
            .line_height(px(27.))
            .children(
                self.turns
                    .iter()
                    .enumerate()
                    .map(|(index, turn)| self.render_turn(main, turn, index, cx)),
            )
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

    fn send_hint(&self, main: &MainView, running: bool, cx: &App) -> (String, bool, &'static str) {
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
                        "{send_key} to send   ·   ~{} of {} input tokens",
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

        (hint, enabled, send_key)
    }

    fn composer(
        &self,
        main: &MainView,
        focus: f32,
        disclosure: &str,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let running = self.running();
        let (hint, enabled, send_key) = self.send_hint(main, running, cx);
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
            .raised(true)
        };
        visual::composer_surface(focus, cx)
            .shadow(visual::inset(cx))
            .bg(cx.theme().tab_bar_segmented)
            .min_h(px(122.))
            .p(px(16.))
            .justify_between()
            .flex_none()
            .w_auto()
            .m(px(22.))
            .child(
                div().debug_selector(|| "temporary-input".into()).child(
                    Textarea::new(&self.input)
                        .appearance(false)
                        .bordered(false)
                        .text_size(px(17.))
                        .line_height(px(25.))
                        .w_full()
                        // GPUI Kit forwards only the textarea label to the
                        // focused entry. Announce the scope before typing.
                        .aria_label(format!("Temporary message. {disclosure}")),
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
                    .when_some(self.generation.as_ref().filter(|_| !running), |row, g| {
                        row.child(
                            h_flex()
                                .min_w_0()
                                .max_w(gpui_kit::relative(0.44))
                                .items_center()
                                .gap(px(6.))
                                .child(crate::components::model_icon(g).size(px(15.)))
                                .child(
                                    div()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(px(13.))
                                        .child(crate::components::model_label(g, &main.models)),
                                ),
                        )
                    })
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
