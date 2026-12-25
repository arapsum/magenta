//! Inspect Git status for the reviewed folder, including work from outside
//! the agent session. Opening a diff never sends file content to a provider.
use super::*;
use crate::app::commits::patch::PatchPreview;
use magenta_core::{RepositoryBranchDiff as Patch, RepositoryDiffArea as Area, RepositoryStatus};

pub(super) enum Review {
    Loading { _task: Task<()> },
    Files(RepositoryStatus),
    Diff(String, PatchPreview),
    Error(&'static str),
}

enum Snapshot {
    Status(RepositoryStatus),
    Patch(String, Patch),
}

const STATUS_ERROR: &str =
    "Can’t read Git status. Check that the working folder is a repository root.";
impl MainView {
    pub(super) fn read_agent_changes(
        &mut self,
        file: Option<(String, Area)>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(s) = self.coding_agents.current() else {
            return;
        };
        let Some(repository) = self.tabs.repository.clone() else {
            s.notice = Some("Git review is unavailable in this window.");
            cx.notify();
            return;
        };
        if !s.pending.is_empty() || s.confirm_end {
            return;
        }
        let id = s.id;
        let launch = s.launch.clone();
        let task = cx.spawn_in(window, async move |view, window| {
            let root = launch.folder().to_owned();
            let result = if !window
                .background_executor()
                .spawn(async move { launch.check().is_ok() })
                .await
            {
                Err("The checkout or executable changed. Reopen the project to review it.")
            } else if let Some((path, area)) = file {
                repository
                    .diff(root, path.clone(), area)
                    .await
                    .map(|diff| {
                        let patch = if diff.binary {
                            Patch::Binary
                        } else if diff.unified_diff.len() > 1024 * 1024 {
                            Patch::Oversized
                        } else {
                            Patch::Text(diff.unified_diff)
                        };
                        Snapshot::Patch(path, patch)
                    })
                    .map_err(|_| "Can’t load this diff. Refresh the changes and try again.")
            } else {
                repository
                    .status(root)
                    .await
                    .map(Snapshot::Status)
                    .map_err(|_| STATUS_ERROR)
            };
            _ = view.update_in(window, |main, window, cx| {
                let desk = &mut main.coding_agents;
                let visible = desk.visible() && desk.active == Some(id);
                if let Some(s) = desk.sessions.iter_mut().find(|s| s.id == id)
                    && matches!(s.review, Some(Review::Loading { .. }))
                {
                    // Constructing the patch viewer focuses its editor. A slow
                    // read must never steal focus from a different session.
                    if !visible {
                        s.review = None;
                        return;
                    }
                    s.review = Some(match result {
                        Ok(Snapshot::Status(status)) => Review::Files(status),
                        Ok(Snapshot::Patch(path, change)) => {
                            Review::Diff(path, PatchPreview::new(change, window, cx))
                        }
                        Err(error) => Review::Error(error),
                    });
                    cx.notify();
                }
            });
        });
        s.review = Some(Review::Loading { _task: task });
        cx.notify();
    }
}

impl Review {
    pub fn render(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let title = match self {
            Self::Diff(path, _) => path.clone(),
            Self::Files(status) => format!(
                "Git changes · {}",
                status.branch.as_deref().unwrap_or("Detached")
            ),
            _ => "Git changes".into(),
        };
        let bar = h_flex()
            .gap(px(6.))
            .px(px(10.))
            .py(px(8.))
            .flex_none()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_semibold()
                    .child(title),
            )
            .child(render::button(
                "agent-refresh",
                if matches!(self, Self::Diff(..)) {
                    "Files"
                } else {
                    "Refresh"
                },
                false,
                !matches!(self, Self::Loading { .. }),
                cx,
                |main, w, cx| main.read_agent_changes(None, w, cx),
            ))
            .child(render::button(
                "agent-return",
                "Back",
                false,
                true,
                cx,
                |main, w, cx| {
                    if let Some(s) = main.coding_agents.current() {
                        s.review = None;
                        s.focus(w, cx);
                        cx.notify();
                    }
                },
            ));
        let content = match self {
            Self::Loading { .. } => div()
                .p(px(12.))
                .child("Reading Git changes…")
                .into_any_element(),
            Self::Error(message) => div().p(px(12.)).child(*message).into_any_element(),
            Self::Diff(_, preview) => div()
                .debug_selector(|| "agent-diff".into())
                .flex_1()
                .min_h_0()
                .min_w_0()
                .child(preview.render(cx))
                .into_any_element(),
            Self::Files(status) => Self::files(status, cx),
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(bar)
            .child(content)
            .into_any_element()
    }

    fn files(status: &RepositoryStatus, cx: &Context<'_, MainView>) -> AnyElement {
        let mut list = v_flex()
            .id("agent-files")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(12.))
            .gap(px(6.));
        let info = if status.changes.is_empty() {
            "No working tree changes."
        } else {
            "Includes all edits in this working tree, including earlier changes."
        };
        list = list.child(div().text_color(cx.theme().muted_foreground).child(info));
        for (index, change) in status.changes.iter().take(500).enumerate() {
            for (area, kind, label) in [
                (Area::Unstaged, change.unstaged, "Unstaged"),
                (Area::Staged, change.staged, "Staged"),
            ] {
                let Some(kind) = kind else {
                    continue;
                };
                let path = change.path.clone();
                let button = Button::new((label, index))
                    .debug_selector(move || format!("agent-{label}-{index}").into())
                    .small()
                    .ghost()
                    .w_full()
                    .flex_none()
                    .accessibility_label(format!("{label} · {kind:?} · {path}"))
                    .child(div().flex_1().min_w_0().truncate().child(path.clone()))
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{label} · {kind:?}")),
                    )
                    .on_click(cx.listener(move |main, _, w, cx| {
                        main.read_agent_changes(Some((path.clone(), area)), w, cx);
                    }));
                list = list.child(tabbable_button(button, true));
            }
        }
        list.when(status.changes.len() > 500, |list| {
            list.child("Showing the first 500 files.")
        })
        .into_any_element()
    }
}
