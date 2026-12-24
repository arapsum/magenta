//! An excerpt is an explicit snapshot. It carries no project association, images,
//! provider credentials, tool traces or right to continue a source session.
use super::{
    render::{button, hint},
    *,
};
use crate::components::MessageMarkdown;
use gpui_kit::{ClipboardItem, component::Disableable as _};
use magenta_core::{ConversationTranscript, MessageRole, MessageStatus};

pub(super) const CHATS_HINT: &str = "Find a chat by title or message";

pub(super) struct Match {
    pub(super) id: ConversationId,
    title: String,
    snippet: String,
}

pub(super) struct Preview {
    text: String,
    markdown: MessageMarkdown,
    raw: bool,
    copied: bool,
}

fn clipped(value: &str, chars: usize) -> String {
    let value = value.trim();
    let Some((end, _)) = value.char_indices().nth(chars) else {
        return value.to_owned();
    };
    format!("{}…", &value[..end])
}

fn digest(transcript: &ConversationTranscript) -> Option<String> {
    let mut entries = transcript
        .messages
        .iter()
        .rev()
        .filter(|message| {
            message.status != MessageStatus::Streaming && !message.content.trim().is_empty()
        })
        .take(6)
        .map(|message| {
            let status = match message.status {
                MessageStatus::Stopped => " · stopped",
                MessageStatus::Failed => " · failed",
                _ => "",
            };
            let author = match message.role {
                MessageRole::User => "User",
                MessageRole::Assistant => "Assistant",
            };
            format!("**{author}{status}**\n\n{}", clipped(&message.content, 960))
        })
        .collect::<Vec<_>>();
    if entries.is_empty() {
        return None;
    }
    entries.reverse();
    let title = clipped(&transcript.title, 140).replace(['\n', '\r'], " ");
    Some(format!("From chat “{title}”\n\n{}", entries.join("\n\n")))
}

impl ActivityPanel {
    pub(super) fn load_chats(
        &mut self,
        debounce: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.error = None;
        self.chats.clear();
        let current = self.source_chat;
        let query = self.search.read(cx).value().trim().to_owned();
        let history = self.history.clone();
        self.task = Some(cx.spawn_in(window, async move |panel, window| {
            if debounce && !cfg!(test) {
                window
                    .background_executor()
                    .timer(Duration::from_millis(140))
                    .await;
            }
            let result = if query.is_empty() {
                history.summaries().await.map(|chats| {
                    chats
                        .into_iter()
                        .filter(|r| Some(r.id) != current)
                        .take(40)
                        .map(|chat| Match {
                            id: chat.id,
                            title: chat.title,
                            snippet: chat.preview,
                        })
                        .collect::<Vec<_>>()
                })
            } else {
                history.search(query, 41).await.map(|hits| {
                    hits.into_iter()
                        .filter(|r| Some(r.conversation_id) != current)
                        .take(40)
                        .map(|r| Match {
                            id: r.conversation_id,
                            title: r.title,
                            snippet: r.snippet,
                        })
                        .collect::<Vec<_>>()
                })
            };
            _ = panel.update_in(window, |panel, _, cx| {
                panel.task = None;
                match result {
                    Ok(chats) => panel.chats = chats,
                    Err(_) => {
                        panel.error =
                            Some("Couldn’t search saved chats. Try a different query.".into());
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn load_digest(
        &mut self,
        id: ConversationId,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.scope != Scope::Chats
            || self.task.is_some()
            || self.preview.is_some()
            || !self.chats.iter().any(|entry| entry.id == id)
        {
            return;
        }
        let history = self.history.clone();
        self.error = None;
        self.task = Some(cx.spawn_in(window, async move |panel, window| {
            let result = window
                .background_executor()
                .spawn(async move { history.transcript(id).await.map(|chat| digest(&chat)) })
                .await;
            _ = panel.update_in(window, |panel, window, cx| {
                panel.task = None;
                match result {
                    Ok(Some(text)) => panel.preview_text(text, window, cx),
                    Ok(None) => {
                        panel.error = Some("No saved text is available in this chat yet.".into());
                    }
                    Err(_) => {
                        panel.error =
                            Some("Couldn’t open this chat. Refresh the list and try again.".into());
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn preview_text(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.error = None;
        self.preview = Some(Preview {
            markdown: MessageMarkdown::new(&text, cx),
            text,
            raw: false,
            copied: false,
        });
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn show_chats(&self, cx: &Context<'_, Self>) -> AnyElement {
        let caption = "Preview up to six recent messages from another saved chat. Long messages are shortened.";
        let rows = self.chats.iter().enumerate().map(|(index, chat)| {
            let id = chat.id;
            let summary = v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .child(div().truncate().font_medium().child(chat.title.clone()))
                .child(hint(chat.snippet.clone(), cx).truncate());
            let open = Button::new(("reference-match", index))
                .ghost()
                .w_full()
                .h(px(60.))
                .flex_none()
                .debug_selector(move || format!("reference-match-{index}"))
                .accessibility_label(format!("Preview {}", chat.title))
                .child(summary)
                .on_click(cx.listener(move |panel, _, window, cx| {
                    panel.load_digest(id, window, cx);
                }));
            tabbable_button(open, true)
        });

        let list = v_flex()
            .id("activity-chats-list")
            .min_h_0()
            .flex_1()
            .px(px(10.))
            .pb(px(12.))
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .vertical_scrollbar(&self.scroll)
            .when(self.task.is_some(), |list| {
                list.child(hint("Opening saved chats…", cx).p(px(12.)))
            })
            .when(
                self.task.is_none() && self.chats.is_empty() && self.error.is_none(),
                |list| list.child(div().p(px(16.)).child("No matching chats.")),
            )
            .children(rows);

        v_flex()
            .min_h_0()
            .flex_1()
            .gap(px(8.))
            .child(
                h_flex()
                    .px(px(14.))
                    .pt(px(12.))
                    .flex_none()
                    .child(self.search_input(CHATS_HINT)),
            )
            .child(hint(caption, cx).px(px(18.)).flex_none())
            .child(list)
            .into_any_element()
    }

    fn preview_actions(&self, copied: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let caution = if self.can_quote {
            "Check for private details. Sending your draft shares the quoted source with the model."
        } else {
            "You can copy this text. To add a quote, reopen from an editable draft."
        };
        let copy = button("reference-copy", if copied { "Copied" } else { "Copy" })
            .outline()
            .on_click(cx.listener(|panel, _, _, cx| {
                if let Some(current) = panel.preview.as_mut() {
                    cx.write_to_clipboard(ClipboardItem::new_string(current.text.clone()));
                    current.copied = true;
                    cx.notify();
                }
            }));
        let quote = button("reference-quote", "Quote in draft")
            .primary()
            .disabled(!self.can_quote)
            .on_click(cx.listener(|panel, _, _, cx| {
                if panel.can_quote
                    && let Some(active) = &panel.preview
                {
                    cx.emit(Event::Quote(active.text.clone()));
                }
            }));
        v_flex()
            .border_t_1()
            .border_color(cx.theme().border)
            .p(px(12.))
            .gap(px(10.))
            .flex_none()
            .child(hint(caution, cx))
            .child(
                h_flex()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .child(tabbable_button(copy, true))
                    .child(tabbable_button(quote, self.can_quote)),
            )
    }

    pub(super) fn preview_view(&self, preview: &Preview, cx: &Context<'_, Self>) -> AnyElement {
        let back = button("reference-back", "Back")
            .ghost()
            .icon(Icon::new(Glyph::ArrowLeft))
            .on_click(cx.listener(|panel, _, window, cx| panel.back(window, cx)));
        let source = button(
            "reference-raw",
            if preview.raw {
                "Preview"
            } else {
                "Show source"
            },
        )
        .ghost()
        .on_click(cx.listener(|panel, _, _, cx| {
            if let Some(active) = panel.preview.as_mut() {
                active.raw = !active.raw;
                cx.notify();
            }
        }));
        let body = if preview.raw {
            div().child(preview.text.clone()).into_any_element()
        } else {
            preview.markdown.render(cx).into_any_element()
        };
        let header = h_flex()
            .flex_none()
            .items_center()
            .justify_between()
            .p(px(12.))
            .child(tabbable_button(back, true))
            .when_some(self.chunk_buttons(cx), gpui_kit::ParentElement::child)
            .child(tabbable_button(source, true));
        v_flex()
            .min_h_0()
            .flex_1()
            .child(header)
            .child(
                div()
                    .id(("reference-preview", self.reader.part_number()))
                    .debug_selector(|| "reference-preview".into())
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scrollbar()
                    .px(px(20.))
                    .pb(px(12.))
                    .child(body),
            )
            .child(self.preview_actions(preview.copied, cx))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use magenta_core::TranscriptMessage;
    #[test]
    fn excerpt_is_bounded_chronological_and_omits_live_and_empty_messages() {
        let transcript = ConversationTranscript {
            title: "History".into(),
            messages: (0..9)
                .map(|i| TranscriptMessage {
                    role: MessageRole::Assistant,
                    status: match i {
                        8 => MessageStatus::Streaming,
                        6 => MessageStatus::Failed,
                        _ => MessageStatus::Complete,
                    },
                    content: if i == 7 {
                        String::new()
                    } else {
                        format!("entry-{i} {}", "λ".repeat(1024))
                    },
                    image_count: 0,
                })
                .collect(),
        };
        let text = digest(&transcript).unwrap();
        assert!(!text.contains("entry-0"));
        assert!(text.contains("entry-1"));
        assert!(text.find("entry-2") < text.find("entry-6"));
        assert!(text.ends_with('…'));
        assert!(text.contains("failed"));
        assert!(!text.contains("entry-8"));
    }
}
