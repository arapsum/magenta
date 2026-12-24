use super::*;
use crate::app::project_tasks::packet_contents;
use magenta_core::project_tasks::TaskVersion;

pub(super) enum Selection {
    Local(TaskBoard),
    Share(Packet),
    Import {
        packet: Packet,
        expected: Option<TaskVersion>,
        offset: usize,
    },
}

fn summary(brief: &str) -> String {
    brief
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(100)
        .collect()
}

impl Live {
    pub(super) fn task_list(&self, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let mut seen = std::collections::HashSet::new();
        let tasks = self
            .snapshot
            .task_events
            .iter()
            .rev()
            .filter(|event| seen.insert(&event.task_id))
            .filter_map(|event| {
                let packet = Packet::parse(&event.packet).ok()?;
                let task_id = packet.task_id().to_owned();
                let id = SharedString::from(format!("room-task-{task_id}"));
                let label = summary(packet.brief());
                let selected =
                    self.selected.as_ref() == Some(&task_id) && self.page != Page::People;
                Some(crate::components::tabbable_button(
                    Button::new(id.clone())
                        .accessibility_id(id)
                        .small()
                        .ghost()
                        .selected(selected)
                        .w_full()
                        .accessibility_label(label.clone())
                        .tooltip(label.clone())
                        .child(div().flex_1().min_w_0().truncate().child(label))
                        .on_click(cx.listener(move |room, _, _, cx| {
                            if room.job.is_none() {
                                room.navigate(Some(task_id.clone()), Page::Tasks, cx);
                            }
                        })),
                    true,
                ))
            });
        div()
            .id("room-task-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .gap(px(5.))
                    .child(hint("Shared tasks", cx))
                    .children(tasks),
            )
            .into_any_element()
    }

    pub(super) fn tasks(&self, cx: &Context<'_, RoomWindow>) -> AnyElement {
        if let Some(preview) = &self.preview {
            return preview.render(cx);
        }
        let events = self
            .snapshot
            .task_events
            .iter()
            .rev()
            .filter(|event| Some(&event.task_id) == self.selected.as_ref());
        let Some(current) = events.clone().next() else {
            return section(cx)
                .child(heading("No tasks shared yet"))
                .child(hint(
                    "Everyone here can read shared briefs and plans. Only the owner and \
                     contributors can publish them. Local files and chat history stay \
                     private.",
                    cx,
                ))
                .into_any_element();
        };
        let Ok(packet) = Packet::parse(&current.packet) else {
            return hint("This handoff is unavailable.", cx);
        };
        let id = current.id;
        section(cx)
            .child(heading("Shared revision"))
            .child(hint(
                format!("Published by {}  ·  Event #{}", current.author.name, id),
                cx,
            ))
            .child(button(
                "room-import",
                "Preview import",
                true,
                cx,
                move |room, _, cx| room.check_import(id, cx),
            ))
            .child(packet_contents(&packet, 0, cx))
            .child(heading("Revision history"))
            .children(events.map(|e| {
                let revision = e.revision_id.chars().take(10).collect::<String>();
                hint(
                    format!("Event #{}  ·  {revision}  ·  {}", e.id, e.author.name),
                    cx,
                )
            }))
            .into_any_element()
    }
}

impl Selection {
    fn render(&self, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let cancel = button("room-preview-cancel", "Cancel", false, cx, |room, _, cx| {
            room.navigate(None, Page::Tasks, cx);
        });
        let (packet, offset, heading_text, note, label) = match self {
            Self::Local(board) => {
                return section(cx)
                    .child(heading("Choose a local task"))
                    .child(hint(
                        "Preview the text before publishing to everyone in this room.",
                        cx,
                    ))
                    .child(cancel)
                    .when(board.tasks().is_empty(), |v| {
                        v.child("Create a task from Project tasks first.")
                    })
                    .children(board.tasks().iter().rev().map(|task| {
                        let id = task.id();
                        h_flex()
                            .w_full()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .child(summary(task.brief())),
                            )
                            .child(button(
                                format!("room-choose-{id}"),
                                "Preview",
                                false,
                                cx,
                                move |room, _, cx| room.preview_task(id, cx),
                            ))
                    }))
                    .into_any_element();
            }
            Self::Share(packet) => (
                packet,
                0,
                "Share a task",
                "Check for private details. Every member will have access to this \
                 history, including future members.",
                "Publish task",
            ),
            Self::Import {
                packet,
                expected,
                offset,
            } => (
                packet,
                *offset,
                "Import into this project",
                "This only saves text to your task board. You decide whether to run \
                 agents or approve it.",
                if expected.is_some() {
                    "Append steps"
                } else {
                    "Import task"
                },
            ),
        };
        section(cx)
            .child(heading(heading_text))
            .child(hint(note, cx))
            .child(packet_contents(packet, offset, cx))
            .child(
                h_flex()
                    .gap(px(8.))
                    .justify_end()
                    .child(cancel)
                    .child(button(
                        "room-preview-confirm",
                        label,
                        true,
                        cx,
                        |room, _, cx| room.confirm_task(cx),
                    )),
            )
            .into_any_element()
    }
}

impl RoomWindow {
    pub(super) fn choose_local(&mut self, cx: &mut Context<'_, Self>) {
        let local = self.local.clone();
        self.work(
            cx,
            async move {
                local
                    .tasks
                    .load(&local.project)
                    .map_err(|_| RoomError::Storage)
            },
            |room, board, cx| {
                room.navigate(None, Page::Tasks, cx);
                if let Some(live) = &mut room.live {
                    live.preview = Some(Selection::Local(board));
                }
            },
        );
    }

    fn preview_task(&mut self, id: u64, cx: &mut Context<'_, Self>) {
        let Some(live) = &mut self.live else { return };
        let Some(Selection::Local(board)) = &live.preview else {
            return;
        };
        let Some(task) = board.tasks().iter().find(|t| t.id() == id) else {
            return;
        };
        match Packet::from_task(task) {
            Ok(packet) => {
                live.preview = Some(Selection::Share(packet));
                self.error = None;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
        cx.notify();
    }

    fn check_import(&mut self, id: u64, cx: &mut Context<'_, Self>) {
        let Some(live) = &self.live else { return };
        let Some(event) = live.snapshot.task_events.iter().find(|e| e.id == id) else {
            return;
        };
        let text = event.packet.clone();
        let local = self.local.clone();
        let client = live.client.clone();
        self.work(
            cx,
            async move {
                let snapshot = client.poll()?;
                if !snapshot
                    .task_events
                    .iter()
                    .any(|event| event.id == id && event.packet == text)
                {
                    return Err(RoomError::Conflict);
                }
                let packet = Packet::parse(&text).map_err(|_| RoomError::Invalid)?;
                let board = local
                    .tasks
                    .load(&local.project)
                    .map_err(|_| RoomError::Storage)?;
                Ok(packet.preview(&board).map(|expected| {
                    let offset = board
                        .tasks()
                        .iter()
                        .find(|t| Some(t.version()) == expected)
                        .map_or(0, |t| t.steps().len());
                    Selection::Import {
                        packet,
                        expected,
                        offset,
                    }
                }))
            },
            |room, result, _| match result {
                Ok(selection) => {
                    if let Some(live) = &mut room.live {
                        live.preview = Some(selection);
                    }
                }
                Err(error) => room.error = Some(error.to_string()),
            },
        );
    }

    fn confirm_task(&mut self, cx: &mut Context<'_, Self>) {
        let Some(live) = &self.live else { return };
        match &live.preview {
            Some(Selection::Share(packet)) => {
                let Ok(text) = packet.encode() else { return };
                let id = packet.task_id().to_owned();
                self.publish(
                    RoomAction::PublishTask {
                        task_id: id.clone(),
                        revision_id: packet.revision_id().into(),
                        packet: text,
                    },
                    cx,
                    move |live| live.select(Some(id), Page::Tasks),
                );
            }
            Some(Selection::Import {
                packet, expected, ..
            }) => {
                let change = Change::Import(*expected, packet.clone());
                let local = self.local.clone();
                let client = live.client.clone();
                self.work(
                    cx,
                    async move {
                        client.poll()?;
                        Ok(local.tasks.update(&local.project, change))
                    },
                    |room, result, _| match result {
                        Ok(_) => {
                            if let Some(live) = &mut room.live {
                                live.preview = None;
                            }
                            room.notice = Some(
                                "Imported. Reopen Project tasks to view your local copy.".into(),
                            );
                        }
                        Err(error) => room.error = Some(error.to_string()),
                    },
                );
            }
            _ => {}
        }
    }
}
