use super::{
    review::{area_name, comment_location},
    *,
};

impl AgentWorkbench {
    pub(in crate::components::agent_workbench) fn render_worktree_review(
        &self,
        tab: &WorkbenchTab,
        view: &Entity<Self>,
        cx: &App,
    ) -> Option<AnyElement> {
        if self.section != WorkbenchSection::Changes
            || self.changes_view != ChangesView::WorkingTree
            || tab.mode != WorkbenchViewMode::Diff
        {
            return None;
        }
        let diff = tab.diff.as_ref()?;
        let snapshot = diff.repository_diff.as_ref()?;
        let marked = self.git_review.is_reviewed(snapshot);
        let review_view = view.clone();
        let selected_hunk = diff.selected_hunk;
        let header = diff
            .hunk_lines
            .get(selected_hunk)
            .and_then(|line| diff.raw.lines().nth(*line));
        let location = comment_location(&tab.path, area_name(snapshot.area), header);
        let can_mark = !snapshot.unified_diff.is_empty();
        let mark_snapshot = Arc::clone(snapshot);
        let buttons = h_flex()
            .flex_wrap()
            .gap(px(5.))
            .when(snapshot.hunk_staging, |buttons| {
                let view = view.clone();
                let snapshot = Arc::clone(snapshot);
                let label = match snapshot.area {
                    RepositoryDiffArea::Staged => "Unstage hunk",
                    RepositoryDiffArea::Unstaged => "Stage hunk",
                };
                buttons.child(
                    Button::new("move-reviewed-hunk")
                        .debug_selector(|| "move-reviewed-hunk".into())
                        .outline()
                        .xsmall()
                        .compact()
                        .label(label)
                        .accessibility_label(format!("{label} {}", selected_hunk + 1))
                        .disabled(
                            self.repository_operation.is_some()
                                || self.git_review.load_task.is_some(),
                        )
                        .on_click(move |_, window, cx| {
                            view.update(cx, |workbench, cx| {
                                workbench.move_reviewed_hunk(
                                    Arc::clone(&snapshot),
                                    selected_hunk,
                                    window,
                                    cx,
                                );
                            });
                        })
                        .map(|button| tabbable_button(button, true)),
                )
            })
            .when(can_mark, |buttons| {
                buttons.child(review_button(marked, move |_, _, cx| {
                    review_view.update(cx, |workbench, cx| {
                        workbench.toggle_worktree_review(Arc::clone(&mark_snapshot), cx);
                    });
                }))
            })
            .when_some(location, |buttons, location| {
                buttons.child(self.comment_button(location, view.clone()))
            });

        Some(
            v_flex()
                .flex_none()
                .gap(px(4.))
                .px(px(8.))
                .py(px(5.))
                .border_b_1()
                .border_color(cx.theme().border)
                .child(buttons)
                .when_some(
                    self.git_review.action_error.clone().or_else(|| {
                        (!self.explorer_open)
                            .then(|| self.repository_error.clone())
                            .flatten()
                    }),
                    |panel, error| {
                        panel.child(
                            div()
                                .text_size(px(11.))
                                .text_color(cx.theme().danger)
                                .child(error),
                        )
                    },
                )
                .when_some(self.render_pending_comment(view, cx), |panel, input| {
                    panel.child(input)
                })
                .when(!self.explorer_open, |panel| {
                    panel.when_some(self.render_review_queue(view, cx), |panel, queue| {
                        panel.child(queue)
                    })
                })
                .into_any_element(),
        )
    }

    pub(super) fn comment_button(&self, location: String, view: Entity<Self>) -> impl IntoElement {
        Button::new("write-review-comment")
            .debug_selector(|| "write-review-comment".into())
            .ghost()
            .xsmall()
            .compact()
            .label("Comment")
            .disabled(self.git_review.pending.is_some())
            .on_click(move |_, window, cx| {
                view.update(cx, |workbench, cx| {
                    workbench.start_review_comment(location.clone(), window, cx);
                });
            })
            .map(|button| tabbable_button(button, true))
    }

    pub(super) fn render_pending_comment(
        &self,
        view: &Entity<Self>,
        cx: &App,
    ) -> Option<AnyElement> {
        let pending = self.git_review.pending.as_ref()?;
        let save = view.clone();
        let cancel = view.clone();
        Some(
            v_flex()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(cx.theme().muted_foreground)
                        .child(pending.location.clone()),
                )
                .child(
                    h_flex()
                        .gap(px(4.))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .debug_selector(|| "review-comment-input".into())
                                .child(Input::new(&pending.input).small().appearance(false)),
                        )
                        .child(
                            Button::new("add-review-comment")
                                .debug_selector(|| "add-review-comment".into())
                                .primary()
                                .xsmall()
                                .label("Add")
                                .on_click(move |_, _, cx| {
                                    save.update(cx, |workbench, cx| {
                                        workbench.add_review_comment(cx)
                                    });
                                })
                                .map(|button| tabbable_button(button, true)),
                        )
                        .child(
                            Button::new("cancel-review-comment")
                                .ghost()
                                .xsmall()
                                .compact()
                                .icon(IconName::Close)
                                .accessibility_label("Cancel comment")
                                .on_click(move |_, _, cx| {
                                    cancel.update(cx, |workbench, cx| {
                                        workbench.git_review.pending = None;
                                        cx.notify();
                                    });
                                })
                                .map(|button| tabbable_button(button, true)),
                        ),
                )
                .when_some(pending.error, |input, error| {
                    input.child(
                        div()
                            .text_size(px(11.))
                            .text_color(cx.theme().danger)
                            .child(error),
                    )
                })
                .into_any_element(),
        )
    }

    pub(super) fn render_review_queue(&self, view: &Entity<Self>, cx: &App) -> Option<AnyElement> {
        let comments = &self.git_review.comments;
        if comments.is_empty() {
            return None;
        }
        let toggle = view.clone();
        let prepare = view.clone();
        Some(
            v_flex()
                .flex_none()
                .gap(px(4.))
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap(px(5.))
                        .child(
                            Button::new("show-review-comments")
                                .debug_selector(|| "show-review-comments".into())
                                .ghost()
                                .xsmall()
                                .compact()
                                .label(format!("Comments ({})", comments.len()))
                                .toggled(self.git_review.show_comments)
                                .on_click(move |_, _, cx| {
                                    toggle.update(cx, |workbench, cx| {
                                        workbench.git_review.show_comments =
                                            !workbench.git_review.show_comments;
                                        cx.notify();
                                    });
                                })
                                .map(|button| tabbable_button(button, true)),
                        )
                        .child(
                            Button::new("prepare-review-draft")
                                .debug_selector(|| "prepare-review-draft".into())
                                .outline()
                                .xsmall()
                                .compact()
                                .label("Draft feedback")
                                .disabled(self.git_review.pending.is_some())
                                .tooltip("Add all saved comments to the current chat draft")
                                .on_click(move |_, _, cx| {
                                    prepare.update(cx, |workbench, cx| {
                                        workbench.prepare_review_draft(cx)
                                    });
                                })
                                .map(|button| tabbable_button(button, true)),
                        ),
                )
                .when(self.git_review.show_comments, |panel| {
                    panel.child(
                        v_flex()
                            .id("review-comment-list")
                            .max_h(px(138.))
                            .overflow_y_scrollbar()
                            .children(comments.iter().enumerate().map(|(index, comment)| {
                                let view = view.clone();
                                h_flex()
                                    .gap(px(4.))
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .text_size(px(11.))
                                            .child(
                                                div()
                                                    .whitespace_nowrap()
                                                    .text_ellipsis()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(comment.location.clone()),
                                            )
                                            .child(div().child(comment.text.clone())),
                                    )
                                    .child(
                                        Button::new(("remove-review-comment", index))
                                            .ghost()
                                            .xsmall()
                                            .compact()
                                            .icon(IconName::Close)
                                            .accessibility_label("Remove review comment")
                                            .on_click(move |_, _, cx| {
                                                view.update(cx, |workbench, cx| {
                                                    if index < workbench.git_review.comments.len() {
                                                        workbench.git_review.comments.remove(index);
                                                        cx.notify();
                                                    }
                                                });
                                            })
                                            .map(|button| tabbable_button(button, true)),
                                    )
                            })),
                    )
                })
                .into_any_element(),
        )
    }
}

pub(super) fn review_button(
    marked: bool,
    click: impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    Button::new("mark-git-reviewed")
        .debug_selector(|| {
            if marked {
                "git-diff-reviewed"
            } else {
                "mark-git-reviewed"
            }
            .into()
        })
        .ghost()
        .xsmall()
        .compact()
        .icon(IconName::Check)
        .label(if marked { "Reviewed" } else { "Mark reviewed" })
        .accessibility_label(if marked {
            "Clear reviewed mark"
        } else {
            "Mark diff reviewed"
        })
        .toggled(marked)
        .on_click(click)
        .map(|button| tabbable_button(button, true))
}

pub(super) fn review_progress(reviewed: usize, total: usize, cx: &App) -> AnyElement {
    div()
        .debug_selector(|| "git-review-progress".into())
        .text_size(px(11.))
        .text_color(cx.theme().muted_foreground)
        .child(format!(
            "{reviewed} of {total} files reviewed · {} left",
            total.saturating_sub(reviewed)
        ))
        .into_any_element()
}
