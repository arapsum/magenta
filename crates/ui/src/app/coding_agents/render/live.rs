use super::*;

impl Session {
    pub(super) fn render(
        &self,
        compact: bool,
        viewport: Size<Pixels>,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let mut body = v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(self.heading(cx));
        if let Some(message) = self.notice {
            body = body.child(
                hint(message, cx)
                    .id("agent-notice")
                    .role(Role::Status)
                    .px(px(12.))
                    .py(px(6.)),
            );
        }
        if let Some(review) = &self.review {
            return body
                .track_focus(&self.surface_focus)
                .child(review.render(cx))
                .into_any_element();
        }
        if self.terminal.is_some() {
            body = body.child(self.terminal_view(viewport, cx));
        } else {
            body = body.child(self.log.render(self, cx));
        }
        if self.confirm_end {
            body = body.child(
                h_flex()
                    .flex_wrap()
                    .flex_none()
                    .p(px(10.))
                    .gap(px(7.))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.))
                            .child("End the process? Changes on disk remain."),
                    )
                    .child(button(
                        "agent-keep",
                        "Keep running",
                        false,
                        true,
                        cx,
                        |main, _, cx| {
                            if let Some(s) = main.coding_agents.current() {
                                s.confirm_end = false;
                                cx.notify();
                            }
                        },
                    ))
                    .child(button(
                        "agent-end-now",
                        "End process",
                        true,
                        true,
                        cx,
                        MainView::end_agent,
                    )),
            );
        } else if let Some(d) = self.pending.first() {
            body = body.child(self.decision(d, cx));
        } else if self.terminal.is_none() && self.state != State::Exited {
            body = body.child(self.composer(compact, cx));
        }
        body.into_any_element()
    }

    fn heading(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let name = &self.launch.profile().name;
        let technology = self.launch.profile().transport.label();
        let folder = self.launch.folder().display().to_string();
        h_flex()
            .flex_none()
            .gap(px(6.))
            .px(px(12.))
            .py(px(8.))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .truncate()
                            .font_semibold()
                            .child(format!("{name} · {technology} {}", self.version)),
                    )
                    .child(hint(folder, cx).truncate()),
            )
            .child(
                hint(self.status(), cx)
                    .id("agent-status")
                    .role(Role::Status)
                    .when(!self.pending.is_empty(), |s| {
                        s.text_color(cx.theme().warning)
                    }),
            )
            .when(
                self.pending.is_empty() && !self.confirm_end && self.review.is_none(),
                |row| {
                    row.child(tabbable_button(
                        Button::new("agent-changes")
                            .small()
                            .ghost()
                            .icon(Icon::new(Glyph::GitCompare))
                            .debug_selector(|| "agent-changes".into())
                            .accessibility_label("Review Git changes")
                            .tooltip("Review Git changes in this folder")
                            .on_click(
                                cx.listener(|main, _, w, cx| main.read_agent_changes(None, w, cx)),
                            ),
                        true,
                    ))
                },
            )
            .when(self.review.is_none(), |row| {
                row.child(button(
                    "agent-end",
                    if self.state == State::Exited {
                        "Close"
                    } else {
                        "End"
                    },
                    false,
                    !self.confirm_end,
                    cx,
                    MainView::end_agent,
                ))
            })
            .into_any_element()
    }

    fn composer(&self, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let ready = self.state == State::Ready;
        let mut actions = h_flex().w_full().flex_none().gap(px(5.)).flex_wrap();
        for (i, c) in self
            .choices
            .iter()
            .enumerate()
            .filter(|(_, c)| !c.values.is_empty())
        {
            actions = actions.child(picker(i, c, self.id, ready, compact, cx));
        }
        actions = actions
            .child(div().flex_1())
            .when(ready && self.log.latest().is_some(), |row| {
                row.child(button(
                    "agent-handoff",
                    "Hand off…",
                    false,
                    true,
                    cx,
                    MainView::handoff_agent,
                ))
            });
        actions = if matches!(self.state, State::Working | State::Stopping) {
            actions.child(stop(self, cx))
        } else {
            actions.child(button(
                "agent-send",
                "Send",
                true,
                ready,
                cx,
                MainView::agent_submit,
            ))
        };
        v_flex()
            .flex_none()
            .p(px(10.))
            .gap(px(8.))
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div().debug_selector(|| "agent-draft".into()).child(
                    Textarea::new(&self.input)
                        .aria_label("Message the agent")
                        .w_full(),
                ),
            )
            .child(actions)
            .into_any_element()
    }

    fn decision(&self, d: &Decision, cx: &Context<'_, MainView>) -> AnyElement {
        let serial = d.serial;
        let submit = if d.question {
            button(
                "agent-reply",
                "Reply",
                true,
                true,
                cx,
                move |main, w, cx| {
                    let Some(s) = main.coding_agents.session() else {
                        return;
                    };
                    let text = s.answer.read(cx).value().to_string();
                    if !text.trim().is_empty() {
                        main.decide_agent(serial, Answer::Text(text), w, cx);
                    }
                },
            )
        } else {
            button(
                "agent-allow",
                "Allow once",
                true,
                true,
                cx,
                move |main, w, cx| main.decide_agent(serial, Answer::AllowOnce, w, cx),
            )
        };
        let text = if self.pending.len() > 1 {
            format!("{} · {} pending", d.title, self.pending.len())
        } else {
            d.title.clone()
        };
        v_flex()
            .flex_none()
            .gap(px(8.))
            .p(px(12.))
            .border_t_1()
            .border_color(cx.theme().warning.opacity(0.6))
            .bg(cx.theme().warning.opacity(0.04))
            .id("agent-decision")
            .track_focus(&self.surface_focus)
            .role(Role::Status)
            .child(div().font_semibold().truncate().child(text))
            .child(
                div()
                    .id(("agent-permission", serial))
                    .max_h(px(154.))
                    .min_w_0()
                    .overflow_y_scroll()
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .child(d.detail.clone()),
            )
            .when(d.question, |body| {
                body.child(
                    Textarea::new(&self.answer)
                        .w_full()
                        .aria_label("Answer agent question"),
                )
            })
            .child(
                h_flex()
                    .gap(px(5.))
                    .flex_wrap()
                    .child(stop(self, cx))
                    .child(div().flex_1())
                    .child(button(
                        "agent-decline",
                        "Decline",
                        false,
                        true,
                        cx,
                        move |main, w, cx| main.decide_agent(serial, Answer::Decline, w, cx),
                    ))
                    .child(submit),
            )
            .into_any_element()
    }
}

fn stop(session: &Session, cx: &Context<'_, MainView>) -> AnyElement {
    button(
        "agent-stop",
        "Stop",
        false,
        session.state == State::Working,
        cx,
        |main, _, cx| {
            if let Some(s) = main.coding_agents.current()
                && s.send(Command::Cancel)
            {
                s.state = State::Stopping;
            }
            cx.notify();
        },
    )
}

fn picker(
    index: usize,
    choice: &Choice,
    id: u64,
    ready: bool,
    compact: bool,
    cx: &Context<'_, MainView>,
) -> AnyElement {
    let selected = choice
        .values
        .iter()
        .find(|(v, _)| *v == choice.current)
        .map_or(&choice.current, |(_, name)| name);
    let label = format!("{} · {selected}", choice.label);
    let view = cx.entity();
    let choice = choice.clone();
    let selector = Button::new(("agent-setting", index))
        .small()
        .outline()
        .disabled(!ready)
        .max_w(px(if compact { 145. } else { 198. }))
        .tooltip(label.clone())
        .accessibility_label(label.clone())
        .child(div().min_w_0().truncate().child(label))
        .child(Icon::new(IconName::ChevronDown).xsmall())
        .dropdown_menu(move |mut menu, window, _| {
            menu = menu.scrollable(true);
            for (key, label) in &choice.values {
                let value = key.clone();
                let config = choice.key.clone();
                menu = menu.item(
                    PopupMenuItem::new(label.clone())
                        .checked(*key == choice.current)
                        .on_click(window.listener_for(&view, move |main, _, _, cx| {
                            if let Some(s) = main.coding_agents.current()
                                && s.id == id
                                && s.state == State::Ready
                            {
                                s.send(Command::Select {
                                    key: config.clone(),
                                    value: value.clone(),
                                });
                                cx.notify();
                            }
                        })),
                );
            }
            menu
        });
    selector.into_any_element()
}
