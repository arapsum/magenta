use super::*;

const INVITE_TAG: &str = "magenta-room/1";

enum Connect {
    Host {
        project: String,
        name: String,
    },
    Join {
        invite: String,
        port: Option<u16>,
        name: String,
    },
    Resume(RoomBinding),
}

struct Connected {
    binding: RoomBinding,
    host: Option<RoomHost>,
    client: RoomClient,
    snapshot: RoomSnapshot,
}

impl Connect {
    fn open(self, local: &Local) -> Result<Connected, RoomError> {
        RoomBinding::check_location(&local.profile, &local.project)?;
        let (host, client) = match self {
            Self::Host { project, name } => {
                if magenta_core::handoff::sensitive(&project)
                    || magenta_core::handoff::sensitive(&name)
                {
                    return Err(RoomError::Invalid);
                }
                let (host, client) = RoomHost::create(&local.profile, &project, &name)?;
                (Some(host), client)
            }
            Self::Join { invite, port, name } => {
                let parts = invite.split_whitespace().collect::<Vec<_>>();
                let [INVITE_TAG, endpoint, code] = parts.as_slice() else {
                    return Err(RoomError::Invalid);
                };
                let mut endpoint: std::net::SocketAddr =
                    endpoint.parse().map_err(|_| RoomError::Invalid)?;
                if let Some(port) = port {
                    endpoint.set_port(port);
                }
                (None, RoomClient::join(endpoint, code, &name)?)
            }
            Self::Resume(binding) => {
                let host = binding
                    .host
                    .then(|| RoomHost::resume(&local.profile, &binding.credentials))
                    .transpose()?;
                (host, RoomClient::from_credentials(binding.credentials))
            }
        };
        let binding = RoomBinding {
            credentials: client.credentials().clone(),
            host: host.is_some(),
        };
        binding.save(&local.profile, &local.project)?;
        let snapshot = client.poll()?;
        Ok(Connected {
            binding,
            host,
            client,
            snapshot,
        })
    }
}

impl RoomWindow {
    pub(super) fn lookup(&mut self, cx: &mut Context<'_, Self>) {
        let local = self.local.clone();
        self.work(
            cx,
            async move { RoomBinding::load(&local.profile, &local.project) },
            |room, binding, _| {
                room.binding = binding;
            },
        );
    }

    fn connect(&mut self, host: bool, cx: &mut Context<'_, Self>) {
        let name = self.name.read(cx).value().trim().to_owned();
        let action = if let Some(binding) = &self.binding {
            Connect::Resume(binding.clone())
        } else if host {
            Connect::Host {
                project: self.title.read(cx).value().trim().to_owned(),
                name,
            }
        } else {
            let Some(invite) = cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .filter(|text| text.len() < 1024)
            else {
                self.error = Some("Copy a one-use invitation to the clipboard first.".into());
                cx.notify();
                return;
            };
            let value = self.port.read(cx).value();
            let port = if value.trim().is_empty() {
                None
            } else {
                let Ok(port) = value.trim().parse::<u16>() else {
                    self.error = Some("Enter a local port from 1 to 65535.".into());
                    cx.notify();
                    return;
                };
                Some(port)
            };
            Connect::Join { invite, port, name }
        };
        let local = self.local.clone();
        self.work(
            cx,
            async move { action.open(&local) },
            |room, connected, _| {
                room.binding = Some(connected.binding);
                room.live = Some(Live::new(
                    connected.host,
                    connected.client,
                    connected.snapshot,
                ));
                room.confirm_forget = false;
            },
        );
    }

    fn forget(&mut self, cx: &mut Context<'_, Self>) {
        if !self.confirm_forget {
            self.confirm_forget = true;
            cx.notify();
            return;
        }
        let local = self.local.clone();
        self.work(
            cx,
            async move { RoomBinding::forget(&local.profile, &local.project) },
            |room, (), _| {
                room.binding = None;
                room.confirm_forget = false;
            },
        );
    }

    fn invite(&mut self, role: RoomRole, cx: &mut Context<'_, Self>) {
        let Some(live) = &self.live else { return };
        let client = live.client.clone();
        self.work(
            cx,
            async move {
                let code = client.invite(role)?;
                Ok(format!(
                    "{INVITE_TAG} {} {code}",
                    client.credentials().endpoint
                ))
            },
            move |room, code, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(code));
                room.notice = Some(format!(
                    "{} invite copied. Share it privately. It works once and expires in 24 hours.",
                    role_label(role)
                ));
            },
        );
    }

    fn revoke(&mut self, id: String, cx: &mut Context<'_, Self>) {
        let Some(live) = &mut self.live else { return };
        if live.revoke.as_ref() != Some(&id) {
            live.revoke = Some(id);
            cx.notify();
            return;
        }
        let client = live.client.clone();
        self.work(
            cx,
            async move {
                client.revoke(&id)?;
                client.poll()
            },
            |room, snapshot, _| {
                if let Some(live) = &mut room.live {
                    live.revoke = None;
                    live.refresh(snapshot);
                    room.notice = Some("Access revoked.".into());
                }
            },
        );
    }

    pub(super) fn lobby(&self, cx: &Context<'_, Self>) -> AnyElement {
        let local = self
            .local
            .project
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let form = self.binding.as_ref().map_or_else(
            || self.new_membership(cx),
            |binding| self.saved_access(binding, cx),
        );
        div()
            .id("room-lobby")
            .debug_selector(|| "room-lobby".into())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                v_flex().w_full().items_center().py(px(40.)).child(
                    v_flex()
                        .w_full()
                        .max_w(px(540.))
                        .gap(px(14.))
                        .child(hint(format!("Local project  /  {local}"), cx))
                        .child(form),
                ),
            )
            .into_any_element()
    }

    fn new_membership(&self, cx: &Context<'_, Self>) -> gpui_kit::Div {
        v_flex()
            .gap(px(12.))
            .child(heading("Collaborate on a project"))
            .child(hint(
                "Choose a name teammates can see. Only content you explicitly share \
                 goes into the room. Membership is saved in your local app data.",
                cx,
            ))
            .child(
                div().debug_selector(|| "room-name".into()).child(
                    Input::new(&self.name)
                        .aria_label("Your display name")
                        .w_full(),
                ),
            )
            .child(
                section(cx)
                    .child("Host a room")
                    .child(hint(
                        "Keep this window open while teammates work. Use the same computer or \
                         a private port forward.",
                        cx,
                    ))
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .debug_selector(|| "room-title".into())
                                    .child(
                                        Input::new(&self.title)
                                            .aria_label("Shared project name")
                                            .w_full(),
                                    ),
                            )
                            .child(button(
                                "room-host",
                                "Start hosting",
                                true,
                                cx,
                                |room, _, cx| room.connect(true, cx),
                            )),
                    ),
            )
            .child(
                section(cx)
                    .child("Join with an invitation")
                    .child(hint(
                        "Copy an invitation from someone you trust. Leave the port empty to \
                         use the one in the invite.",
                        cx,
                    ))
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.port)
                                        .aria_label("Forwarded local port")
                                        .w_full(),
                                ),
                            )
                            .child(button(
                                "room-join",
                                "Join from clipboard",
                                false,
                                cx,
                                |room, _, cx| room.connect(false, cx),
                            )),
                    ),
            )
    }
    fn saved_access(&self, binding: &RoomBinding, cx: &Context<'_, Self>) -> gpui_kit::Div {
        let endpoint = binding.credentials.endpoint;
        let label = if binding.host {
            "Resume hosting"
        } else {
            "Reconnect"
        };
        v_flex()
            .gap(px(14.))
            .child(heading("Saved membership"))
            .child(hint(
                format!(
                    "Room {}  ·  {endpoint}",
                    binding
                        .credentials
                        .room_id
                        .chars()
                        .take(8)
                        .collect::<String>()
                ),
                cx,
            ))
            .when(self.confirm_forget, |form| {
                form.child(div().text_color(cx.theme().warning).child(if binding.host {
                    "Forgetting the host key permanently ends your ability to reopen this room."
                } else {
                    "You’ll need a fresh invitation to return. Previously shared content \
                     stays in the room."
                }))
            })
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(button("room-resume", label, true, cx, |room, _, cx| {
                        room.connect(false, cx);
                    }))
                    .child(button(
                        "room-forget",
                        if self.confirm_forget {
                            "Confirm forget"
                        } else {
                            "Forget access"
                        },
                        false,
                        cx,
                        |room, _, cx| room.forget(cx),
                    ))
                    .when(self.confirm_forget, |row| {
                        row.child(button(
                            "room-cancel-forget",
                            "Cancel",
                            false,
                            cx,
                            |room, _, cx| {
                                room.confirm_forget = false;
                                cx.notify();
                            },
                        ))
                    }),
            )
    }
}

impl Live {
    pub(super) fn people(&self, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let owner = self.snapshot.member.role == RoomRole::Owner;
        let invites = [
            ("room-invite-viewer", RoomRole::Viewer),
            ("room-invite-reviewer", RoomRole::Reviewer),
            ("room-invite-contributor", RoomRole::Contributor),
        ];
        section(cx)
            .child(heading("People"))
            .when(owner, |view| {
                view.child(hint(
                    "Copy a one-use invitation. Viewers read and message, reviewers can \
                     also discuss lines, and contributors can publish tasks and diffs.",
                    cx,
                ))
                .child(
                    h_flex()
                        .gap(px(8.))
                        .flex_wrap()
                        .children(invites.map(|(id, role)| {
                            button(
                                id,
                                format!("Invite {}", role_label(role)),
                                false,
                                cx,
                                move |room, _, cx| room.invite(role, cx),
                            )
                        })),
                )
            })
            .child(self.people_activity(cx))
            .child(hint(
                "Names are chosen by members. Check the ID with your teammate before \
                 sharing sensitive work.",
                cx,
            ))
            .children(
                self.snapshot
                    .members
                    .iter()
                    .map(|m| self.member_row(m, owner, cx)),
            )
            .into_any_element()
    }

    fn member_row(&self, m: &RoomMember, owner: bool, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let me = m.id == self.snapshot.member.id;
        let confirm = self.revoke.as_ref() == Some(&m.id);
        let id = m.id.clone();
        h_flex()
            .w_full()
            .border_t_1()
            .border_color(cx.theme().border)
            .pt(px(12.))
            .gap(px(10.))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(div().truncate().font_medium().child(format!(
                        "{}{}",
                        m.name,
                        if me { "  ·  You" } else { "" }
                    )))
                    .child(hint(format!("{}  ·  {}", role_label(m.role), m.id), cx)),
            )
            .when(owner && !me, |row| {
                row.child(button(
                    format!("room-revoke-{id}"),
                    if confirm { "Confirm revoke" } else { "Revoke" },
                    false,
                    cx,
                    move |room, _, cx| room.revoke(id.clone(), cx),
                ))
            })
            .when(confirm, |row| {
                row.child(button(
                    "room-cancel-revoke",
                    "Cancel",
                    false,
                    cx,
                    |room, _, cx| {
                        if let Some(live) = &mut room.live {
                            live.revoke = None;
                            cx.notify();
                        }
                    },
                ))
            })
            .into_any_element()
    }
}
