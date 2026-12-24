use super::*;
use diffs::File;
use gpui_kit::uniform_list;
use magenta_application::rooms::{LineRange, ReviewFinding, SharedDiff};
use messages::Destination;

pub(super) fn range_text(text: &str, range: LineRange) -> Option<String> {
    let start = usize::try_from(range.start.checked_sub(1)?).ok()?;
    let count = usize::try_from(range.end.checked_sub(range.start)?)
        .ok()?
        .checked_add(1)?;
    let lines = text.lines().skip(start).take(count).collect::<Vec<_>>();
    (lines.len() == count).then(|| lines.join("\n"))
}

fn lines(range: LineRange) -> String {
    if range.start == range.end {
        format!("Line {}", range.start)
    } else {
        format!("Lines {}–{}", range.start, range.end)
    }
}

impl Live {
    pub(super) fn diff_review(
        &self,
        file: &File,
        diff: &SharedDiff,
        cx: &Context<'_, RoomWindow>,
    ) -> AnyElement {
        if diff.version != file.version {
            return hint(
                "A new version was published. Select the file again to review the latest diff.",
                cx,
            );
        }
        let can_review = self.snapshot.member.role.may_review();
        let range = file.range;
        let threads = self
            .snapshot
            .findings
            .iter()
            .filter(|f| f.task_id == diff.task_id && f.path == diff.path);
        let version = diff.version.chars().take(8).collect::<String>();
        v_flex()
            .w_full()
            .gap(px(10.))
            .child(
                div()
                    .font_medium()
                    .child(format!("{}  ·  {version}", diff.path)),
            )
            .child(hint(
                "Choose a diff line. Shift-click another line to select up to 128 lines.",
                cx,
            ))
            .child(file.line_list(false, cx))
            .when_some(range, |column, range| {
                let destination = Destination::Finding {
                    path: diff.path.clone(),
                    version: diff.version.clone(),
                    range,
                };
                column.child(
                    h_flex()
                        .w_full()
                        .gap(px(10.))
                        .flex_wrap()
                        .child(div().font_medium().child(lines(range)))
                        .when(can_review, |row| {
                            row.child(button(
                                "room-add-finding",
                                "Add finding",
                                true,
                                cx,
                                move |room, window, cx| {
                                    room.compose(destination.clone(), window, cx);
                                },
                            ))
                        }),
                )
            })
            .child(heading(format!("Threads  ·  {}", threads.clone().count())))
            .children(
                threads
                    .rev()
                    .map(|finding| self.thread(finding, can_review, cx)),
            )
            .into_any_element()
    }

    fn thread(
        &self,
        finding: &ReviewFinding,
        review: bool,
        cx: &Context<'_, RoomWindow>,
    ) -> AnyElement {
        let id = finding.id;
        let resolved = finding.resolved;
        let status = match (finding.outdated, resolved) {
            (true, true) => "Outdated · Resolved",
            (true, false) => "Outdated",
            (false, true) => "Resolved",
            (false, false) => "Open",
        };
        let label = format!(
            "{}  ·  {}  ·  {status}",
            self.identity(&finding.author),
            lines(finding.range)
        );
        let original = finding.original_version.chars().take(8).collect::<String>();
        let range = finding.range;
        section(cx)
            .child(div().font_medium().child(label))
            .child(hint(
                format!("Originally {} on {original}", lines(finding.original_range)),
                cx,
            ))
            .child(div().child(finding.text.clone()))
            .children(finding.replies.iter().map(|reply| {
                v_flex()
                    .pl(px(12.))
                    .border_l_2()
                    .border_color(cx.theme().border)
                    .child(hint(self.identity(&reply.author), cx))
                    .child(reply.text.clone())
            }))
            .child(
                h_flex()
                    .gap(px(8.))
                    .flex_wrap()
                    .when(!finding.outdated, |row| {
                        row.child(button(
                            format!("room-jump-{id}"),
                            "Show lines",
                            false,
                            cx,
                            move |room, _, cx| {
                                if let Some(file) = room
                                    .live
                                    .as_mut()
                                    .and_then(|live| live.review.open.as_mut())
                                {
                                    file.range = Some(range);
                                    file.scroll.scroll_to_item(
                                        range.start.saturating_sub(1) as usize,
                                        gpui_kit::ScrollStrategy::Nearest,
                                    );
                                    cx.notify();
                                }
                            },
                        ))
                    })
                    .when(review, |row| {
                        row.child(button(
                            format!("room-comment-{id}"),
                            "Reply",
                            false,
                            cx,
                            move |room, window, cx| {
                                room.compose(Destination::Comment(id), window, cx);
                            },
                        ))
                        .child(button(
                            format!("room-resolve-{id}"),
                            if resolved { "Reopen" } else { "Resolve" },
                            false,
                            cx,
                            move |room, _, cx| {
                                room.publish(
                                    RoomAction::SetFindingResolved {
                                        finding_id: id,
                                        resolved: !resolved,
                                    },
                                    cx,
                                    |_| {},
                                );
                            },
                        ))
                    }),
            )
            .into_any_element()
    }
}

impl File {
    pub(super) fn line_list(&self, following: bool, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let view = cx.entity();
        let range = self.range;
        let version = self.version.clone();
        let scroll = self.scroll.0.borrow().base_handle.clone();
        let content = self.lines.clone();
        let id = if following {
            "room-follow-lines"
        } else {
            "room-lines"
        };
        let row_id = if following {
            "room-follow-line"
        } else {
            "room-line"
        };
        div()
            .relative()
            .w_full()
            .when(following, |pane| pane.flex_1().min_h_0())
            .when(!following, |pane| pane.h(px(228.)).flex_none())
            .rounded(px(8.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .overflow_hidden()
            .child(
                uniform_list(id, content.len(), move |rows, window, cx| {
                    rows.map(|index| {
                        let line = u32::try_from(index + 1).unwrap_or_default();
                        let selected = range.is_some_and(|r| (r.start..=r.end).contains(&line));
                        let text = &content[index];
                        let color = match text.as_bytes().first() {
                            Some(b'+') => cx.theme().success,
                            Some(b'-') => cx.theme().danger,
                            _ => cx.theme().foreground,
                        };
                        let version = version.clone();
                        h_flex()
                            .id((row_id, index))
                            .debug_selector(move || format!("{row_id}-{line}"))
                            .min_w(gpui_kit::relative(1.))
                            .h(px(22.))
                            .px(px(6.))
                            .gap(px(10.))
                            .items_center()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(12.))
                            .when(selected, |row| row.bg(cx.theme().magenta.opacity(0.16)))
                            .child(
                                div()
                                    .w(px(40.))
                                    .text_right()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(line.to_string()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .text_color(color)
                                    .child(text.clone()),
                            )
                            .when(!following, |row| {
                                row.cursor_pointer()
                                    .hover(|style| style.bg(cx.theme().magenta.opacity(0.08)))
                                    .on_click(window.listener_for(
                                        &view,
                                        move |room, event: &gpui_kit::ClickEvent, _, cx| {
                                            room.select_line(
                                                &version,
                                                line,
                                                event.modifiers().shift,
                                                cx,
                                            );
                                        },
                                    ))
                            })
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
                })
                .with_horizontal_sizing_behavior(
                    gpui_kit::ListHorizontalSizingBehavior::Unconstrained,
                )
                .with_width_from_item(self.widest)
                .track_scroll(&self.scroll)
                .size_full(),
            )
            .scrollbar(&scroll, gpui_kit::component::scroll::ScrollbarAxis::Both)
            .into_any_element()
    }
}

impl RoomWindow {
    fn select_line(&mut self, version: &str, line: u32, extend: bool, cx: &mut Context<'_, Self>) {
        let Some(file) = self
            .live
            .as_mut()
            .and_then(|l| l.review.open.as_mut())
            .filter(|f| f.version == version)
        else {
            return;
        };
        let start = file.range.filter(|_| extend).map_or(line, |r| r.start);
        if line.abs_diff(start) >= 128 {
            self.error = Some("Select up to 128 consecutive lines.".into());
        } else {
            file.range = Some(LineRange {
                start: start.min(line),
                end: start.max(line),
            });
            self.error = None;
        }
        cx.notify();
    }
}
