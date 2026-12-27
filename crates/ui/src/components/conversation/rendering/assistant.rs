use std::fmt::Write as _;

#[cfg(test)]
use chrono::Datelike as _;
use gpui_kit::component::accordion::Accordion;

use super::super::*;
use crate::components::visual;

impl ConversationView {
    #[allow(clippy::too_many_lines)]
    pub(super) fn render_assistant_message(
        &self,
        rendered: &RenderedMessage,
        cx: &App,
        view: &Entity<Self>,
    ) -> AnyElement {
        let message = &rendered.message;
        let Some(markdown) = rendered.markdown.as_ref() else {
            return div().into_any_element();
        };

        let style = conversation_text_style(cx);
        let copy = Clipboard::new(("copy-message", message.id.0))
            .value(message.content.clone())
            .tooltip("Copy response");
        let message_id = message.id;
        let code_id = message.id.0;
        let streaming = message.status == MessageStatus::Streaming;
        let superseded_failure = self.has_successful_retry(message_id);
        let show_message_actions = !self.reading_pane
            && !streaming
            && !superseded_failure
            && (message.status != MessageStatus::Failed || message.failure.is_none());
        let details_button = self
            .reply_details_button(rendered, view)
            .filter(|_| !self.reading_pane);
        let generation = self.origins.get(&message.id);
        let origin = generation.map_or_else(
            || "Assistant".to_owned(),
            |g| reply_origin(g, self.composer.read(cx).catalog()),
        );
        let bubble = visual::reply(("answer-body", message.id.0), &origin, cx)
            .debug_selector(|| "assistant-bubble".into())
            .when(
                streaming || message.content.len() > 100 || message.content.contains('\n'),
                gpui_kit::Styled::w_full,
            )
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        generation
                            .map_or_else(|| Icon::new(IconName::Bot), crate::components::model_icon)
                            .size(px(18.)),
                    )
                    .child(
                        div()
                            .id(("reply-origin", message.id.0))
                            .debug_selector(|| "reply-origin".into())
                            .min_w_0()
                            .truncate()
                            .text_size(px(15.))
                            .font_semibold()
                            .child(origin),
                    ),
            )
            .when(!message.content.is_empty(), |this| {
                this.child(
                    TextView::new(markdown)
                        .image_source(|_| crate::components::markdown::IMAGE_PLACEHOLDER.into())
                        .selectable(true)
                        .selection_format(gpui_kit::component::text::SelectionFormat::Source)
                        .plugin(MarkdownMathPlugin::new(self.math_cache.clone()))
                        .plugin(rendered.outline.clone())
                        .plugin(PremiumStepHeadingPlugin)
                        .plugin(MarkdownInlineCodePlugin)
                        .plugin(PremiumOrderedListPlugin::new(self.math_cache.clone()))
                        .plugin(PremiumCodeBlockPlugin::new(view, message_id))
                        .style(style)
                        .blockquote_style(visual::quote_style(cx))
                        .w_full()
                        .font_family(crate::settings::reading_font(cx))
                        .text_size(visual::body_size(cx))
                        .line_height(visual::body_leading(cx))
                        .map(|text| {
                            if message.status == MessageStatus::Complete {
                                text.table_actions(move |table, window, cx| {
                                    super::charts::table_chart(table, message_id, window, cx)
                                })
                            } else {
                                text
                            }
                        })
                        .code_block_actions(move |code_block, _window, _cx| {
                            let code_id = code_block
                                .span
                                .map_or(code_id, |span| code_id.wrapping_add(span.start as u64));
                            Clipboard::new(("copy-code", code_id))
                                .value(code_block.code())
                                .tooltip("Copy code")
                        }),
                )
            })
            .when_some(
                self.context_change
                    .as_ref()
                    .filter(|(id, ..)| *id == message.id),
                |v, (_, path, line)| {
                    let target = path.clone();
                    let line = *line;
                    let chat = view.downgrade();
                    let label = line.map_or_else(|| path.clone(), |n| format!("{path}:{n}"));
                    v.child(visual::tabbable_button(
                        Button::new(("review-source", message_id.0))
                            .ghost()
                            .self_start()
                            .debug_selector(|| "review-source".into())
                            .icon(Icon::new(gpui_kit::assets::IconName::FileText))
                            .label(label)
                            .text_color(cx.theme().magenta)
                            .on_click(move |_, _, cx| {
                                _ = chat.update(cx, |_, cx| {
                                    let event = line.map_or_else(
                                        || {
                                            ConversationViewEvent::PreviewWorkspaceChange(
                                                message_id,
                                                target.clone(),
                                            )
                                        },
                                        |n| {
                                            ConversationViewEvent::RevealChange(
                                                message_id,
                                                target.clone(),
                                                n,
                                            )
                                        },
                                    );
                                    cx.emit(event);
                                });
                            }),
                        true,
                    ))
                },
            );
        v_flex()
            .w_full()
            .gap(px(6.))
            .when_some(
                Self::render_context_notice(rendered),
                gpui_kit::ParentElement::child,
            )
            .when(self.show_activity(message), |this| {
                this.child(self.render_assistant_trace(message, cx, view))
            })
            .when(!self.reading_pane, |this| {
                this.when_some(
                    self.render_agent_approval(message.id, cx, view),
                    gpui_kit::ParentElement::child,
                )
                .when_some(
                    self.render_agent_question(message.id, cx, view),
                    gpui_kit::ParentElement::child,
                )
                .when(
                    !self
                        .context_change
                        .as_ref()
                        .is_some_and(|(id, ..)| *id == message.id),
                    |v| v.children(self.render_workspace_review(message.id, cx, view)),
                )
                .when_some(
                    message
                        .failure
                        .as_ref()
                        .filter(|_| !superseded_failure)
                        .map(|failure| Self::render_generation_failure(message, failure, cx, view)),
                    gpui_kit::ParentElement::child,
                )
            })
            .when(
                self.reading_pane && message.status == MessageStatus::Failed,
                |this| {
                    this.child(
                        div()
                            .text_size(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .child("Response failed. Focus this pane to review."),
                    )
                },
            )
            .when(
                !self.reading_pane
                    && message.status == MessageStatus::Failed
                    && message.failure.is_none()
                    && !superseded_failure,
                |this| {
                    this.child(
                        div()
                            .text_size(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .child("The response could not be generated. Try again."),
                    )
                },
            )
            .when(!message.content.is_empty() || streaming, |column| {
                column.child(bubble)
            })
            .when(show_message_actions || details_button.is_some(), |this| {
                this.child(
                    h_flex()
                        .h(px(25.))
                        .items_center()
                        .when(show_message_actions, |row| {
                            row.child(Self::reply_menu(rendered, view))
                        })
                        .child(super::TurnTools {
                            message: message_id.0,
                            controls: h_flex()
                                .h(px(26.))
                                .items_center()
                                .text_color(cx.theme().muted_foreground)
                                .gap(visual::CONTROL_GAP)
                                .when(show_message_actions, |row| {
                                    row.child(copy)
                                        .when(
                                            message.status == MessageStatus::Complete
                                                && !message.content.trim().is_empty(),
                                            |row| {
                                                row.child(
                                                    self.passage_actions(message_id, view, cx),
                                                )
                                            },
                                        )
                                        .children(self.bookmark_action(rendered, view))
                                })
                                .children(details_button)
                                .into_any_element(),
                        }),
                )
            })
            .when(
                self.reading_pane && !streaming && !message.content.is_empty(),
                |column| {
                    column.child(
                        Clipboard::new(("copy-pane-reply", message_id.0))
                            .value(message.content.clone())
                            .tooltip("Copy response"),
                    )
                },
            )
            .when(!self.reading_pane, |column| {
                column.children(self.reply_details_panel(rendered, cx))
            })
            .into_any_element()
    }

    fn has_successful_retry(&self, message_id: MessageId) -> bool {
        let Some(index) = self
            .messages
            .iter()
            .position(|candidate| candidate.message.id == message_id)
        else {
            return false;
        };

        self.messages[index + 1..]
            .iter()
            .take_while(|candidate| candidate.message.role != MessageRole::User)
            .any(|candidate| {
                candidate.message.role == MessageRole::Assistant
                    && candidate.message.status == MessageStatus::Complete
            })
    }

    #[allow(clippy::too_many_lines)]
    fn render_generation_failure(
        message: &Message,
        failure: &magenta_core::MessageFailure,
        cx: &App,
        view: &Entity<Self>,
    ) -> AnyElement {
        let has_side_effects = message.assistant_trace.entries.iter().any(|entry| {
            entry.kind == AssistantTraceKind::Tool
                && matches!(
                    entry.tool_name.as_deref(),
                    Some("create_file" | "apply_patch" | "run_command")
                )
        });
        let (title, explanation, primary_label, secondary_label) = match failure.category {
            magenta_core::MessageFailureCategory::Authentication => (
                "Sign in required",
                "Reconnect the provider account before trying this response again.",
                "Open provider settings",
                None,
            ),
            magenta_core::MessageFailureCategory::Permission => (
                "Model access unavailable",
                "This account cannot use the selected model. Choose another model to continue.",
                "Choose another model",
                None,
            ),
            magenta_core::MessageFailureCategory::RateLimit => (
                "Rate limit reached",
                "The provider temporarily limited this request. Try again in a moment.",
                "Retry",
                None,
            ),
            magenta_core::MessageFailureCategory::Connection => (
                "Connection interrupted",
                "The provider connection was interrupted before the response finished.",
                "Retry",
                None,
            ),
            magenta_core::MessageFailureCategory::Service => (
                "Provider unavailable",
                "The selected provider is having trouble. Try the response again.",
                "Retry",
                None,
            ),
            magenta_core::MessageFailureCategory::InvalidRequest => (
                "Request needs adjustment",
                "Change the request, then try again.",
                "Edit request",
                None,
            ),
            magenta_core::MessageFailureCategory::Context => (
                "Context limit reached",
                "This request is larger than the selected model can accept. Remove some context, then try again.",
                "Edit request",
                None,
            ),
            magenta_core::MessageFailureCategory::AgentLimit
            | magenta_core::MessageFailureCategory::RepeatedToolCalls => (
                if failure.category == magenta_core::MessageFailureCategory::AgentLimit {
                    "Out of limits"
                } else {
                    "Agent stopped safely"
                },
                if failure.category == magenta_core::MessageFailureCategory::AgentLimit {
                    "The workspace agent reached its safety ceiling before finishing. Continue from the completed work."
                } else {
                    "The workspace agent repeated actions without making progress. Continue from the completed work."
                },
                if has_side_effects {
                    "Prepare continuation"
                } else {
                    "Retry"
                },
                None,
            ),
            magenta_core::MessageFailureCategory::IncompleteResponse => (
                "Response incomplete",
                "The provider ended the response before it was complete.",
                "Retry",
                None,
            ),
            magenta_core::MessageFailureCategory::Unknown => (
                "Response could not be generated",
                "The selected model could not finish this response. Try again or choose another model.",
                "Retry",
                Some("Choose another model"),
            ),
        };
        let message_id = message.id;
        let primary_view = view.clone();
        let primary_event = match failure.category {
            magenta_core::MessageFailureCategory::Authentication => {
                ConversationViewEvent::OpenProviderSettings
            }
            magenta_core::MessageFailureCategory::Permission => {
                ConversationViewEvent::ChooseModelForRetry(message_id)
            }
            magenta_core::MessageFailureCategory::InvalidRequest
            | magenta_core::MessageFailureCategory::Context => ConversationViewEvent::FocusComposer,
            magenta_core::MessageFailureCategory::AgentLimit
            | magenta_core::MessageFailureCategory::RepeatedToolCalls
                if has_side_effects =>
            {
                ConversationViewEvent::PrepareContinue(message_id)
            }
            _ => ConversationViewEvent::Retry(message_id),
        };
        let mut technical = format!(
            "Reference: {}\nProvider: {}",
            failure.reference_code, failure.provider.0
        );
        if let Some(detail) = failure.detail {
            match detail {
                magenta_core::MessageFailureDetail::HttpStatus { status } => {
                    let _ = write!(technical, "\nHTTP status: {status}");
                }
                magenta_core::MessageFailureDetail::AgentLimits {
                    observed_rounds,
                    permitted_rounds,
                    observed_tool_calls,
                    permitted_tool_calls,
                } => {
                    let _ = write!(
                        technical,
                        "\nRounds: {observed_rounds}/{permitted_rounds}\nTool calls: {observed_tool_calls}/{permitted_tool_calls}"
                    );
                }
            }
        }
        let copy = Clipboard::new(("copy-failure-diagnostics", message_id.0))
            .value(technical.clone())
            .tooltip("Copy diagnostics");
        let mut details = Accordion::new(("generation-failure-details", message_id.0))
            .multiple(false)
            .bordered(false)
            .small()
            .bg(cx.theme().transparent);
        details = details.item(|item| {
            item.open(false)
                .bg(cx.theme().transparent)
                .title(
                    div()
                        .debug_selector(|| "generation-failure-details-trigger".into())
                        .text_size(px(12.))
                        .font_normal()
                        .text_color(cx.theme().muted_foreground)
                        .child("Technical details"),
                )
                .hover(|this| this.bg(cx.theme().accent.opacity(0.18)))
                .child(
                    h_flex()
                        .w_full()
                        .items_start()
                        .justify_between()
                        .gap(px(8.))
                        .p(px(8.))
                        .rounded(px(8.))
                        .bg(cx.theme().background.opacity(0.42))
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(11.))
                        .text_color(cx.theme().muted_foreground)
                        .child(div().flex_1().min_w_0().child(technical))
                        .child(copy),
                )
        });
        let primary_action = Button::new(("generation-failure-primary", message_id.0))
            .secondary()
            .small()
            .label(primary_label)
            .accessibility_id(format!("generation-failure-primary-{}", message_id.0))
            .on_click(move |_, _, cx| {
                primary_view.update(cx, |_, cx| cx.emit(primary_event.clone()));
            });
        v_flex()
            .debug_selector(|| "generation-failure".into())
            .w_full()
            .gap(px(9.))
            .p(px(12.))
            .rounded(px(14.))
            .border_1()
            .border_color(cx.theme().border.opacity(0.72))
            .bg(crate::components::visual::surface(
                crate::components::visual::SurfaceLevel::Raised,
                cx,
            ))
            .child(
                h_flex()
                    .w_full()
                    .items_start()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(28.))
                            .rounded(px(8.))
                            .bg(cx.theme().danger.opacity(0.1))
                            .child(
                                Icon::new(IconName::TriangleAlert)
                                    .xsmall()
                                    .text_color(cx.theme().danger),
                            ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(3.))
                            .child(
                                div()
                                    .debug_selector(|| "generation-failure-title".into())
                                    .text_size(px(14.))
                                    .font_medium()
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(19.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(explanation),
                            ),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .items_center()
                            .gap(px(4.))
                            .child(primary_action)
                            .when_some(secondary_label, |this, label| {
                                let secondary_view = view.clone();
                                this.child(
                                    Button::new(("generation-failure-secondary", message_id.0))
                                        .ghost()
                                        .small()
                                        .label(label)
                                        .on_click(move |_, _, cx| {
                                            secondary_view.update(cx, |view, cx| {
                                                view.request_choose_model(message_id, cx);
                                            });
                                        }),
                                )
                            }),
                    ),
            )
            .when(!message.content.is_empty(), |this| {
                this.child(
                    div()
                        .pl(px(38.))
                        .text_size(px(11.))
                        .text_color(cx.theme().muted_foreground)
                        .child("Partial response preserved below"),
                )
            })
            .child(div().w_full().pl(px(36.)).child(details))
            .into_any_element()
    }

    fn render_context_notice(rendered: &RenderedMessage) -> Option<AnyElement> {
        (rendered.omitted_context_messages > 0).then(|| {
            Button::new(("context-trimmed", rendered.message.id.0))
                .ghost()
                .xsmall()
                .label(format!(
                    "Context trimmed · {} earlier messages omitted",
                    rendered.omitted_context_messages
                ))
                .tooltip(
                    "The model received the newest complete turns that fit its context window.",
                )
                .into_any_element()
        })
    }
}

#[cfg(test)]
fn relative_message_timestamp(timestamp: magenta_core::Timestamp) -> String {
    let Some(created_at) = chrono::DateTime::from_timestamp_millis(timestamp.0)
        .map(|time| time.with_timezone(&chrono::Local))
    else {
        return String::new();
    };
    let now = chrono::Local::now();
    let elapsed = now.signed_duration_since(created_at);
    let minutes = elapsed.num_minutes().max(0);
    match minutes {
        0 => "now".to_owned(),
        1..=59 => format!("{minutes}m ago"),
        60..=1_439 => format!("{}h ago", minutes / 60),
        1_440..=10_079 => format!("{}d ago", minutes / 1_440),
        _ if created_at.year() == now.year() => created_at.format("%-d %b").to_string(),
        _ => created_at.format("%-d %b %Y").to_string(),
    }
}

fn reply_origin(
    generation: &GenerationConfig,
    catalog: &[magenta_core::ModelDescriptor],
) -> String {
    let name = crate::components::model_label(generation, catalog);
    if generation.effort == magenta_core::EffortLevel::None {
        name
    } else {
        format!("{name} · {}", generation.effort.label())
    }
}

#[cfg(test)]
#[path = "../../../../test/components/conversation/rendering/assistant.rs"]
mod timestamp_tests;
