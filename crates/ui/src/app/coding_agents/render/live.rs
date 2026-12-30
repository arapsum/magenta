use super::*;
use gpui_kit::base::ElementExt as _;

impl Session {
    pub(super) fn render(
        &self,
        compact: bool,
        window: &Window,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let mode_switch = self.terminal.is_some()
            && self.review.is_none()
            && self.state != State::Exited
            && !self.confirm_end;
        let mut body = v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(self.heading(mode_switch && !compact, cx));
        if let Some(message) = self.notice {
            body = body.child(
                hint(message, cx)
                    .id("agent-notice")
                    .role(Role::Status)
                    .aria_label(message)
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
            if mode_switch && compact {
                body = body.child(self.view_switch(true, cx));
            }
            body = body.child(if self.chat_view() {
                self.terminal_chat(cx)
            } else {
                self.terminal_view(window, cx)
            });
        } else {
            body = body.child(self.log.render(self, window, cx));
        }
        if self.confirm_end {
            body = body.child(self.end_confirmation(cx));
        } else if let Some(d) = self.pending.first() {
            body = body.child(self.decision(d, window.viewport_size().height, cx));
        } else if self.terminal.is_none() || self.chat_view() {
            if self.state != State::Exited {
                body = body.child(self.composer(compact, cx));
            } else if !self.input.read(cx).value().is_empty() {
                body = body.child(
                    h_flex()
                        .flex_none()
                        .px(px(12.))
                        .py(px(8.))
                        .gap(px(8.))
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .child(hint("Unsent message", cx).flex_1())
                        .child(self.copy_draft()),
                );
            }
        }
        body.into_any_element()
    }

    fn end_confirmation(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let id = self.id;
        let exited = self.state == State::Exited;
        let label = if exited { "Keep draft" } else { "Keep running" };
        let keep = Button::new("agent-keep")
            .small()
            .label(label)
            .accessibility_label(label)
            .accessibility_id("agent-keep")
            .debug_selector(|| "agent-keep".into())
            .when(exited, Button::primary)
            .when(!exited, Button::outline)
            .on_click(cx.listener(move |main, _, window, cx| {
                if let Some(s) = main.coding_agents.current()
                    && s.id == id
                    && s.confirm_end
                {
                    s.confirm_end = false;
                    s.focus(window, cx);
                    cx.notify();
                }
            }));
        let discard = button(
            "agent-end-now",
            if exited {
                "Discard draft"
            } else {
                "End process"
            },
            !exited,
            true,
            cx,
            move |main, window, cx| main.end_agent(id, true, window, cx),
        );
        h_flex()
            .flex_wrap()
            .flex_none()
            .p(px(10.))
            .gap(px(7.))
            .child(div().flex_1().min_w(px(180.)).child(if exited {
                "Discard the unsent draft?"
            } else {
                "End the process? Changes on disk remain."
            }))
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(7.))
                    .child(
                        tabbable_button(keep, true)
                            .raised(exited)
                            .with_focus(Some(&self.keep_focus)),
                    )
                    .child(discard),
            )
            .into_any_element()
    }

    fn heading(&self, switch: bool, cx: &Context<'_, MainView>) -> AnyElement {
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
                    .child(
                        hint(folder.clone(), cx)
                            .font_family(cx.theme().mono_font_family.clone())
                            .id("agent-folder-path")
                            .role(Role::Group)
                            .aria_label(folder)
                            .truncate()
                            .text_ellipsis_start(),
                    ),
            )
            .when(switch, |row| row.child(self.view_switch(false, cx)))
            .child(
                hint(self.status(), cx)
                    .id("agent-status")
                    .role(Role::Status)
                    .aria_label(self.status())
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
                let label = if self.state == State::Exited {
                    "Close"
                } else {
                    "End"
                };
                let id = self.id;
                let end = Button::new("agent-end")
                    .small()
                    .outline()
                    .label(label)
                    .accessibility_label(label)
                    .accessibility_id("agent-end")
                    .debug_selector(|| "agent-end".into())
                    .disabled(self.confirm_end)
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.end_agent(id, false, window, cx);
                    }));
                row.child(tabbable_button(end, !self.confirm_end).with_focus(Some(&self.end_focus)))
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
                if self.chat_view() {
                    "Send to terminal"
                } else {
                    "Send"
                },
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
            .when(self.chat_view(), |v| {
                v.child(hint("Sends text and Enter to the running process.", cx))
            })
            .child(actions)
            .into_any_element()
    }
}

impl MainView {
    // Capture input paging before the text area consumes it. Leave normal
    // editing alone when the decision details already fit.
    fn page_agent_detail(&self, target: (u64, u64), direction: f32, cx: &mut Context<'_, Self>) {
        let Some(session) = self.coding_agents.session() else {
            return;
        };
        let scroll = &session.decision_scroll;
        if scroll.max_offset().y == px(0.)
            || session
                .pending
                .first()
                .is_none_or(|d| (session.id, d.serial) != target)
        {
            return;
        }
        let delta = (scroll.bounds().size.height - px(19.)).max(px(19.)) * direction;
        let mut offset = scroll.offset();
        offset.y = (offset.y + delta).clamp(-scroll.max_offset().y, px(0.));
        scroll.set_offset(offset);
        cx.stop_propagation();
        cx.notify();
    }
}

impl Session {
    fn decision(&self, d: &Decision, height: Pixels, cx: &Context<'_, MainView>) -> AnyElement {
        let (id, serial) = (self.id, d.serial);
        // Reserve space for both headers, session tabs, actions and validation.
        let reserve = if d.question { 392. } else { 300. };
        let detail_height = (height - px(reserve)).clamp(px(38.), px(154.));
        let scroll = self.decision_scroll.clone();
        let overflow = scroll.max_offset().y > px(0.);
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
            .id(("agent-decision", id))
            .track_focus(&self.surface_focus)
            .role(Role::Status)
            .aria_label(format!(
                "{text} · {} · {}",
                self.launch.folder().display(),
                d.detail
            ))
            .key_context("AgentDecision")
            .capture_action(cx.listener(
                move |main, _: &gpui_kit::component::input::MovePageUp, _, cx| {
                    main.page_agent_detail((id, serial), 1., cx);
                },
            ))
            .capture_action(cx.listener(
                move |main, _: &gpui_kit::component::input::MovePageDown, _, cx| {
                    main.page_agent_detail((id, serial), -1., cx);
                },
            ))
            .child(
                h_flex()
                    .gap(px(6.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .font_semibold()
                            .truncate()
                            .child(text),
                    )
                    .when(overflow, |row| row.child(hint("PgUp / PgDn", cx))),
            )
            .child(
                div()
                    .relative()
                    .min_w_0()
                    .child(
                        div()
                            .id(("agent-permission", serial))
                            .max_h(detail_height)
                            .track_scroll(&self.decision_scroll)
                            .overflow_y_scroll()
                            .pr(px(10.))
                            .text_size(px(13.))
                            .line_height(px(19.))
                            .when(!d.question, |v| {
                                v.font_family(cx.theme().mono_font_family.clone())
                            })
                            .child(d.detail.clone()),
                    )
                    .vertical_scrollbar(&self.decision_scroll),
            )
            .on_prepaint(move |_, window, _| {
                if overflow != (scroll.max_offset().y > px(0.)) {
                    window.request_animation_frame();
                }
            })
            .when(d.question, |body| {
                body.child(
                    Textarea::new(&self.answer)
                        .w_full()
                        .aria_label("Answer agent question"),
                )
            })
            .when(self.invalid_choice, |body| {
                let message = match d.choices.as_slice() {
                    [a, b] if a.len() + b.len() <= 22 && !a.contains('\n') && !b.contains('\n') => {
                        format!("Enter {a} or {b}.")
                    }
                    _ => "Enter one of the listed choices.".to_owned(),
                };
                body.child(
                    hint(message.clone(), cx)
                        .id("agent-answer-error")
                        .debug_selector(|| "agent-answer-error".into())
                        .role(Role::Alert)
                        .aria_label(message)
                        .text_color(cx.theme().warning),
                )
            })
            .child(self.decision_actions(d, cx))
            .into_any_element()
    }

    fn decision_actions(&self, d: &Decision, cx: &Context<'_, MainView>) -> AnyElement {
        let target = (self.id, d.serial);
        let submit = if d.question {
            button(
                "agent-reply",
                "Reply",
                true,
                true,
                cx,
                move |main, w, cx| {
                    let Some(s) = main.coding_agents.session().filter(|s| {
                        s.id == target.0 && s.pending.first().is_some_and(|d| d.serial == target.1)
                    }) else {
                        return;
                    };
                    let text = s.answer.read(cx).value().to_string();
                    if !text.trim().is_empty() {
                        main.decide_agent(target, Answer::Text(text), w, cx);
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
                move |main, w, cx| main.decide_agent(target, Answer::AllowOnce, w, cx),
            )
        };
        h_flex()
            .id(("agent-decision-actions", d.serial))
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
                move |main, w, cx| main.decide_agent(target, Answer::Decline, w, cx),
            ))
            .child(submit)
            .into_any_element()
    }
}

fn stop(session: &Session, cx: &Context<'_, MainView>) -> AnyElement {
    let id = session.id;
    let serial = session.pending.first().map(|d| d.serial);
    button(
        "agent-stop",
        "Stop",
        false,
        session.state == State::Working,
        cx,
        move |main, _, cx| main.stop_agent(id, serial, cx),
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
