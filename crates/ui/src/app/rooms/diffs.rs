//! Publish a single reviewed, project-relative Git diff. No checkout location
//! or repository handle is ever accepted from a room.
use super::*;
use magenta_application::rooms::{LineRange, SharedDiff};
use magenta_core::{RepositoryChange, RepositoryDiffArea};

#[derive(Default)]
pub(super) struct Review {
    pub open: Option<File>,
    publishing: Option<Publication>,
}

pub(super) struct File {
    pub path: String,
    pub version: String,
    pub range: Option<LineRange>,
    pub lines: std::sync::Arc<[SharedString]>,
    pub widest: Option<usize>,
    pub scroll: gpui_kit::UniformListScrollHandle,
}

impl File {
    pub(super) fn new(diff: &SharedDiff, range: Option<LineRange>) -> Self {
        let scroll = gpui_kit::UniformListScrollHandle::new();
        if let Some(lines) = range {
            scroll.scroll_to_item(
                lines.start.saturating_sub(1) as usize,
                gpui_kit::ScrollStrategy::Nearest,
            );
        }
        // Shared diff revisions are immutable. Reuse the text across scroll
        // frames and presence heartbeats instead of splitting it every time.
        let lines: std::sync::Arc<[SharedString]> = diff
            .text
            .lines()
            .map(|line| SharedString::from(line.to_owned()))
            .collect();
        let widest = lines
            .iter()
            .enumerate()
            .max_by_key(|(_, line)| line.chars().count())
            .map(|(index, _)| index);
        Self {
            lines,
            widest,
            path: diff.path.clone(),
            version: diff.version.clone(),
            range,
            scroll,
        }
    }
}

enum Publication {
    Choose(Vec<RepositoryChange>),
    Preview {
        diff: SharedDiff,
        expected: Option<String>,
    },
}

impl RoomWindow {
    fn choose_diff(&mut self, cx: &mut Context<'_, Self>) {
        let Some(repo) = self
            .local
            .main
            .upgrade()
            .and_then(|m| m.read(cx).tabs.repository.clone())
        else {
            self.error = Some("No local Git repository is available.".into());
            cx.notify();
            return;
        };
        let project = self.local.project.clone();
        self.work(
            cx,
            async move { Ok(repo.status(project).await) },
            |room, result, _| match result {
                Ok(status) => {
                    if let Some(live) = &mut room.live {
                        live.review.publishing = Some(Publication::Choose(status.changes));
                    }
                }
                Err(_) => room.error = Some("Couldn’t list Git changes for this project.".into()),
            },
        );
    }

    fn inspect_diff(&mut self, path: String, area: RepositoryDiffArea, cx: &mut Context<'_, Self>) {
        let Some(repo) = self
            .local
            .main
            .upgrade()
            .and_then(|m| m.read(cx).tabs.repository.clone())
        else {
            return;
        };
        let Some(task_id) = self.live.as_ref().and_then(|l| l.selected.clone()) else {
            return;
        };
        let project = self.local.project.clone();
        self.work(
            cx,
            async move {
                let result = repo.diff(project, path.clone(), area).await;
                Ok((result, path, RoomClient::new_request_id()?))
            },
            move |room, (result, path, version), _| {
                let Some(live) = &mut room.live else { return };
                let Ok(change) = result else {
                    room.error = Some("Couldn’t read this local diff.".into());
                    return;
                };
                let text = change.unified_diff;
                if change.binary
                    || text.trim().is_empty()
                    || text.len() > 128 * 1024
                    || text.lines().count() > 4096
                {
                    room.error =
                        Some("Choose a nonempty text diff up to 128 KiB and 4096 lines.".into());
                    return;
                }
                if change.path != path
                    || change.area != area
                    || magenta_core::handoff::sensitive(&text)
                    || magenta_core::handoff::sensitive(&path)
                {
                    room.error = Some(
                        "Check the selected file and remove sensitive text before sharing.".into(),
                    );
                    return;
                }
                let expected = live.diff(&path).map(|diff| diff.version.clone());
                let diff = SharedDiff {
                    task_id,
                    path,
                    version,
                    text,
                };
                live.review.publishing = Some(Publication::Preview { diff, expected });
            },
        );
    }

    fn publish_diff(&mut self, cx: &mut Context<'_, Self>) {
        let Some(live) = &self.live else { return };
        let Some(Publication::Preview { diff, expected }) = &live.review.publishing else {
            return;
        };
        let path = diff.path.clone();
        let action = RoomAction::PublishDiff {
            diff: diff.clone(),
            expected_version: expected.clone(),
        };
        self.publish(action, cx, move |live| {
            live.review.publishing = None;
            live.review.open = live.diff(&path).map(|diff| File::new(diff, None));
        });
    }
}

impl Live {
    pub(super) fn diff(&self, path: &str) -> Option<&SharedDiff> {
        self.snapshot
            .diffs
            .iter()
            .find(|d| Some(&d.task_id) == self.selected.as_ref() && d.path == path)
    }

    pub(super) fn review_page(&self, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let Some(task_id) = &self.selected else {
            return hint("Select a shared task to review changes.", cx);
        };
        if let Some(publication) = &self.review.publishing {
            return publication.render(cx);
        }
        let files = self.snapshot.diffs.iter().filter(|d| d.task_id == *task_id);
        let file = self
            .review
            .open
            .as_ref()
            .and_then(|open| self.diff(&open.path).map(|d| (open, d)));
        section(cx)
            .child(
                h_flex()
                    .gap(px(10.))
                    .justify_between()
                    .child(heading("Review changes"))
                    .when(self.snapshot.member.role.may_contribute(), |row| {
                        row.child(button(
                            "room-share-diff",
                            "Share Git diff",
                            false,
                            cx,
                            |room, _, cx| room.choose_diff(cx),
                        ))
                    }),
            )
            .when(files.clone().next().is_none(), |v| {
                v.child(hint(
                    "No shared changes yet. Publishing sends one reviewed text diff to the room.",
                    cx,
                ))
            })
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .children(files.enumerate().map(|(index, d)| {
                        let path = d.path.clone();
                        let label = if path.chars().count() > 42 {
                            format!(
                                "…{}",
                                path.chars()
                                    .skip(path.chars().count() - 41)
                                    .collect::<String>()
                            )
                        } else {
                            path.clone()
                        };
                        button(
                            format!("room-file-{index}"),
                            label,
                            file.is_some_and(|(_, current)| current.path == path),
                            cx,
                            move |room, _, cx| {
                                if let Some(live) = &mut room.live {
                                    live.review.open =
                                        live.diff(&path).map(|diff| File::new(diff, None));
                                    cx.notify();
                                }
                            },
                        )
                    })),
            )
            .when_some(file, |v, (open, diff)| {
                v.child(self.diff_review(open, diff, cx))
            })
            .into_any_element()
    }
}

impl Publication {
    fn render(&self, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let view = section(cx).child(
            h_flex()
                .gap(px(8.))
                .justify_between()
                .child(heading("Local Git changes"))
                .child(button(
                    "room-cancel-diff",
                    "Cancel",
                    false,
                    cx,
                    |room, _, cx| {
                        if let Some(live) = &mut room.live {
                            live.review.publishing = None;
                            room.error = None;
                            cx.notify();
                        }
                    },
                )),
        );
        match self {
            Self::Choose(changes) => view
                .child(hint("Choose one change to preview before sharing.", cx))
                .when(changes.is_empty(), |v| {
                    v.child("No changes in the checkout.")
                })
                .children(changes.iter().enumerate().map(|(i, change)| {
                    let staged = change.path.clone();
                    let unstaged = change.path.clone();
                    h_flex()
                        .gap(px(8.))
                        .w_full()
                        .child(div().flex_1().min_w_0().child(change.path.clone()))
                        .when(change.staged.is_some(), |row| {
                            row.child(button(
                                format!("room-staged-{i}"),
                                "Staged",
                                false,
                                cx,
                                move |room, _, cx| {
                                    room.inspect_diff(
                                        staged.clone(),
                                        RepositoryDiffArea::Staged,
                                        cx,
                                    );
                                },
                            ))
                        })
                        .when(change.unstaged.is_some(), |row| {
                            row.child(button(
                                format!("room-unstaged-{i}"),
                                "Unstaged",
                                false,
                                cx,
                                move |room, _, cx| {
                                    room.inspect_diff(
                                        unstaged.clone(),
                                        RepositoryDiffArea::Unstaged,
                                        cx,
                                    );
                                },
                            ))
                        })
                }))
                .into_any_element(),
            Self::Preview { diff, expected } => view
                .child(div().font_medium().child(diff.path.clone()))
                .child(hint(
                    "Check the full text for sensitive details. All current and future \
                     members can read this diff. Changing its version may mark existing \
                     threads outdated.",
                    cx,
                ))
                .child(
                    div()
                        .bg(cx.theme().popover)
                        .p(px(10.))
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(12.))
                        .child(diff.text.clone()),
                )
                .child(button(
                    "room-publish-diff",
                    if expected.is_some() {
                        "Publish new version"
                    } else {
                        "Publish diff"
                    },
                    true,
                    cx,
                    |room, _, cx| room.publish_diff(cx),
                ))
                .into_any_element(),
        }
    }
}
