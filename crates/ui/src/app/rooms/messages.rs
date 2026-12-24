//! Addressed, task-scoped messages. The server checks both ends of every reply.
//! A mention or an incoming request never schedules a model call.
use super::*;
use gpui_kit::component::{
    input::{Textarea, TextareaState},
    menu::{DropdownMenu as _, PopupMenuItem},
};
use magenta_application::rooms::{AgentRole, Participant, RoomMessage};

pub(super) struct Compose {
    pub task_id: String,
    pub destination: Destination,
    pub input: Entity<TextareaState>,
    pub draft: Option<agent::Draft>,
}

#[derive(Clone)]
pub(super) enum Destination {
    Finding {
        path: String,
        version: String,
        range: magenta_application::rooms::LineRange,
    },
    Comment(u64),
    Message {
        recipient: Participant,
        reply_to: Option<u64>,
    },
}

pub(super) const fn role_name(role: AgentRole) -> &'static str {
    match role {
        AgentRole::Planner => "Planner",
        AgentRole::Reviewer => "Reviewer",
    }
}

impl Live {
    pub(super) fn identity(&self, who: &Participant) -> String {
        let name = self
            .snapshot
            .members
            .iter()
            .find(|m| m.id == who.member_id)
            .map_or("Former member", |m| m.name.as_str());
        let tag = who.member_id.chars().take(6).collect::<String>();
        let agent = who
            .agent
            .map_or_else(String::new, |role| format!(" · {}", role_name(role)));
        format!("{name} ({tag}){agent}")
    }

    fn participants(&self) -> Vec<(String, Participant)> {
        let mut targets = Vec::new();
        for member in &self.snapshot.members {
            for agent in [None, Some(AgentRole::Planner), Some(AgentRole::Reviewer)] {
                if member.role.supports(agent)
                    && (member.id != self.snapshot.member.id || agent.is_some())
                {
                    let who = Participant {
                        member_id: member.id.clone(),
                        agent,
                    };
                    targets.push((self.identity(&who), who));
                }
            }
        }
        targets
    }

    fn new_message(&self, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let choices = self.participants();
        if choices.is_empty() {
            return hint("Invite someone to start a conversation.", cx);
        }
        let view = cx.entity();
        let task = self.selected.clone();
        Button::new("room-new-message")
            .small()
            .outline()
            .label("New message")
            .debug_selector(|| "room-new-message".into())
            .icon(IconName::ChevronDown)
            .dropdown_menu(move |mut menu, window, _| {
                menu = menu.scrollable(true);
                for (name, recipient) in &choices {
                    let destination = Destination::Message {
                        recipient: recipient.clone(),
                        reply_to: None,
                    };
                    let expected = task.clone();
                    menu = menu.item(PopupMenuItem::new(name.clone()).on_click(
                        window.listener_for(&view, move |room, _, window, cx| {
                            if room
                                .live
                                .as_ref()
                                .is_some_and(|l| l.selected == expected && l.page == Page::Messages)
                            {
                                room.compose(destination.clone(), window, cx);
                            }
                        }),
                    ));
                }
                menu
            })
            .into_any_element()
    }

    pub(super) fn messages(&self, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let Some(task) = &self.selected else {
            return hint("Choose a shared task to see its messages.", cx);
        };
        let messages = self
            .snapshot
            .messages
            .iter()
            .rev()
            .filter(|m| m.task_id == *task);
        section(cx)
            .child(
                h_flex()
                    .gap(px(10.))
                    .justify_between()
                    .child(heading("Task messages"))
                    .child(self.new_message(cx)),
            )
            .child(hint(
                "Address one person or agent. Only the two memberships see the thread \
                 in the app. The room host stores it. Agents run only when their \
                 owner confirms a request.",
                cx,
            ))
            .when(messages.clone().next().is_none(), |column| {
                column.child("No messages yet.")
            })
            .children(messages.map(|message| self.message(message, cx)))
            .into_any_element()
    }

    fn message(&self, m: &RoomMessage, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let direct = format!(
            "{}   →   {}",
            self.identity(&m.author),
            self.identity(&m.recipient)
        );
        let detail = m.reply_to.map_or_else(
            || format!("Thread #{}", m.id),
            |parent| format!("Thread #{}  ·  Reply #{} to #{parent}", m.thread_id, m.id),
        );
        let can_reply = m.recipient.member_id == self.snapshot.member.id
            && self
                .snapshot
                .members
                .iter()
                .any(|member| member.id == m.author.member_id);
        let label = m.recipient.agent.map_or_else(
            || "Reply".to_owned(),
            |role| format!("Reply as {}", role_name(role)),
        );
        let recipient = m.author.clone();
        let id = m.id;
        section(cx)
            .child(div().font_medium().child(direct))
            .child(div().child(m.text.clone()))
            .child(
                h_flex()
                    .justify_between()
                    .gap(px(10.))
                    .child(hint(detail, cx))
                    .when(can_reply, |row| {
                        row.child(button(
                            format!("room-reply-{id}"),
                            label,
                            false,
                            cx,
                            move |room, window, cx| {
                                room.compose(
                                    Destination::Message {
                                        recipient: recipient.clone(),
                                        reply_to: Some(id),
                                    },
                                    window,
                                    cx,
                                );
                            },
                        ))
                    }),
            )
            .into_any_element()
    }

    pub(super) fn editor(&self, compose: &Compose, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let actions = compose.authors(self);
        let agent_only = !actions.contains(&None);
        let title = compose.title(self);
        let cancel = button("room-compose-cancel", "Cancel", false, cx, |room, _, cx| {
            if let Some(live) = &mut room.live {
                live.compose = None;
                room.error = None;
                cx.notify();
            }
        });
        let form = section(cx).child(
            h_flex()
                .gap(px(10.))
                .justify_between()
                .child(div().min_w_0().flex_1().child(heading(title)))
                .child(cancel),
        );
        if actions.is_empty() {
            return form
                .child(hint(
                    "The shared version or access changed. Cancel and select the current lines.",
                    cx,
                ))
                .into_any_element();
        }
        if let Some(draft) = &compose.draft {
            return form.child(draft.render(cx)).into_any_element();
        }
        let note = if agent_only {
            "Give your agent instructions. Review the exact prompt before making \
             one model request."
        } else {
            "Write up to 8 KiB. Check your message for sensitive details before sharing."
        };
        let controls = actions.into_iter().map(|role| {
            role.map_or_else(
                || {
                    button("room-send", "Send", true, cx, |room, _, cx| {
                        room.send_composed(cx);
                    })
                },
                |role| {
                    let id = match role {
                        AgentRole::Planner => "room-as-planner",
                        AgentRole::Reviewer => "room-as-reviewer",
                    };
                    button(
                        id,
                        format!("Draft as {}", role_name(role)),
                        agent_only,
                        cx,
                        move |room, _, cx| room.preview_agent(role, cx),
                    )
                },
            )
        });
        form.when_some(compose.context(self), |form, text| {
            form.child(
                div()
                    .p(px(10.))
                    .bg(cx.theme().popover)
                    .rounded(px(8.))
                    .child(text),
            )
        })
        .child(hint(note, cx))
        .child(
            div().debug_selector(|| "room-compose-input".into()).child(
                Textarea::new(&compose.input)
                    .aria_label("Message or agent instructions")
                    .w_full(),
            ),
        )
        .child(h_flex().gap(px(8.)).flex_wrap().children(controls))
        .into_any_element()
    }
}

impl Compose {
    pub(super) fn authors(&self, live: &Live) -> Vec<Option<AgentRole>> {
        let me = &live.snapshot.member;
        match &self.destination {
            Destination::Finding { path, version, .. } => {
                if me.role.may_review()
                    && live.diff(path).is_some_and(|diff| diff.version == *version)
                {
                    vec![None, Some(AgentRole::Reviewer)]
                } else {
                    Vec::new()
                }
            }
            Destination::Comment(_) => vec![None],
            Destination::Message {
                recipient,
                reply_to: Some(id),
            } => live
                .snapshot
                .messages
                .iter()
                .find(|m| {
                    m.id == *id
                        && m.task_id == self.task_id
                        && m.recipient.member_id == me.id
                        && m.author == *recipient
                })
                .map(|m| m.recipient.agent)
                .into_iter()
                .collect(),
            Destination::Message { recipient, .. } => {
                [None, Some(AgentRole::Planner), Some(AgentRole::Reviewer)]
                    .into_iter()
                    .filter(|agent| {
                        me.role.supports(*agent)
                            && !(recipient.member_id == me.id && recipient.agent == *agent)
                    })
                    .collect()
            }
        }
    }

    fn title(&self, live: &Live) -> String {
        match &self.destination {
            Destination::Finding { path, range, .. } => {
                format!("{path}  ·  Lines {}–{}", range.start, range.end)
            }
            Destination::Comment(id) => format!("Reply to finding #{id}"),
            Destination::Message { recipient, .. } => format!("To {}", live.identity(recipient)),
        }
    }

    pub(super) fn context(&self, live: &Live) -> Option<String> {
        match &self.destination {
            Destination::Finding {
                path,
                version,
                range,
            } => live
                .diff(path)
                .filter(|d| d.version == *version)
                .and_then(|d| reviews::range_text(&d.text, *range)),
            Destination::Comment(id) => live
                .snapshot
                .findings
                .iter()
                .find(|f| f.id == *id)
                .map(|f| f.text.clone()),
            Destination::Message { reply_to, .. } => live
                .snapshot
                .messages
                .iter()
                .find(|m| Some(m.id) == *reply_to)
                .map(|m| m.text.clone()),
        }
    }

    fn action(&self, agent: Option<AgentRole>, text: String) -> RoomAction {
        match &self.destination {
            Destination::Finding {
                path,
                version,
                range,
            } => RoomAction::AddFinding {
                task_id: self.task_id.clone(),
                path: path.clone(),
                version: version.clone(),
                range: *range,
                agent,
                text,
            },
            Destination::Comment(id) => RoomAction::ReplyFinding {
                finding_id: *id,
                text,
            },
            Destination::Message {
                recipient,
                reply_to,
            } => RoomAction::SendMessage {
                task_id: self.task_id.clone(),
                agent,
                recipient: recipient.clone(),
                reply_to: *reply_to,
                text,
            },
        }
    }
}

impl RoomWindow {
    pub(super) fn compose(
        &mut self,
        destination: Destination,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(live) = self
            .live
            .as_mut()
            .filter(|l| l.compose.is_none() && self.job.is_none())
        else {
            return;
        };
        let Some(task_id) = live.selected.clone() else {
            return;
        };
        let input = cx.new(|cx| TextareaState::new(window, cx).rows(4));
        input.focus_handle(cx).focus(window, cx);
        live.activity.stop_following();
        live.compose = Some(Compose {
            task_id,
            destination,
            input,
            draft: None,
        });
        self.error = None;
        self.notice = None;
        cx.notify();
    }

    pub(super) fn send_composed(&mut self, cx: &mut Context<'_, Self>) {
        let Some(live) = &self.live else { return };
        let Some(compose) = &live.compose else { return };
        let (author, text) = if let Some(draft) = &compose.draft {
            let Some(text) = draft.completed() else {
                return;
            };
            (Some(draft.role), text.to_owned())
        } else {
            (None, compose.input.read(cx).value().trim().to_owned())
        };
        if !compose.authors(live).contains(&author) {
            return;
        }
        if text.is_empty() || text.len() > 8192 || magenta_core::handoff::sensitive(&text) {
            self.error = Some("Use 1 to 8192 bytes of text without secrets or local paths.".into());
            cx.notify();
            return;
        }
        self.publish(compose.action(author, text), cx, |live| live.compose = None);
    }
}
