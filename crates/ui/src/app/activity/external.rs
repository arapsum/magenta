//! Browse one selected JSONL file, held only while the activity window is open.
use super::{
    render::{button, hint},
    *,
};
use gpui_kit::{PathPromptOptions, component::Disableable as _};
use magenta_application::session_reader::{LocalSession, SessionSource, read_session};
use magenta_core::MessageRole;

pub(super) const SESSION_HINT: &str = "Search this session";
const PAGE: usize = 24;
const EXCERPT: usize = 4096;

// Keep a character-safe offset so even a result buried in a very long
// message opens on the part containing the first match.
#[derive(Clone, Copy)]
struct Hit {
    index: usize,
    start: usize,
    part: usize,
}

fn hit(index: usize, text: &str, query: &str) -> Option<Hit> {
    if query.is_empty() {
        return Some(Hit {
            index,
            start: 0,
            part: 0,
        });
    }
    let offset = text.to_lowercase().find(query)?;
    let mut bytes = 0;
    for (n, (start, ch)) in text.char_indices().enumerate() {
        bytes += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
        if bytes > offset {
            return Some(Hit {
                index,
                start,
                part: n / EXCERPT,
            });
        }
    }
    None
}

#[derive(Default)]
pub(super) struct Reader {
    file: Option<Arc<LocalSession>>,
    hits: Vec<Hit>,
    start: usize,
    part: Option<(usize, usize, usize)>,
}

impl Reader {
    fn page(&self) -> &[Hit] {
        let end = self.start.saturating_add(PAGE).min(self.hits.len());
        self.hits.get(self.start..end).unwrap_or_default()
    }

    pub(super) fn part_number(&self) -> usize {
        self.part.map_or(0, |(_, part, _)| part)
    }

    pub(super) const fn close_preview(&mut self) {
        self.part = None;
    }
}

const fn author(role: MessageRole) -> &'static str {
    match role {
        MessageRole::User => "User",
        MessageRole::Assistant => "Assistant",
    }
}

const fn source(file: &LocalSession) -> &'static str {
    match file.source {
        SessionSource::ClaudeCode => "Claude Code",
        SessionSource::Codex => "Codex",
    }
}

impl ActivityPanel {
    pub(super) fn choose_session(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.scope != Scope::Session || self.task.is_some() || self.preview.is_some() {
            return;
        }
        self.error = None;
        let request = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Open a Claude Code or Codex JSONL session".into()),
        });
        self.task = Some(cx.spawn_in(window, async move |panel, window| {
            let result = match request.await {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        window
                            .background_executor()
                            .spawn(async move {
                                read_session(&path).map(Some).map_err(|e| e.to_string())
                            })
                            .await
                    } else {
                        Ok(None)
                    }
                }
                Ok(Err(_)) => Err("Couldn’t open the file picker. Try again.".to_owned()),
                _ => Ok(None),
            };
            _ = panel.update_in(window, |panel, window, cx| {
                panel.task = None;
                match result {
                    Ok(Some(file)) => {
                        panel.reader = Reader {
                            hits: (0..file.messages.len())
                                .map(|index| Hit {
                                    index,
                                    start: 0,
                                    part: 0,
                                })
                                .collect(),
                            file: Some(Arc::new(file)),
                            ..Reader::default()
                        };
                        panel
                            .search
                            .update(cx, |search, cx| search.set_value("", window, cx));
                        panel.search.focus_handle(cx).focus(window, cx);
                        panel.scroll.set_offset(gpui_kit::Point::default());
                    }
                    Ok(None) => {}
                    Err(message) => panel.error = Some(message),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn filter_session(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(file) = self.reader.file.clone() else {
            return;
        };
        let query = self.search.read(cx).value().trim().to_lowercase();
        self.reader.start = 0;
        self.reader.hits.clear();
        self.task = Some(cx.spawn_in(window, async move |panel, window| {
            if !cfg!(test) && !query.is_empty() {
                window
                    .background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
            }
            let hits = window
                .background_executor()
                .spawn(async move {
                    file.messages
                        .iter()
                        .enumerate()
                        .filter_map(|(index, msg)| hit(index, &msg.text, &query))
                        .collect::<Vec<_>>()
                })
                .await;
            _ = panel.update_in(window, |panel, _, cx| {
                panel.task = None;
                panel.reader.hits = hits;
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn preview_first_message(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(found) = self.reader.page().first().copied() {
            self.preview_message(found.index, found.part, window, cx);
        }
    }

    fn preview_message(
        &mut self,
        index: usize,
        part: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.scope != Scope::Session
            || self.task.is_some()
            || !self.reader.page().iter().any(|found| found.index == index)
        {
            return;
        }
        let Some(file) = self.reader.file.as_deref() else {
            return;
        };
        let Some(msg) = file.messages.get(index) else {
            return;
        };
        let text = msg
            .text
            .chars()
            .skip(part * EXCERPT)
            .take(EXCERPT)
            .collect::<String>();
        if text.is_empty() {
            return;
        }
        let parts = msg.text.chars().count().div_ceil(EXCERPT);
        self.reader.part = Some((index, part, parts));
        let label = if parts > 1 {
            format!(" · part {} of {parts}", part + 1)
        } else {
            String::new()
        };
        let body = format!(
            "From {} · {} · message {}{label}\n\n{text}",
            source(file),
            author(msg.role),
            index + 1
        );
        self.preview_text(body, window, cx);
    }

    pub(super) fn chunk_buttons(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let (index, part, count) = self.reader.part?;
        (count > 1).then(|| {
            h_flex()
                .gap(px(3.))
                .children(
                    [
                        (
                            "session-previous-part",
                            Glyph::ChevronLeft,
                            part.checked_sub(1),
                            "Previous part",
                        ),
                        (
                            "session-next-part",
                            Glyph::ChevronRight,
                            (part + 1 < count).then_some(part + 1),
                            "Next part",
                        ),
                    ]
                    .into_iter()
                    .map(|(id, icon, next, label)| {
                        tabbable_button(
                            Button::new(id)
                                .debug_selector(move || id.into())
                                .ghost()
                                .small()
                                .icon(Icon::new(icon))
                                .disabled(next.is_none())
                                .accessibility_label(label)
                                .tooltip(label)
                                .on_click(cx.listener(move |panel, _, window, cx| {
                                    if let Some(next) = next {
                                        panel.preview_message(index, next, window, cx);
                                    }
                                })),
                            next.is_some(),
                        )
                    }),
                )
                .into_any_element()
        })
    }
}

impl ActivityPanel {
    fn choose_button(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let enabled = self.task.is_none();
        let choose = button("session-choose", "Open JSONL…")
            .icon(IconName::FolderOpen)
            .disabled(!enabled)
            .on_click(cx.listener(|panel, _, window, cx| panel.choose_session(window, cx)));
        tabbable_button(
            if self.reader.file.is_some() {
                choose.outline()
            } else {
                choose.primary()
            },
            enabled,
        )
    }

    fn session_picker(&self, cx: &Context<'_, Self>) -> AnyElement {
        let caption = "Choose a Claude Code or Codex session up to 32 MiB. Only conversation text is shown. No tools run and nothing is sent.";
        v_flex()
            .min_h_0()
            .flex_1()
            .justify_center()
            .items_center()
            .gap(px(12.))
            .p(px(20.))
            .child(
                Icon::new(Glyph::FileText)
                    .size(px(28.))
                    .text_color(cx.theme().primary),
            )
            .child(div().font_medium().child("Read a local session"))
            .child(hint(caption, cx).max_w(px(320.)).text_center())
            .child(self.choose_button(cx))
            .when(self.task.is_some(), |panel| {
                panel.child(hint("Opening session…", cx))
            })
            .into_any_element()
    }

    pub(super) fn show_session(&self, cx: &Context<'_, Self>) -> AnyElement {
        let Some(file) = self.reader.file.as_deref() else {
            return self.session_picker(cx);
        };
        let skipped = if file.skipped == 0 {
            String::new()
        } else {
            format!(" · {} skipped", file.skipped)
        };
        v_flex()
            .min_h_0()
            .flex_1()
            .gap(px(9.))
            .child(
                h_flex()
                    .flex_none()
                    .px(px(14.))
                    .pt(px(12.))
                    .items_center()
                    .gap(px(8.))
                    .child(self.search_input(SESSION_HINT))
                    .child(self.choose_button(cx)),
            )
            .child(
                h_flex()
                    .px(px(16.))
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        hint(
                            format!(
                                "{} · {} messages{skipped}",
                                source(file),
                                file.messages.len()
                            ),
                            cx,
                        )
                        .flex_none(),
                    )
                    .child(hint(file.name.clone(), cx).truncate().min_w_0()),
            )
            .child(
                v_flex()
                    .id("session-results")
                    .min_h_0()
                    .flex_1()
                    .px(px(10.))
                    .pb(px(12.))
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .vertical_scrollbar(&self.scroll)
                    .when(self.task.is_some(), |list| {
                        list.child(hint("Reading session…", cx).p(px(12.)))
                    })
                    .when(self.task.is_none() && self.reader.hits.is_empty(), |list| {
                        list.child(div().p(px(16.)).child("No matching messages."))
                    })
                    .children(self.reader.page().iter().copied().map(|found| {
                        let index = found.index;
                        let message = &file.messages[index];
                        let start = found.start;
                        let excerpt = message.text[start..]
                            .chars()
                            .take(160)
                            .collect::<String>()
                            .replace(['\n', '\r', '\t'], " ");
                        let label = format!("{} · Message {}", author(message.role), index + 1);
                        tabbable_button(
                            Button::new(("session-result", index))
                                .ghost()
                                .w_full()
                                .h(px(60.))
                                .flex_none()
                                .debug_selector(move || format!("session-result-{index}"))
                                .accessibility_label(format!("Preview {label}"))
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .gap(px(4.))
                                        .child(div().truncate().font_medium().child(label))
                                        .child(hint(excerpt, cx).truncate()),
                                )
                                .on_click(cx.listener(move |panel, _, window, cx| {
                                    panel.preview_message(index, found.part, window, cx);
                                })),
                            true,
                        )
                    })),
            )
            .child(self.page_buttons(cx))
            .into_any_element()
    }

    fn page_buttons(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let start = self.reader.start;
        let count = self.reader.hits.len();
        let end = (start + PAGE).min(count);
        let label = if count == 0 {
            "0 matches".to_owned()
        } else {
            format!("{}–{end} of {count}", start + 1)
        };
        h_flex()
            .justify_between()
            .items_center()
            .flex_none()
            .p(px(12.))
            .border_t_1()
            .border_color(cx.theme().border)
            .child(hint(label, cx))
            .child(
                h_flex().gap(px(6.)).children(
                    [
                        ("session-previous", "Previous", start.checked_sub(PAGE)),
                        ("session-next", "Next", (end < count).then_some(end)),
                    ]
                    .into_iter()
                    .map(|(id, label, next)| {
                        let enabled = self.task.is_none() && next.is_some();
                        tabbable_button(
                            button(id, label)
                                .outline()
                                .disabled(!enabled)
                                .on_click(cx.listener(move |panel, _, _, cx| {
                                    if let Some(next) = next
                                        && next < panel.reader.hits.len()
                                        && panel.task.is_none()
                                    {
                                        panel.reader.start = next;
                                        panel.scroll.set_offset(gpui_kit::Point::default());
                                        cx.notify();
                                    }
                                })),
                            enabled,
                        )
                    }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_locates_the_correct_unicode_part_and_original_text() {
        let text = format!("İ{}Δelta", "文字".repeat(EXCERPT / 2));
        let found = hit(0, &text, "δelta").unwrap();
        assert_eq!(found.part, 1);
        assert_eq!(&text[found.start..], "Δelta");
        assert!(hit(0, &text, "other").is_none());
    }
}
