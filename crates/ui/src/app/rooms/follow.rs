//! Presence describes an already-shared artifact. A follow view never reads
//! the local checkout and never changes the selected task or editor.
use super::*;
use magenta_application::rooms::{AgentRole, Participant, PresenceTarget, RoomPresence};

#[derive(Default)]
pub(super) struct Activity {
    pub share: bool,
    following: Option<Participant>,
    file: Option<diffs::File>,
}

impl Activity {
    pub(super) fn stop_following(&mut self) {
        self.following = None;
        self.file = None;
    }
}

impl Live {
    fn followed(&self) -> Option<&RoomPresence> {
        let who = self.activity.following.as_ref()?;
        self.snapshot
            .presence
            .iter()
            .find(|item| &item.participant == who)
    }

    pub(super) fn validate_follow(&mut self) {
        let Some(presence) = self.followed() else {
            self.activity.stop_following();
            return;
        };
        let PresenceTarget::Diff {
            task_id,
            path,
            version,
            range,
        } = &presence.target
        else {
            self.activity.file = None;
            return;
        };
        let Some(diff) = self.snapshot.diffs.iter().find(|diff| {
            diff.task_id == *task_id && diff.path == *path && diff.version == *version
        }) else {
            self.activity.stop_following();
            return;
        };
        // Keep the follower's scroll position between heartbeats. A selection
        // change moves this pane alone, even when both panes show this diff.
        if self.activity.file.as_ref().is_none_or(|file| {
            file.path != *path || file.version != *version || file.range != *range
        }) {
            self.activity.file = Some(diffs::File::new(diff, *range));
        }
    }

    fn activity_target(&self) -> Option<(Option<AgentRole>, PresenceTarget)> {
        if !self.activity.share {
            return None;
        }
        let task_id = self.selected.clone()?;
        if let Some(compose) = &self.compose {
            let draft = compose.draft.as_ref()?;
            let step = draft.step()?;
            return Some((
                Some(draft.role),
                PresenceTarget::AgentStep {
                    task_id,
                    step: step.into(),
                },
            ));
        }
        let file = self.review.open.as_ref()?;
        let diff = self
            .diff(&file.path)
            .filter(|diff| diff.version == file.version)?;
        Some((
            None,
            PresenceTarget::Diff {
                task_id,
                path: diff.path.clone(),
                version: diff.version.clone(),
                range: file.range,
            },
        ))
    }

    pub(super) fn announcements(&self) -> Vec<RoomAction> {
        let target = self.activity_target();
        let mut actions = Vec::new();
        for previous in &self.snapshot.presence {
            let agent = previous.participant.agent;
            if previous.participant.member_id == self.snapshot.member.id
                && target.as_ref().is_none_or(|(current, _)| *current != agent)
            {
                actions.push(RoomAction::SetPresence {
                    agent,
                    target: None,
                });
            }
        }
        if let Some((agent, target)) = target {
            actions.push(RoomAction::SetPresence {
                agent,
                target: Some(target),
            });
        }
        actions
    }

    // Do not block GPUI on network shutdown or joining a host worker.
    pub(super) fn retire(mut self, cx: &App) {
        self.activity.share = false;
        let clear = self.announcements();
        let client = self.client;
        let host = self.host;
        cx.background_executor()
            .spawn(async move {
                for action in clear {
                    let _ = client.send(action);
                }
                drop(host);
            })
            .detach();
    }

    pub(super) fn people_activity(&self, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let candidates = self
            .snapshot
            .presence
            .iter()
            .filter(|item| item.participant.member_id != self.snapshot.member.id);
        let label = if self.activity.share {
            "Stop sharing activity"
        } else {
            "Share my activity"
        };
        section(cx)
            .child(
                h_flex()
                    .justify_between()
                    .gap(px(8.))
                    .flex_wrap()
                    .child(div().font_medium().child("Live activity"))
                    .child(button(
                        "room-share-activity",
                        label,
                        self.activity.share,
                        cx,
                        |room, _, cx| room.toggle_activity(cx),
                    )),
            )
            .child(hint(
                "Share your open room diff and selection, or your agent’s current \
                 step. Drafts, local editor activity and prompts stay private.",
                cx,
            ))
            .when(candidates.clone().next().is_none(), |v| {
                v.child(hint("Nobody else is sharing a view.", cx))
            })
            .children(candidates.enumerate().map(|(index, item)| {
                let who = item.participant.clone();
                let label = match &item.target {
                    PresenceTarget::Diff { path, .. } => path.clone(),
                    PresenceTarget::AgentStep { step, .. } => step.clone(),
                };
                h_flex()
                    .gap(px(10.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(self.identity(&who)))
                            .child(
                                div()
                                    .truncate()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(label),
                            ),
                    )
                    .child(button(
                        format!("room-follow-{index}"),
                        "Follow",
                        false,
                        cx,
                        move |room, _, cx| {
                            if let Some(live) = &mut room.live {
                                live.activity.following = Some(who.clone());
                                live.validate_follow();
                                cx.notify();
                            }
                        },
                    ))
            }))
            .into_any_element()
    }

    fn follow_header(
        &self,
        presence: &RoomPresence,
        cx: &Context<'_, RoomWindow>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        v_flex()
            .id("room-following")
            .debug_selector(|| "room-following".into())
            .w_full()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .p(px(14.))
            .gap(px(10.))
            .border_l_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .child(
                h_flex()
                    .gap(px(8.))
                    .w_full()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_medium()
                            .child(format!(
                                "Following {}",
                                self.identity(&presence.participant)
                            )),
                    )
                    .child(button("room-unfollow", "Stop", false, cx, |room, _, cx| {
                        if let Some(live) = &mut room.live {
                            live.activity.stop_following();
                            cx.notify();
                        }
                    })),
            )
    }

    pub(super) fn follow_pane(&self, cx: &Context<'_, RoomWindow>) -> Option<AnyElement> {
        let presence = self.followed()?;
        let panel = self.follow_header(presence, cx);
        let content = match &presence.target {
            PresenceTarget::Diff { path, range, .. } => {
                let file = self.activity.file.as_ref()?;
                let label = range.map_or_else(
                    || path.clone(),
                    |lines| format!("{path}  ·  {}–{}", lines.start, lines.end),
                );
                panel
                    .child(div().font_medium().child(label))
                    .child(file.line_list(true, cx))
            }
            PresenceTarget::AgentStep { task_id, step } => {
                let task = self
                    .snapshot
                    .task_events
                    .iter()
                    .rev()
                    .find(|e| e.task_id == *task_id)?;
                let packet = Packet::parse(&task.packet).ok()?;
                panel.child(heading(step.clone())).child(
                    div()
                        .id("room-follow-step")
                        .debug_selector(|| "room-follow-step".into())
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(packet.brief().to_owned()),
                )
            }
        };
        Some(content.into_any_element())
    }
}

impl RoomWindow {
    fn toggle_activity(&mut self, cx: &mut Context<'_, Self>) {
        let Some(live) = &mut self.live else { return };
        live.activity.share = !live.activity.share;
        if live.activity.share {
            self.notice = Some(
                "Sharing selections and agent steps in this room until you stop or leave.".into(),
            );
            cx.notify();
        } else {
            let actions = live.announcements();
            let client = live.client.clone();
            self.work(
                cx,
                async move { sync(&client, actions) },
                |room, snapshot, _| {
                    if let Some(live) = &mut room.live {
                        live.refresh(snapshot);
                    }
                    room.notice = Some("Activity sharing stopped.".into());
                },
            );
        }
    }
}

pub(super) fn sync(
    client: &RoomClient,
    actions: Vec<RoomAction>,
) -> Result<RoomSnapshot, RoomError> {
    for action in actions {
        if let Err(error) = client.send(action)
            && error != RoomError::Conflict
        {
            return Err(error);
        }
    }
    client.poll()
}
