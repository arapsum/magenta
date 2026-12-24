use super::*;
use gpui_kit::ClipboardItem;
use magenta_core::{
    handoff::Packet,
    project_tasks::{BoardError, TaskVersion},
};

pub(super) struct Preview {
    packet: Packet,
    action: Direction,
    offset: usize,
}

#[derive(Clone, Copy)]
enum Direction {
    Export,
    Import(Option<TaskVersion>),
}

impl MainView {
    pub(super) fn preview_packet(
        &mut self,
        import: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(panel) = self.project_tasks.as_mut().filter(|p| p.can_share(cx)) else {
            return;
        };
        match panel.prepare_packet(import, cx) {
            Ok(preview) => {
                panel.preview = Some(preview);
                panel.error = None;
                panel.focus.focus(window, cx);
            }
            Err(error) => panel.error = Some(error.to_string()),
        }
        cx.notify();
    }

    fn confirm_packet(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self
            .project_tasks
            .as_mut()
            .filter(|p| !p.busy() && !p.dirty(cx))
        else {
            return;
        };
        let Some(preview) = &panel.preview else {
            return;
        };
        match preview.action {
            Direction::Import(version) => {
                let change = Change::Import(version, preview.packet.clone());
                self.persist_tasks(Some(change), window, cx);
            }
            Direction::Export => match preview.packet.encode() {
                Ok(encoded) => {
                    cx.write_to_clipboard(ClipboardItem::new_string(encoded));
                    self.task_intent(Intent::Close, false, window, cx);
                }
                Err(error) => {
                    panel.error = Some(error.to_string());
                    cx.notify();
                }
            },
        }
    }
}

impl TaskPanel {
    pub(super) fn can_share(&self, cx: &App) -> bool {
        self.board.is_some()
            && self.confirmation.is_none()
            && self.preview.is_none()
            && !self.busy()
            && !self.dirty(cx)
            && !self.editing_feedback
    }

    fn prepare_packet(&self, import: bool, cx: &App) -> Result<Preview, BoardError> {
        if import {
            let text = cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .ok_or(BoardError::InvalidPacket)?;
            let board = self.board.as_ref().ok_or(BoardError::Read)?;
            let packet = Packet::parse(&text)?;
            let version = packet.preview(board)?;
            let offset = board
                .tasks()
                .iter()
                .find(|task| Some(task.version()) == version)
                .map_or(0, |task| task.steps().len());
            Ok(Preview {
                packet,
                action: Direction::Import(version),
                offset,
            })
        } else {
            let task = self.selected_task().ok_or(BoardError::Conflict)?;
            Ok(Preview {
                packet: Packet::from_task(task)?,
                action: Direction::Export,
                offset: 0,
            })
        }
    }
}

impl Preview {
    pub(super) fn body(&self, cx: &App) -> AnyElement {
        let (heading, note) = match self.action {
            Direction::Export => (
                "Copy a task handoff",
                "Check the text for private details before copying. The packet excludes local approvals, model settings and build access.",
            ),
            Direction::Import(None) => (
                "Import a new task",
                "Review the source and the text. Importing saves a local task. You decide whether to run agents or approve it.",
            ),
            Direction::Import(Some(_)) => (
                "Update a local task",
                "Only the new steps shown below will be appended. Existing steps stay intact.",
            ),
        };
        div()
            .id("task-handoff-preview")
            .debug_selector(|| "task-handoff-preview".into())
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .w_full()
                    .p(px(20.))
                    .gap(px(12.))
                    .child(div().text_size(px(17.)).font_semibold().child(heading))
                    .child(div().text_color(cx.theme().muted_foreground).child(note))
                    .child(packet_contents(&self.packet, self.offset, cx)),
            )
            .into_any_element()
    }

    pub(super) fn footer(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let label = match self.action {
            Direction::Import(None) => "Import task",
            Direction::Import(Some(_)) => "Append steps",
            Direction::Export => "Copy packet",
        };
        h_flex()
            .justify_end()
            .gap(px(8.))
            .child(controls::button(
                "task-packet-cancel",
                "Cancel",
                false,
                true,
                cx,
                |main, window, cx| main.task_intent(Intent::Close, false, window, cx),
            ))
            .child(controls::button(
                "task-packet-confirm",
                label,
                true,
                true,
                cx,
                MainView::confirm_packet,
            ))
            .into_any_element()
    }
}

pub(in crate::app) fn packet_contents(packet: &Packet, offset: usize, cx: &App) -> AnyElement {
    let steps = packet
        .entries()
        .skip(offset)
        .enumerate()
        .map(|(i, (label, text))| (format!("{}  ·  v{}", label, (offset + i) / 3 + 1), text));
    v_flex()
        .min_w_0()
        .w_full()
        .gap(px(12.))
        .child(
            div()
                .text_size(px(12.))
                .text_color(cx.theme().muted_foreground)
                .child(format!(
                    "Task {}  ·  Revision {}  ·  {} new steps",
                    &packet.task_id()[..8],
                    &packet.revision_id()[..10],
                    packet.entries().len() - offset
                )),
        )
        .children(
            std::iter::once((String::from("Brief"), packet.brief()))
                .chain(steps)
                .map(|(title, body)| {
                    v_flex()
                        .w_full()
                        .min_w_0()
                        .gap(px(6.))
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .pt(px(10.))
                        .child(div().font_semibold().child(title))
                        .child(div().w_full().line_height(px(20.)).child(body.to_owned()))
                }),
        )
        .into_any_element()
}
