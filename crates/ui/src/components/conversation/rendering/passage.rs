use super::*;

impl ConversationView {
    fn reply_passage(&mut self, id: MessageId, cx: &App) -> Option<String> {
        let rendered = self.messages.iter().find(|item| item.message.id == id)?;
        let message = &rendered.message;
        if self.reading_pane
            || message.role != MessageRole::Assistant
            || message.status != MessageStatus::Complete
            || message.content.trim().is_empty()
        {
            return None;
        }
        let selected = self
            .hovered_passage
            .take()
            .filter(|(target, _)| *target == id)
            .map_or_else(
                || {
                    rendered
                        .markdown
                        .as_ref()
                        .map(|state| state.read(cx).selected_text())
                        .unwrap_or_default()
                },
                |(_, text)| text,
            );
        Some(if selected.trim().is_empty() {
            message.content.clone()
        } else {
            selected
        })
    }

    pub(super) fn passage_actions(
        &self,
        id: MessageId,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let view = view.clone();
        let hover = view.clone();
        let side = view.clone();
        let composer = self.composer.read(cx);
        let disabled = !composer.submission_is_ready() || composer.is_model_retry();
        h_flex()
            .gap(px(2.))
            .id(("passage-controls", id.0))
            // The text selection is cleared as soon as focus moves to the button.
            // Only keep the selection while hovering its own reply action.
            .on_hover(move |inside, _, cx| {
                hover.update(cx, |view, cx| {
                    view.hovered_passage = if *inside {
                        view.messages
                            .iter()
                            .find(|item| item.message.id == id)
                            .and_then(|item| item.markdown.as_ref())
                            .map(|text| text.read(cx).selected_text())
                            .filter(|text| !text.trim().is_empty())
                            .map(|text| (id, text))
                    } else {
                        None
                    };
                });
            })
            .when(!self.has_newer, |row| {
                row.child(
                    Button::new(("quote-reply", id.0))
                        .debug_selector(move || format!("quote-reply-{}", id.0))
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(gpui_kit::assets::IconName::Quote))
                        .accessibility_label("Quote in draft")
                        .tooltip("Quote selection or full reply in draft")
                        .disabled(disabled)
                        .on_click(move |_, _, cx| {
                            view.update(cx, |view, cx| {
                                if let Some(passage) = view.reply_passage(id, cx) {
                                    cx.emit(ConversationViewEvent::QuoteReply(passage));
                                }
                            });
                        }),
                )
            })
            .child(
                Button::new(("ask-side", id.0))
                    .debug_selector(move || format!("ask-side-{}", id.0))
                    .ghost()
                    .xsmall()
                    .icon(Icon::new(
                        gpui_kit::assets::IconName::MessageCircleQuestionMark,
                    ))
                    .accessibility_label("Ask on the side")
                    .tooltip("Ask about the selection or reply in a side chat")
                    .on_click(move |_, _, cx| {
                        side.update(cx, |view, cx| {
                            if let Some(passage) = view.reply_passage(id, cx) {
                                cx.emit(ConversationViewEvent::AskOnSide(passage));
                            }
                        });
                    }),
            )
            .into_any_element()
    }
}
