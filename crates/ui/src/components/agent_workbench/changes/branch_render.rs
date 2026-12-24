use super::*;
use super::{
    branches::{BranchPreview, BranchPreviewState},
    filters::{kind_label, path_matches, status_marker},
    review::comment_location,
    review_render::{review_button, review_progress},
};
use gpui_kit::ParentElement;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use magenta_core::{RepositoryBranchComparison, RepositoryBranchFile};

impl AgentWorkbench {
    pub(super) fn render_branch_changes(
        &self,
        status: Option<&RepositoryStatus>,
        view: &Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let review = &self.branch_review;
        if status.is_some_and(|status| status.unborn) {
            return Self::changes_message("Make a commit before comparing branches.", cx);
        }

        let mut content = v_flex().flex_1().min_h_0().gap(px(8.));
        if !review.branches.is_empty() {
            content = content.child(self.render_base_picker(view.clone(), cx));
        }
        if let Some(error) = &review.error {
            return content
                .child(Self::changes_message(error, cx))
                .into_any_element();
        }
        let Some(snapshot) = &review.changes else {
            let message = if review.refresh_task.is_some() {
                "Loading branch comparison…"
            } else {
                "No local branch is available for comparison."
            };
            return content
                .child(Self::changes_message(message, cx))
                .into_any_element();
        };

        content = content.child(self.render_branch_review_summary(
            snapshot.files.len(),
            view.clone(),
            cx,
        ));

        let query = self.change_query(cx);
        let matches = snapshot
            .files
            .iter()
            .filter(|file| {
                self.branch_filter.matches(None, file.kind)
                    && path_matches(
                        &file.path.to_string_lossy(),
                        file.original_path
                            .as_deref()
                            .map(Path::to_string_lossy)
                            .as_deref(),
                        &query,
                    )
            })
            .collect::<Vec<_>>();
        content = content.child(self.render_change_filters(
            view.clone(),
            matches.len(),
            snapshot.files.len(),
            cx,
        ));
        if matches.is_empty() {
            return content
                .child(Self::changes_message(
                    if snapshot.files.is_empty() {
                        "No committed changes since the merge base."
                    } else {
                        "No changed files match your filters."
                    },
                    cx,
                ))
                .into_any_element();
        }

        content
            .child(
                v_flex()
                    .id("branch-change-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .gap(px(2.))
                    .child(
                        div()
                            .px(px(4.))
                            .py(px(3.))
                            .text_size(px(10.))
                            .font_medium()
                            .text_color(cx.theme().muted_foreground)
                            .child("Committed changes"),
                    )
                    .children(matches.into_iter().map(|file| {
                        self.render_branch_row(file, &snapshot.comparison, view.clone(), cx)
                    })),
            )
            .into_any_element()
    }

    fn render_branch_review_summary(
        &self,
        total: usize,
        view: Entity<Self>,
        cx: &App,
    ) -> impl IntoElement {
        v_flex()
            .flex_none()
            .gap(px(5.))
            .when(total > 0, |panel| {
                panel.child(review_progress(
                    self.branch_review.reviewed.len(),
                    total,
                    cx,
                ))
            })
            .child(
                Button::new("open-pr-handoff")
                    .debug_selector(|| "open-pr-handoff".into())
                    .outline()
                    .xsmall()
                    .label("PR handoff")
                    .on_click(move |_, window, cx| {
                        view.update(cx, |workbench, cx| workbench.open_handoff(window, cx));
                    })
                    .map(|button| tabbable_button(button, true)),
            )
    }

    fn render_base_picker(&self, view: Entity<Self>, cx: &App) -> impl IntoElement {
        let branches = self.branch_review.branches.clone();
        let base = self.branch_review.base.clone();
        h_flex()
            .flex_none()
            .w_full()
            .gap(px(6.))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground)
                    .child("Base"),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Button::new("branch-base")
                        .track_focus(&self.branch_base_focus)
                        .debug_selector(|| "branch-base".into())
                        .outline()
                        .xsmall()
                        .w_full()
                        .label(base.as_deref().unwrap_or("Choose branch").to_owned())
                        .accessibility_label(format!(
                            "Local base branch, {}",
                            base.as_deref().unwrap_or("none selected")
                        ))
                        .dropdown_caret(true)
                        .dropdown_menu(move |mut menu, _, _| {
                            for branch in &branches {
                                let checked = Some(branch) == base.as_ref();
                                let view = view.clone();
                                let branch = branch.clone();
                                menu = menu.item(
                                    PopupMenuItem::new(branch.clone())
                                        .checked(checked)
                                        .on_click(move |_, _, cx| {
                                            view.update(cx, |workbench, cx| {
                                                workbench.select_branch_base(branch.clone(), cx);
                                            });
                                        }),
                                );
                            }
                            menu.max_w(px(320.)).scrollable(true)
                        }),
                ),
            )
    }

    fn render_branch_row(
        &self,
        file: &RepositoryBranchFile,
        comparison: &RepositoryBranchComparison,
        view: Entity<Self>,
        cx: &App,
    ) -> impl IntoElement {
        let selected = self
            .branch_review
            .preview
            .as_ref()
            .is_some_and(|preview| &preview.file == file && &preview.comparison == comparison);
        let path = file.path.to_string_lossy();
        let relative = file
            .path
            .parent()
            .map_or_else(String::new, |parent| parent.to_string_lossy().into_owned());
        let detail = file
            .original_path
            .as_ref()
            .map_or(relative, |original| format!("from {}", original.display()));
        let tooltip = file.original_path.as_ref().map_or_else(
            || path.to_string(),
            |original| format!("{} → {path}", original.display()),
        );
        let selector = format!("branch-change-{path}");
        let reviewed = self.branch_review.reviewed.contains(&file.path);
        let file = file.clone();
        let comparison = comparison.clone();
        Button::new(Arc::<Path>::from(file.path.as_path()))
            .debug_selector(|| selector)
            .ghost()
            .small()
            .w_full()
            .h(px(36.))
            .px(px(4.))
            .toggled(selected)
            .when(selected, |button| button.bg(cx.theme().sidebar_accent))
            .accessibility_label(format!(
                "{} {tooltip}, view committed diff{}",
                kind_label(file.kind),
                if reviewed { ", reviewed" } else { "" },
            ))
            .tooltip(tooltip)
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(7.))
                    .child(status_marker(file.kind, cx))
                    .when(reviewed, |row| {
                        row.child(
                            Icon::new(IconName::Check)
                                .xsmall()
                                .text_color(cx.theme().success),
                        )
                    })
                    .child(Self::render_change_name(&path, &detail, cx))
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .xsmall()
                            .text_color(cx.theme().muted_foreground),
                    ),
            )
            .on_click(move |_, window, cx| {
                view.update(cx, |workbench, cx| {
                    workbench.open_branch_diff(comparison.clone(), file.clone(), window, cx);
                });
            })
            .map(|button| tabbable_button(button, true))
    }

    pub(in crate::components::agent_workbench) fn render_branch_preview(
        &self,
        view: &Entity<Self>,
        cx: &App,
    ) -> Option<AnyElement> {
        if let Some(handoff) = self.render_handoff(view, cx) {
            return Some(handoff);
        }
        let preview = self.branch_review.preview.as_ref()?;
        let path = preview.file.path.to_string_lossy().into_owned();
        let merge_base = short_oid(&preview.comparison.merge_base_oid);
        let head = short_oid(&preview.comparison.head_oid);
        let comparison = format!(
            "{} · merge base {merge_base} → HEAD {head}",
            preview.comparison.base
        );
        let content = match &preview.state {
            BranchPreviewState::Loading => Self::render_loading_lines(cx, 8),
            BranchPreviewState::Ready(editor, _) => {
                Self::render_text_editor(editor, "Read-only committed branch diff", cx)
            }
            BranchPreviewState::Message(message) => Self::changes_message(message, cx),
        };
        let close = view.clone();

        Some(
            v_flex()
                .debug_selector(|| "branch-diff-preview".into())
                .size_full()
                .min_h_0()
                .min_w_0()
                .child(
                    v_flex()
                        .flex_none()
                        .gap(px(5.))
                        .py(px(8.))
                        .bg(cx.theme().secondary)
                        .px(px(12.))
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(
                            h_flex()
                                .gap(px(7.))
                                .child(
                                    Icon::new(gpui_kit::assets::IconName::GitBranch)
                                        .xsmall()
                                        .text_color(cx.theme().primary),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .text_size(px(11.))
                                        .text_color(cx.theme().secondary_foreground)
                                        .child("Committed branch diff"),
                                )
                                .child(
                                    Button::new("close-branch-diff")
                                        .debug_selector(|| "close-branch-diff".into())
                                        .ghost()
                                        .xsmall()
                                        .compact()
                                        .icon(IconName::Close)
                                        .accessibility_label("Close committed diff")
                                        .tooltip("Close committed diff")
                                        .on_click(move |_, window, cx| {
                                            close.update(cx, |workbench, cx| {
                                                workbench.close_branch_preview(window, cx);
                                            });
                                        })
                                        .map(|button| tabbable_button(button, true)),
                                ),
                        )
                        .child(
                            div()
                                .text_size(crate::components::visual::LABEL_SIZE)
                                .font_semibold()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(path),
                        )
                        .child(
                            div()
                                .text_size(crate::components::visual::CAPTION_SIZE)
                                .text_color(cx.theme().muted_foreground)
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(comparison),
                        )
                        .when_some(
                            self.render_branch_review_controls(preview, view, cx),
                            ParentElement::child,
                        )
                        .when_some(self.render_pending_comment(view, cx), ParentElement::child)
                        .when(!self.explorer_open, |header| {
                            header
                                .when_some(self.render_review_queue(view, cx), ParentElement::child)
                        }),
                )
                .child(div().flex_1().min_h_0().min_w_0().child(content))
                .into_any_element(),
        )
    }

    fn render_branch_review_controls(
        &self,
        preview: &BranchPreview,
        view: &Entity<Self>,
        cx: &App,
    ) -> Option<AnyElement> {
        if matches!(preview.state, BranchPreviewState::Loading)
            || self
                .branch_review
                .changes
                .as_ref()
                .is_none_or(|changes| changes.comparison != preview.comparison)
        {
            return None;
        }
        let marked = self.branch_review.reviewed.contains(&preview.file.path);
        let label = format!(
            "Branch {} at {}",
            preview.comparison.base,
            short_oid(&preview.comparison.head_oid),
        );
        let header = if let BranchPreviewState::Ready(editor, text) = &preview.state {
            let line = usize::try_from(editor.read(cx).cursor_position().line).unwrap_or(0);
            text.lines()
                .take(line.saturating_add(1))
                .filter(|line| line.starts_with("@@ "))
                .last()
        } else {
            None
        };
        let location = preview
            .file
            .path
            .to_str()
            .and_then(|path| comment_location(path, &label, header));
        let comparison = preview.comparison.clone();
        let file = preview.file.clone();
        let mark = view.clone();
        Some(
            h_flex()
                .flex_wrap()
                .gap(px(5.))
                .when(preview.reviewable, |actions| {
                    actions.child(review_button(marked, cx, move |_, _, cx| {
                        mark.update(cx, |workbench, cx| {
                            workbench.toggle_branch_review(&comparison, &file, cx);
                        });
                    }))
                })
                .when_some(location, |actions, location| {
                    actions.child(self.comment_button(location, view.clone()))
                })
                .into_any_element(),
        )
    }
}

fn short_oid(oid: &str) -> &str {
    oid.get(..8).unwrap_or(oid)
}
