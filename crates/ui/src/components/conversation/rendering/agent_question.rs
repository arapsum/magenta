use super::super::*;

impl ConversationView {
    pub(super) fn agent_question(&self, message: MessageId) -> Option<&AgentOwnerQuestion> {
        self.generation_progress
            .as_ref()
            .filter(|progress| progress.message_id == message)?
            .owner_question
            .as_ref()
    }

    pub(super) fn render_agent_question(
        &self,
        message: MessageId,
        cx: &App,
        view: &Entity<Self>,
    ) -> Option<AnyElement> {
        let question = self.agent_question(message)?;
        let view = view.clone();
        Some(
            v_flex()
                .id(("agent-owner-question", message.0))
                .debug_selector(|| "agent-owner-question".into())
                .w_full()
                .gap(px(9.))
                .p(px(12.))
                .rounded(cx.theme().radius_lg)
                .border_1()
                .border_color(cx.theme().warning.opacity(0.55))
                .bg(cx.theme().warning.opacity(0.06))
                .child(
                    div()
                        .min_w_0()
                        .line_clamp(3)
                        .text_size(px(14.))
                        .child(question.prompt.clone()),
                )
                .child(
                    h_flex().child(
                        Button::new(("open-agent-owner-question", message.0))
                            .debug_selector(|| "open-agent-owner-question".into())
                            .outline()
                            .small()
                            .tab_stop(true)
                            .label("Answer in Review inbox")
                            .on_click(move |_, _, cx| {
                                view.update(cx, |_, cx| {
                                    cx.emit(ConversationViewEvent::OpenAgentQuestion(message));
                                });
                            }),
                    ),
                )
                .into_any_element(),
        )
    }
}
