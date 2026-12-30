use super::*;

#[derive(Default)]
pub(super) struct Log {
    entries: Vec<Entry>,
    bytes: usize,
    clipped: bool,
    finished: bool,
}

enum Entry {
    Text {
        user: bool,
        text: String,
        body: MessageMarkdown,
    },
    Tool {
        id: String,
        title: String,
        state: String,
    },
}

impl Log {
    pub fn latest(&self) -> Option<&str> {
        self.entries.iter().rev().find_map(|e| match e {
            Entry::Text {
                user: false, text, ..
            } => Some(text.as_str()),
            _ => None,
        })
    }

    pub fn finish(&mut self, cx: &mut App) {
        if self.finished {
            return;
        }
        self.finished = true;
        if let Some(Entry::Text { text, body, .. }) = self.entries.last() {
            body.finish(text, cx);
        }
    }

    pub fn message(&mut self, user: bool, chunk: &str, cx: &mut App) {
        if self.finished
            || !matches!(self.entries.last(), Some(Entry::Text {user:u, ..}) if *u == user)
        {
            self.finish(cx);
            self.finished = false;
            self.entries.push(Entry::Text {
                user,
                text: String::new(),
                body: MessageMarkdown::new("", cx),
            });
        }
        if let Some(Entry::Text { text, body, .. }) = self.entries.last_mut() {
            let space = (256 * 1024usize).saturating_sub(text.len());
            let part = &chunk[..chunk.floor_char_boundary(space.min(chunk.len()))];
            self.clipped |= part.len() != chunk.len();
            text.push_str(part);
            self.bytes += part.len();
            body.append(part, cx);
        }
        self.trim();
    }

    fn trim(&mut self) {
        while self.entries.len() > 160 || self.bytes > 1024 * 1024 {
            if let Entry::Text { text, .. } = self.entries.remove(0) {
                self.bytes -= text.len();
            }
            self.clipped = true;
        }
    }

    pub fn tool(&mut self, id: String, title: &str, state: &str, cx: &mut App) {
        let id = if id.len() <= 512 { id } else { String::new() };
        let title: String = title.chars().take(500).collect();
        let state: String = state.chars().take(48).collect();
        if let Some(Entry::Tool {
            title: old,
            state: status,
            ..
        }) = self.entries.iter_mut().rev().find(
            |entry| matches!(entry, Entry::Tool { id:key, .. } if !id.is_empty() && key == &id),
        ) {
            if !title.is_empty() {
                *old = title;
            }
            if !state.is_empty() {
                *status = state;
            }
        } else {
            self.finish(cx);
            self.entries.push(Entry::Tool { id, title, state });
            self.trim();
        }
    }

    pub fn render(&self, s: &Session, window: &Window, cx: &Context<'_, MainView>) -> AnyElement {
        let muted = cx.theme().muted_foreground;
        let mut log = v_flex()
            .id(("cli-transcript", s.id))
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .track_scroll(&s.scroll)
            .p(px(16.))
            .gap(px(14.))
            .when(self.clipped, |log| {
                log.child(
                    div()
                        .text_color(muted)
                        .child("Some earlier output was trimmed."),
                )
            });
        if self.entries.is_empty() {
            log = log.child(div().text_color(muted).child(match s.state {
                State::Starting => "Connecting to the local agent…",
                State::Exited => "This session has ended.",
                _ => "Send a message to begin. Requests for permission appear here.",
            }));
        }
        for (index, entry) in self.entries.iter().enumerate() {
            match entry {
                Entry::Text { user, body, text } => {
                    let label = if *user {
                        "You".to_owned()
                    } else {
                        s.launch.profile().name.clone()
                    };
                    log = log.child(
                        v_flex()
                            .id(("agent-message", index))
                            .when(window.is_a11y_active(), |item| {
                                item.role(Role::Group)
                                    .aria_label(format!("{label}. {text}"))
                            })
                            .flex_none()
                            .min_w_0()
                            .gap(px(6.))
                            .child(
                                div()
                                    .font_semibold()
                                    .text_size(px(12.))
                                    .text_color(if *user { muted } else { cx.theme().magenta })
                                    .child(label),
                            )
                            .child(body.render(cx)),
                    );
                }
                Entry::Tool { title, state, .. } => {
                    let color = match state.as_str() {
                        "failed" => cx.theme().danger,
                        "completed" => cx.theme().success,
                        _ => muted,
                    };
                    let label = match state.as_str() {
                        "completed" => "Done".into(),
                        "in_progress" | "inProgress" => "Running".into(),
                        "failed" => "Failed".into(),
                        "pending" => "Pending".into(),
                        _ => state.replace('_', " "),
                    };
                    log = log.child(
                        h_flex()
                            .id(("agent-tool", index))
                            .when(window.is_a11y_active(), |item| {
                                item.role(Role::Group)
                                    .aria_label(format!("{label}. {title}"))
                            })
                            .items_start()
                            .gap(px(8.))
                            .min_w_0()
                            .flex_none()
                            .child(
                                div()
                                    .flex_none()
                                    .min_w(px(52.))
                                    .max_w(px(96.))
                                    .text_size(px(12.))
                                    .line_height(px(19.))
                                    .text_color(color)
                                    .child(label),
                            )
                            .child(
                                render::terminal_text(cx)
                                    .min_w_0()
                                    .flex_1()
                                    .child(title.clone()),
                            ),
                    );
                }
            }
        }
        log.into_any_element()
    }
}
