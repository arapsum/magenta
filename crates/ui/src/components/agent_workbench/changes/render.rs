use super::filters::{kind_label, path_matches, status_marker};
use super::review_render::review_progress;
use super::*;
use crate::components::visual;
use magenta_core::RepositoryChange;

impl AgentWorkbench {
    pub(in crate::components::agent_workbench) fn render_changes(
        &self,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let status = self.repository_status.as_ref();
        let branch = status.map_or("HEAD", branch_label).to_owned();
        let refresh = view.clone();
        let pane = match (self.changes_view, status) {
            (ChangesView::WorkingTree, Some(status)) => {
                self.render_worktree_changes(status, view.clone(), cx)
            }
            (ChangesView::WorkingTree, None)
                if self.repository_loading && self.repository_error.is_none() =>
            {
                Self::render_loading_lines(cx, 5)
            }
            (ChangesView::WorkingTree, None) => {
                self.render_repository_unavailable(view.clone(), cx)
            }
            (ChangesView::Branch, status) => self.render_branch_changes(status, view, cx),
        };

        v_flex()
            .flex_1()
            .min_h_0()
            .gap(px(8.))
            .p(px(8.))
            .child(self.render_changes_view_picker(view, cx))
            .when(
                status.is_some() || self.changes_view == ChangesView::Branch,
                |panel| {
                    panel.child(
                        h_flex()
                            .flex_none()
                            .gap(px(5.))
                            .child(
                                Icon::new(gpui_kit::assets::IconName::GitBranch)
                                    .xsmall()
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(11.))
                                    .font_semibold()
                                    .child(branch),
                            )
                            .child(
                                Button::new("refresh-repository")
                                    .debug_selector(|| "refresh-repository".into())
                                    .ghost()
                                    .xsmall()
                                    .compact()
                                    .icon(IconName::RefreshCw)
                                    .accessibility_label("Refresh changes")
                                    .tooltip("Refresh changes")
                                    .on_click(move |_, _, cx| {
                                        refresh.update(cx, |workbench, cx| {
                                            workbench.repository_error = None;
                                            workbench.refresh_repository(cx);
                                            cx.notify();
                                        });
                                    })
                                    .map(|button| tabbable_button(button, true)),
                            ),
                    )
                },
            )
            .when_some(
                self.repository_error
                    .clone()
                    .filter(|_| status.is_some() && self.changes_view == ChangesView::WorkingTree),
                |pane, error| {
                    pane.child(
                        div()
                            .text_size(px(11.))
                            .text_color(cx.theme().danger)
                            .child(error),
                    )
                },
            )
            .when(self.explorer_open, |panel| {
                panel.when_some(self.render_review_queue(view, cx), |panel, queue| {
                    panel.child(queue)
                })
            })
            .child(pane)
            .into_any_element()
    }

    fn render_changes_view_picker(&self, view: &Entity<Self>, cx: &App) -> impl IntoElement {
        h_flex()
            .flex_none()
            .w_full()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(6.))
            .bg(visual::surface(visual::SurfaceLevel::Recessed, cx))
            .children(
                [
                    (
                        ChangesView::WorkingTree,
                        "changes-working-tree",
                        "Working tree",
                    ),
                    (ChangesView::Branch, "changes-branch", "Branch"),
                ]
                .into_iter()
                .map(|(mode, id, label)| {
                    let view = view.clone();
                    let active = mode == self.changes_view;
                    Button::new(id)
                        .debug_selector(|| id.into())
                        .ghost()
                        .xsmall()
                        .compact()
                        .flex_1()
                        .min_w_0()
                        .label(label)
                        .toggled(active)
                        .when(active, |button| {
                            button
                                .bg(cx.theme().tab_active)
                                .shadow(visual::elevation(visual::Elevation::Control, cx))
                                .text_color(cx.theme().foreground)
                        })
                        .on_click(move |_, _, cx| {
                            view.update(cx, |workbench, cx| workbench.show_changes_view(mode, cx));
                        })
                        .map(|button| tabbable_button(button, true))
                }),
            )
    }

    fn render_worktree_changes(
        &self,
        status: &RepositoryStatus,
        view: Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let query = self.change_query(cx);
        let mut staged = Vec::new();
        let mut unstaged = Vec::new();
        let mut staged_total = 0;
        let mut unstaged_total = 0;
        let mut count = 0;
        for change in &status.changes {
            staged_total += usize::from(change.staged.is_some());
            unstaged_total += usize::from(change.unstaged.is_some());
            if !path_matches(&change.path, change.original_path.as_deref(), &query) {
                continue;
            }
            let includes_staged = change.staged.is_some_and(|kind| {
                self.worktree_filter
                    .matches(Some(RepositoryDiffArea::Staged), kind)
            });
            let includes_unstaged = change.unstaged.is_some_and(|kind| {
                self.worktree_filter
                    .matches(Some(RepositoryDiffArea::Unstaged), kind)
            });
            if includes_staged {
                staged.push(change);
            }
            if includes_unstaged {
                unstaged.push(change);
            }
            count += usize::from(includes_staged || includes_unstaged);
        }

        let mut list = v_flex()
            .id("working-change-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .gap(px(8.));
        if count == 0 {
            let message = if staged_total + unstaged_total == 0 {
                "Working tree clean"
            } else {
                "No changed files match your filters."
            };
            list = list.child(Self::changes_message(message, cx));
        }
        if !staged.is_empty() {
            list = list.child(self.render_change_section(
                "Staged",
                &staged,
                staged_total,
                RepositoryDiffArea::Staged,
                &view,
                cx,
            ));
        }
        if !unstaged.is_empty() {
            list = list.child(self.render_change_section(
                "Unstaged",
                &unstaged,
                unstaged_total,
                RepositoryDiffArea::Unstaged,
                &view,
                cx,
            ));
        }
        if staged_total > 0 {
            list = list.child(self.render_commit_form(staged_total, view.clone(), cx));
        }

        v_flex()
            .flex_1()
            .min_h_0()
            .gap(px(8.))
            .when(!status.changes.is_empty(), |panel| {
                panel.child(review_progress(
                    status
                        .changes
                        .iter()
                        .filter(|change| self.git_review.file_reviewed(change))
                        .count(),
                    status.changes.len(),
                    cx,
                ))
            })
            .child(self.render_change_filters(view, count, status.changes.len(), cx))
            .child(list)
            .into_any_element()
    }

    pub(super) fn changes_message(message: &str, cx: &App) -> AnyElement {
        v_flex()
            .flex_1()
            .min_h(px(48.))
            .items_center()
            .justify_center()
            .p(px(10.))
            .text_size(px(12.))
            .text_center()
            .text_color(cx.theme().muted_foreground)
            .child(message.to_owned())
            .into_any_element()
    }

    fn render_repository_unavailable(&self, view: Entity<Self>, cx: &App) -> AnyElement {
        let message = self
            .repository_error
            .clone()
            .unwrap_or_else(|| "Repository status is unavailable.".to_owned());

        v_flex()
            .flex_1()
            .min_h_0()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .p(px(12.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_center()
                    .text_color(cx.theme().muted_foreground)
                    .child(message),
            )
            .child(
                Button::new("retry-repository-status")
                    .small()
                    .outline()
                    .label("Retry")
                    .on_click(move |_, _, cx| {
                        view.update(cx, |workbench, cx| {
                            workbench.refresh_repository(cx);
                        });
                    }),
            )
            .into_any_element()
    }

    fn render_change_section(
        &self,
        title: &'static str,
        changes: &[&RepositoryChange],
        total: usize,
        area: RepositoryDiffArea,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let paths = changes
            .iter()
            .map(|change| change.path.clone())
            .collect::<Vec<_>>();
        let mutate_all = Entity::clone(view);
        let stage = area == RepositoryDiffArea::Unstaged;
        let action = if stage { "Stage all" } else { "Unstage all" };

        v_flex()
            .gap(px(3.))
            .child(
                h_flex()
                    .h(px(23.))
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_semibold()
                            .child(format!("{title} · {total}")),
                    )
                    .when(changes.len() == total, |heading| {
                        heading.child(
                            Button::new(format!("mutate-all-{title}"))
                                .ghost()
                                .xsmall()
                                .label(action)
                                .disabled(self.repository_operation.is_some())
                                .on_click(move |_, _, cx| {
                                    mutate_all.update(cx, |workbench, cx| {
                                        workbench.mutate_repository_paths(paths.clone(), stage, cx);
                                    });
                                }),
                        )
                    }),
            )
            .children(
                changes
                    .iter()
                    .map(|change| self.render_change_row(change, area, Entity::clone(view), cx)),
            )
            .into_any_element()
    }

    fn render_commit_form(&self, staged_count: usize, view: Entity<Self>, cx: &App) -> AnyElement {
        let review_view = view.clone();
        let commit_view = view.clone();
        let cancel_view = view;
        let staged_files = if staged_count == 1 {
            "1 file".to_owned()
        } else {
            format!("{staged_count} files")
        };

        let mut form = v_flex()
            .gap(px(5.))
            .pt(px(5.))
            .border_t_1()
            .border_color(cx.theme().border)
            .child(Input::new(&self.commit_input).small().appearance(false))
            .when_some(self.commit_error.clone(), |this, error| {
                this.child(
                    div()
                        .text_size(px(10.))
                        .text_color(cx.theme().danger)
                        .child(error),
                )
            })
            .when_some(self.last_commit.clone(), |this, message| {
                this.child(
                    div()
                        .text_size(px(10.))
                        .text_color(cx.theme().success)
                        .child(message),
                )
            });

        if let Some(message) = &self.pending_commit {
            form = form
                .child(
                    div()
                        .text_size(px(10.))
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("Commit {staged_files} as “{message}”?")),
                )
                .child(
                    h_flex()
                        .justify_end()
                        .gap(px(6.))
                        .child(
                            Button::new("cancel-commit")
                                .ghost()
                                .small()
                                .label("Cancel")
                                .on_click(move |_, _, cx| {
                                    cancel_view.update(cx, |workbench, cx| {
                                        workbench.pending_commit = None;
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new("confirm-commit")
                                .primary()
                                .small()
                                .label("Commit")
                                .disabled(self.repository_operation.is_some())
                                .on_click(move |_, window, cx| {
                                    commit_view.update(cx, |workbench, cx| {
                                        workbench.commit_repository(window, cx);
                                    });
                                }),
                        ),
                );
        } else {
            form = form.child(
                Button::new("commit-staged")
                    .primary()
                    .small()
                    .label(format!("Review commit · {staged_files}"))
                    .disabled(self.repository_operation.is_some())
                    .on_click(move |_, _, cx| {
                        review_view.update(cx, |workbench, cx| {
                            workbench.prepare_commit(cx);
                        });
                    }),
            );
        }

        form.into_any_element()
    }

    fn render_change_row(
        &self,
        change: &RepositoryChange,
        area: RepositoryDiffArea,
        view: Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let area_kind = if area == RepositoryDiffArea::Staged {
            change.staged
        } else {
            change.unstaged
        };
        let path = change.path.clone();
        let open_path = path.clone();
        let mutate_path = path.clone();
        let open = view.clone();
        let mutate = view;
        let origin = match (
            self.run_changes.contains_key(&path),
            self.run_baseline.contains(&path),
        ) {
            (true, true) => Some("This run · pre-existing"),
            (true, false) => Some("This run"),
            (false, true) => Some("Pre-existing"),
            (false, false) => None,
        };
        let directory = path.rsplit_once('/').map_or("", |(directory, _)| directory);
        let detail = origin.unwrap_or(directory);
        let tooltip = change
            .original_path
            .as_ref()
            .map_or_else(|| path.clone(), |original| format!("{original} → {path}"));
        let (action_label, action_name, diff_area) = if area == RepositoryDiffArea::Staged {
            ("−", "Unstage", "staged")
        } else {
            ("+", "Stage", "working tree")
        };
        let selector = format!("view-change-{area:?}-{open_path}");
        let reviewed = self.git_review.area_reviewed(&path, area);

        h_flex()
            .w_full()
            .gap(px(3.))
            .child(
                Button::new(selector.clone())
                    .debug_selector(|| selector)
                    .ghost()
                    .small()
                    .flex_1()
                    .min_w_0()
                    .h(px(35.))
                    .px(px(4.))
                    .accessibility_label(format!(
                        "View {diff_area} change for {tooltip}, {}{}",
                        area_kind.map_or("Changed", kind_label),
                        if reviewed { ", reviewed" } else { "" },
                    ))
                    .tooltip(tooltip)
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .gap(px(7.))
                            .when_some(area_kind, |row, kind| row.child(status_marker(kind, cx)))
                            .when(reviewed, |row| {
                                row.child(
                                    Icon::new(IconName::Check)
                                        .xsmall()
                                        .text_color(cx.theme().success),
                                )
                            })
                            .child(Self::render_change_name(&path, detail, cx)),
                    )
                    .on_click(move |_, window, cx| {
                        open.update(cx, |workbench, cx| {
                            workbench.git_review.action_error = None;
                            workbench.open_repository_diff(open_path.clone(), area, window, cx);
                        });
                    })
                    .map(|button| tabbable_button(button, true)),
            )
            .child(
                Button::new(format!("mutate-change-{area:?}-{mutate_path}"))
                    .ghost()
                    .xsmall()
                    .label(action_label)
                    .accessibility_label(format!("{action_name} {mutate_path}"))
                    .disabled(self.repository_operation.is_some())
                    .on_click(move |_, _, cx| {
                        mutate.update(cx, |workbench, cx| {
                            workbench.mutate_repository_paths(
                                vec![mutate_path.clone()],
                                area == RepositoryDiffArea::Unstaged,
                                cx,
                            );
                        });
                    })
                    .map(|button| tabbable_button(button, self.repository_operation.is_none())),
            )
            .into_any_element()
    }

    pub(super) fn render_change_name(path: &str, detail: &str, cx: &App) -> impl IntoElement {
        let name = path.rsplit('/').next().unwrap_or(path).to_owned();
        v_flex()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_size(px(11.))
                    .font_medium()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(name),
            )
            .when(!detail.is_empty(), |name| {
                name.child(
                    div()
                        .text_size(px(10.))
                        .text_color(cx.theme().muted_foreground)
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(detail.to_owned()),
                )
            })
    }
}
