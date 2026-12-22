use gpui_kit::component::Selectable as _;
use magenta_core::{FinishReason, TokenUsage};

use super::super::*;

struct ReplyDetails<'a> {
    model: &'a str,
    provider: &'a str,
    effort: &'a str,
    stop_reason: &'a str,
    usage: Option<TokenUsage>,
}

impl ConversationView {
    pub(super) fn reply_details_button(
        &self,
        rendered: &RenderedMessage,
        view: &Entity<Self>,
    ) -> Option<AnyElement> {
        rendered.sequence?;
        if rendered.message.status == MessageStatus::Streaming {
            return None;
        }
        let id = rendered.message.id;
        let open = self.open_reply_details == Some(id);
        let view = view.clone();
        let button = Button::new(("reply-details-toggle", id.0))
            .debug_selector(|| "reply-details-toggle".into())
            .accessibility_id(format!("reply-details-toggle-{}", id.0))
            .accessibility_label("Reply details")
            .toggled(open)
            .ghost()
            .small()
            .selected(open)
            .icon(IconName::Info)
            .tooltip(if open {
                "Hide reply details"
            } else {
                "Show reply details"
            })
            .on_click(move |_, _, cx| {
                view.update(cx, |view, cx| view.toggle_reply_details(id, cx));
            });
        Some(crate::components::tabbable_button(button, true).into_any_element())
    }

    fn toggle_reply_details(&mut self, id: MessageId, cx: &mut Context<'_, Self>) {
        let previous = self.open_reply_details;
        self.open_reply_details = (previous != Some(id)).then_some(id);
        for (index, item) in self.messages.iter().enumerate() {
            if item.message.id == id || previous == Some(item.message.id) {
                self.list_state.remeasure_items(index..index + 1);
            }
        }
        cx.notify();
    }

    pub(super) fn reply_details_panel(
        &self,
        rendered: &RenderedMessage,
        cx: &App,
    ) -> Option<AnyElement> {
        if self.open_reply_details != Some(rendered.message.id)
            || rendered.message.status == MessageStatus::Streaming
        {
            return None;
        }
        let details = self.reply_details(rendered);
        Some(
            v_flex()
                .id(("reply-details", rendered.message.id.0))
                .debug_selector(|| "reply-details".into())
                .role(Role::Group)
                .aria_label("Reply details")
                .w_full()
                .max_w(px(480.))
                .gap(px(4.))
                .rounded(px(8.))
                .border_1()
                .border_color(cx.theme().border)
                .bg(crate::components::visual::surface(
                    crate::components::visual::SurfaceLevel::Raised,
                    cx,
                ))
                .px(px(12.))
                .py(px(8.))
                .text_size(px(12.))
                .child(detail_row("Model", details.model, cx))
                .child(detail_row("Effort", details.effort, cx))
                .child(detail_row("Provider", details.provider, cx))
                .child(detail_row("Stop reason", details.stop_reason, cx))
                .when_some(details.usage, |panel, usage| {
                    panel
                        .child(detail_row("Input tokens", usage.input_tokens.to_string(), cx))
                        .child(detail_row("Output tokens", usage.output_tokens.to_string(), cx))
                })
                .child(
                    div()
                        .id("reply-usage-note")
                        .debug_selector(move || {
                            if details.usage.is_some() {
                                "reply-usage-available"
                            } else {
                                "reply-usage-unavailable"
                            }
                            .into()
                        })
                        .pt(px(3.))
                        .text_size(px(11.))
                        .text_color(cx.theme().muted_foreground)
                        .child(if details.usage.is_some() {
                            "Provider-reported counts cover the final request. Earlier requests in a project run are excluded."
                        } else {
                            "No provider token counts were saved for this reply."
                        }),
                )
                .into_any_element(),
        )
    }

    fn reply_details<'a>(&'a self, rendered: &'a RenderedMessage) -> ReplyDetails<'a> {
        let generation = self.origins.get(&rendered.message.id);
        let outcome = rendered.message.generation_outcome.as_ref();
        ReplyDetails {
            model: generation.map_or("Unavailable", |generation| generation.model.0.as_str()),
            effort: generation.map_or("Unavailable", |generation| generation.effort.label()),
            provider: generation.map_or("Unavailable", |generation| generation.provider.0.as_str()),
            stop_reason: outcome.map_or("Unavailable", |outcome| match &outcome.finish_reason {
                FinishReason::Stop => "Completed",
                FinishReason::Length => "Length limit",
                FinishReason::ContentFilter => "Content filter",
                FinishReason::ToolUse => "Tool request",
                FinishReason::Other(reason) if !reason.trim().is_empty() => reason,
                FinishReason::Other(_) => "Unavailable",
            }),
            usage: outcome.and_then(|outcome| outcome.usage),
        }
    }
}

fn detail_row(
    label: &'static str,
    value: impl Into<gpui_kit::SharedString>,
    cx: &App,
) -> AnyElement {
    h_flex()
        .items_start()
        .gap(px(8.))
        .child(
            div()
                .w(px(82.))
                .flex_none()
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(div().min_w_0().flex_1().child(value.into()))
        .into_any_element()
}

#[cfg(test)]
#[path = "../../../../test/components/conversation/rendering/reply_details.rs"]
mod tests;
