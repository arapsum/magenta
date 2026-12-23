use super::*;
use super::{
    branches::BranchPreviewState,
    filters::{kind_label, path_matches, status_marker},
};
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
            .accessibility_label(format!(
                "{} {tooltip}, view committed diff",
                kind_label(file.kind)
            ))
            .tooltip(tooltip)
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(7.))
                    .child(status_marker(file.kind, cx))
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
        view: Entity<Self>,
        cx: &App,
    ) -> Option<AnyElement> {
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
            BranchPreviewState::Ready(editor) => {
                Self::render_text_editor(editor, "Read-only committed branch diff", cx)
            }
            BranchPreviewState::Message(message) => Self::changes_message(message, cx),
        };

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
                                        .font_medium()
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
                                            view.update(cx, |workbench, cx| {
                                                workbench.close_branch_preview(window, cx);
                                            });
                                        })
                                        .map(|button| tabbable_button(button, true)),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_medium()
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(path),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(cx.theme().muted_foreground)
                                .whitespace_nowrap()
                                .text_ellipsis()
                                .child(comparison),
                        ),
                )
                .child(div().flex_1().min_h_0().min_w_0().child(content))
                .into_any_element(),
        )
    }
}

fn short_oid(oid: &str) -> &str {
    oid.get(..8).unwrap_or(oid)
}
