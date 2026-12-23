//! A side chat is an explicit excerpt and an in-memory exchange. Returning
//! a reply only appends to the original tab, even if navigation was pending.
use super::*;
use crate::components::{MessageMarkdown, tabbable_button};
use gpui_kit::component::Disableable as _;

pub(super) struct SideChat {
    origin: (u64, Option<ConversationId>),
    quote: SharedString,
    source: SharedString,
    passage: MessageMarkdown,
}

impl SideChat {
    pub(super) fn preview(&self, cx: &App) -> AnyElement {
        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .gap(px(10.))
            .p(px(18.))
            .child(
                h_flex()
                    .gap(px(6.))
                    .font_medium()
                    .text_size(px(14.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .child("Included with your first question"),
                    )
                    .child(
                        gpui_kit::component::clipboard::Clipboard::new("side-copy-quote")
                            .value(self.source.clone())
                            .tooltip("Copy quote as Markdown"),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child("Other messages, project files and tools stay out of this chat."),
            )
            .child(
                div()
                    .id("side-passage")
                    .debug_selector(|| "side-passage".into())
                    .min_h_0()
                    .max_h_full()
                    .w_full()
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .w_full()
                            .border_l_2()
                            .border_color(cx.theme().magenta)
                            .bg(cx.theme().muted.opacity(0.4))
                            .p(px(12.))
                            .child(self.passage.render(cx)),
                    ),
            )
            .into_any_element()
    }
}

impl TemporaryChat {
    pub(super) const fn title(&self) -> &'static str {
        if self.side.is_some() {
            "Side chat"
        } else {
            "Temporary chat"
        }
    }

    pub(super) fn question(&self, cx: &App) -> Result<String, &'static str> {
        let text = self.input.read(cx).value();
        if text.trim().is_empty() {
            return Err("Enter a question.");
        }
        if let Some(side) = &self.side
            && !self.turns.iter().any(|turn| {
                turn.answer.status == Status::Complete && !turn.answer.text.trim().is_empty()
            })
        {
            return Ok(format!("{}{text}", side.quote));
        }
        Ok(text.to_string())
    }

    fn can_bring_back(&self, main: &MainView, cx: &Context<'_, MainView>) -> bool {
        self.side
            .as_ref()
            .is_some_and(|side| side.origin == (main.tab.key(), main.tab.id))
            && !self.confirming
            && self.generation.is_some()
            && !main.close_requested.is_requested()
            && !main.tab.composer.read(cx).is_model_retry()
            && main.can_write(cx)
    }

    pub(super) fn bring_back(
        &self,
        index: usize,
        main: &MainView,
        cx: &Context<'_, MainView>,
    ) -> Option<AnyElement> {
        self.side.as_ref()?;
        let turn = self.turns.get(index)?;
        if turn.answer.status != Status::Complete
            || turn.answer.text.trim().is_empty()
            || self.confirming
        {
            return None;
        }
        let added = turn.added_to_draft;
        let enabled = !added && self.can_bring_back(main, cx);
        let hint = if added {
            "Quoted in the original draft"
        } else if enabled {
            "Append this reply as a quote without sending"
        } else {
            "The original draft is unavailable. Copy the reply to keep it."
        };
        Some(
            tabbable_button(
                Button::new(("side-bring-back", index))
                    .debug_selector(move || format!("side-bring-back-{index}"))
                    .outline()
                    .small()
                    .disabled(!enabled)
                    .label(if added {
                        "Added to draft"
                    } else {
                        "Add to draft"
                    })
                    .tooltip(hint)
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.bring_back_reply(index, window, cx);
                    })),
                enabled,
            )
            .into_any_element(),
        )
    }
}

impl MainView {
    pub(in crate::app) fn ask_on_side(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_open_dialog(cx) || text.trim().is_empty() {
            return;
        }
        self.open_temporary(window, cx);
        if let Some(chat) = &mut self.temporary {
            chat.side = Some(SideChat {
                origin: (self.tab.key(), self.tab.id),
                quote: PromptComposer::quoted_text(text).into(),
                source: text.to_owned().into(),
                passage: MessageMarkdown::new(text, cx),
            });
            cx.notify();
        }
    }

    fn bring_back_reply(&mut self, index: usize, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self
            .temporary
            .as_ref()
            .is_some_and(|chat| chat.can_bring_back(self, cx))
        {
            return;
        }
        let Some(chat) = self.temporary.as_mut() else {
            return;
        };
        let Some(turn) = chat.turns.get_mut(index) else {
            return;
        };
        if turn.added_to_draft
            || turn.answer.status != Status::Complete
            || turn.answer.text.trim().is_empty()
        {
            return;
        }
        self.tab.composer.update(cx, |composer, cx| {
            composer.append_quote(&turn.answer.text, window, cx);
        });
        turn.added_to_draft = true;
        chat.input.focus_handle(cx).focus(window, cx);
        cx.notify();
    }
}
