use gpui_kit::{
    AnyElement, Context, IntoElement,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex, v_flex,
    },
    div,
    prelude::*,
    px,
};
use magenta_application::task_queue::overlaps;
use magenta_core::{
    RepositoryBranchFile, RepositoryChangeKind,
    task_queue::{Item, Review, State},
};

use crate::components::tabbable_button;

use super::{QueueWindow, Screen, button, heading, hint, short_oid, test_status, value};

impl QueueWindow {
    pub(super) fn detail_page(&self, cx: &Context<'_, Self>) -> AnyElement {
        let Some(item) = self.item() else {
            return if self.board.is_some() {
                v_flex()
                    .gap(px(9.))
                    .p(px(18.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(px(10.))
                    .child(
                        Icon::new(IconName::ListTodo)
                            .size(px(24.))
                            .text_color(cx.theme().magenta),
                    )
                    .child(heading("Split the approved plan"))
                    .child(hint(
                        "Add work items with their acceptance checks and prerequisites.",
                        cx,
                    ))
                    .into_any_element()
            } else {
                div().into_any_element()
            };
        };
        let (status, color) = self.item_status(item, cx);
        v_flex()
            .gap(px(16.))
            .w_full()
            .child(
                v_flex()
                    .gap(px(5.))
                    .w_full()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(color)
                            .font_medium()
                            .child(status),
                    )
                    .child(heading(item.definition().title.clone()))
                    .when(!item.definition().instructions.is_empty(), |part| {
                        part.child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .child(item.definition().instructions.clone()),
                        )
                    }),
            )
            .when(!item.definition().prerequisites.is_empty(), |page| {
                page.child(self.dependencies(item, cx))
            })
            .when_some(item.state().claim(), |page, claim| {
                let start = short_oid(&claim.worktree.head.oid);
                let time =
                    chrono::DateTime::from_timestamp_millis(claim.claimed_at_ms).map(|time| {
                        time.with_timezone(&chrono::Local)
                            .format("%b %-d, %H:%M")
                            .to_string()
                    });
                let claimant = time.map_or_else(
                    || claim.claimant.clone(),
                    |time| format!("{} · {time}", claim.claimant),
                );
                page.child(
                    v_flex()
                        .gap(px(8.))
                        .rounded(px(8.))
                        .border_1()
                        .border_color(cx.theme().border)
                        .p(px(11.))
                        .child(value("Claimed by", claimant, cx))
                        .child(value(
                            "Worktree",
                            claim.worktree.destination.display().to_string(),
                            cx,
                        ))
                        .child(hint(
                            format!("{} · from {start}", claim.worktree.branch),
                            cx,
                        )),
                )
            })
            .child(self.detail_actions(item, cx))
            .when_some(item.state().review(), |page, review| {
                page.child(self.review_summary(item, review, cx))
            })
            .into_any_element()
    }

    fn dependencies(&self, item: &Item, cx: &Context<'_, Self>) -> AnyElement {
        let deps = item
            .definition()
            .prerequisites
            .iter()
            .filter_map(|id| self.queue()?.item(*id));
        v_flex()
            .gap(px(5.))
            .child(
                div()
                    .text_size(px(13.))
                    .font_medium()
                    .child("Prerequisites"),
            )
            .children(deps.map(|dep| {
                let (status, color) = self.item_status(dep, cx);
                h_flex()
                    .gap(px(8.))
                    .items_center()
                    .text_size(px(12.))
                    .child(div().flex_none().size(px(6.)).rounded_full().bg(color))
                    .child(div().child(dep.definition().title.clone()))
                    .child(div().text_color(cx.theme().muted_foreground).child(status))
            }))
            .into_any_element()
    }

    fn detail_actions(&self, item: &Item, cx: &Context<'_, Self>) -> AnyElement {
        let actions = h_flex().w_full().gap(px(8.)).flex_wrap();
        let actions = match item.state() {
            State::Unclaimed => actions.children(self.unclaimed_actions(item, cx)),
            State::Provisioning(_) => actions
                .child(self.action(
                    "queue-resume-claim",
                    "Resume setup",
                    true,
                    cx,
                    |view, window, cx| view.resume_claim(window, cx),
                ))
                .child(self.reclaim(item, cx)),
            State::Building(_) => actions
                .children(self.build_actions(cx))
                .child(self.reclaim(item, cx)),
            State::Reviewing(_, review) => actions
                .child(self.action(
                    "queue-record-test",
                    "Record test result",
                    false,
                    cx,
                    Self::edit_test,
                ))
                .child(button(
                    "queue-review-integration",
                    "Review integration",
                    true,
                    !self.busy() && review.tests_passed(),
                    cx,
                    |view, window, cx| view.review_integration(window, cx),
                ))
                .child(self.return_to_build(item, cx))
                .child(self.reclaim(item, cx)),
            State::Approved(..) => actions
                .children(self.approved_actions(cx))
                .child(self.return_to_build(item, cx)),
            State::Integrated(_, _, _, oid) => {
                actions.child(value("Project commit", oid.clone(), cx))
            }
        };
        v_flex().gap(px(10.)).child(actions)
            .when(matches!(item.state(), State::Building(_)), |page| {
                page.child(hint("Review agent edits in the build chat and commit the changes in the worktree before submitting.", cx))
            })
            .when(matches!(item.state(), State::Approved(..)), |page| {
                page.child(hint("Commit the approved patch in Project changes to release dependent work.", cx))
            })
            .into_any_element()
    }

    fn unclaimed_actions(&self, item: &Item, cx: &Context<'_, Self>) -> [AnyElement; 3] {
        let version = item.version();
        let ready = self
            .queue()
            .is_some_and(|queue| queue.unfinished_prerequisites(item).next().is_none());
        [
            button(
                "queue-claim",
                "Claim",
                true,
                !self.busy() && ready,
                cx,
                Self::claim_item,
            ),
            self.action("queue-edit-item", "Edit", false, cx, |view, window, cx| {
                view.edit_item(true, window, cx);
            }),
            self.action(
                "queue-remove-item",
                "Remove",
                false,
                cx,
                move |view, _, cx| {
                    view.screen = Screen::ConfirmRemove(version);
                    cx.notify();
                },
            ),
        ]
    }

    fn build_actions(&self, cx: &Context<'_, Self>) -> [AnyElement; 4] {
        [
            self.action(
                "queue-open-build",
                "Open build chat",
                true,
                cx,
                |view, window, cx| view.open_build(false, window, cx),
            ),
            self.action(
                "queue-agent",
                "Run with agent…",
                false,
                cx,
                |view, window, cx| view.delegate_build(window, cx),
            ),
            self.action(
                "queue-worktree-changes",
                "Worktree changes",
                false,
                cx,
                |view, window, cx| view.open_build(true, window, cx),
            ),
            self.action(
                "queue-submit",
                "Submit for review",
                false,
                cx,
                |view, window, cx| view.submit(window, cx),
            ),
        ]
    }

    fn approved_actions(&self, cx: &Context<'_, Self>) -> [AnyElement; 3] {
        [
            self.action(
                "queue-finish-integration",
                "Confirm project commit",
                true,
                cx,
                |view, window, cx| view.finish_integration(window, cx),
            ),
            self.action(
                "queue-project-changes",
                "Project changes",
                false,
                cx,
                |view, window, cx| view.open_original(window, cx),
            ),
            self.action(
                "queue-review-integration",
                "Review integration again",
                false,
                cx,
                |view, window, cx| view.review_integration(window, cx),
            ),
        ]
    }

    fn reclaim(&self, item: &Item, cx: &Context<'_, Self>) -> AnyElement {
        let version = item.version();
        self.action("queue-reclaim", "Reclaim", false, cx, move |view, _, cx| {
            view.screen = Screen::ConfirmReclaim(version);
            cx.notify();
        })
    }

    fn return_to_build(&self, item: &Item, cx: &Context<'_, Self>) -> AnyElement {
        let version = item.version();
        self.action(
            "queue-return-to-build",
            "Return to build",
            false,
            cx,
            move |view, _, cx| {
                view.screen = Screen::ConfirmReturnToBuild(version);
                cx.notify();
            },
        )
    }

    fn action(
        &self,
        id: &'static str,
        label: &'static str,
        primary: bool,
        cx: &Context<'_, Self>,
        action: impl Fn(&mut Self, &mut gpui_kit::Window, &mut Context<'_, Self>) + 'static,
    ) -> AnyElement {
        button(id, label, primary, !self.busy(), cx, action)
    }

    fn review_summary(&self, item: &Item, review: &Review, cx: &Context<'_, Self>) -> AnyElement {
        let test = review.test.as_ref();
        let (label, color) = test_status(test.map(|test| test.outcome), cx);
        v_flex()
            .gap(px(12.))
            .child(
                v_flex()
                    .gap(px(6.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(div().font_medium().child("Test result"))
                            .child(div().text_size(px(12.)).text_color(color).child(label)),
                    )
                    .child(hint(
                        format!("Worktree commit {}", short_oid(&review.tip)),
                        cx,
                    ))
                    .when_some(test, |row, test| {
                        row.child(
                            div()
                                .text_size(px(12.))
                                .font_family(cx.theme().mono_font_family.clone())
                                .child(test.command.clone()),
                        )
                        .when(!test.notes.is_empty(), |row| {
                            row.child(hint(test.notes.clone(), cx))
                        })
                    }),
            )
            .child(self.overlap_panel(cx))
            .child(self.changed_files(item, review, cx))
            .into_any_element()
    }

    pub(super) fn overlap_panel(&self, cx: &Context<'_, Self>) -> AnyElement {
        let Some(board) = &self.board else {
            return div().into_any_element();
        };
        let Some(item) = self.item() else {
            return div().into_any_element();
        };
        let Some(review) = item.state().review() else {
            return div().into_any_element();
        };
        let hits = overlaps(board, self.workflow.task_id(), item.id(), review);
        if hits.is_empty() || item.state().is_integrated() {
            return div().into_any_element();
        }
        v_flex()
            .gap(px(7.))
            .p(px(11.))
            .rounded(px(8.))
            .border_1()
            .border_color(cx.theme().warning.opacity(0.35))
            .bg(cx.theme().warning.opacity(0.07))
            .child(
                h_flex()
                    .gap(px(7.))
                    .items_center()
                    .text_color(cx.theme().warning)
                    .child(Icon::new(IconName::CircleAlert).size(px(14.)))
                    .child(div().font_medium().child("Overlapping paths")),
            )
            .children(hits.into_iter().map(|overlap| {
                let paths = overlap
                    .paths
                    .iter()
                    .take(10)
                    .map(|path| path.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ");
                let extra = overlap.paths.len().saturating_sub(10);
                v_flex()
                    .gap(px(3.))
                    .child(div().font_medium().text_size(px(12.)).child(overlap.title))
                    .child(hint(
                        if extra == 0 {
                            paths
                        } else {
                            format!("{paths} and {extra} more")
                        },
                        cx,
                    ))
            }))
            .into_any_element()
    }

    fn changed_files(&self, item: &Item, review: &Review, cx: &Context<'_, Self>) -> AnyElement {
        let version = item.version();
        let files = self
            .review_files
            .as_ref()
            .filter(|(shown, _)| *shown == version)
            .map(|(_, review)| &review.files);
        v_flex()
            .gap(px(7.))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().font_medium().flex_1().child("Changed paths"))
                    .when(files.is_none() && !item.state().is_integrated(), |row| {
                        row.child(button(
                            "queue-load-diffs",
                            "Load diffs",
                            false,
                            !self.busy(),
                            cx,
                            |view, window, cx| view.load_files(window, cx),
                        ))
                    }),
            )
            .when_some(files, |rows, files| {
                rows.children(
                    files
                        .iter()
                        .enumerate()
                        .map(|(index, file)| self.file_row(index, file, cx)),
                )
            })
            .when(files.is_none(), |rows| {
                rows.children(review.paths.iter().map(|path| {
                    div()
                        .text_size(px(12.))
                        .font_family(cx.theme().mono_font_family.clone())
                        .child(path.display().to_string())
                }))
            })
            .into_any_element()
    }

    fn file_row(
        &self,
        index: usize,
        file: &RepositoryBranchFile,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let path = file.path.display().to_string();
        let path = file
            .original_path
            .as_ref()
            .map_or_else(|| path.clone(), |old| format!("{} → {path}", old.display()));
        let change = match file.kind {
            RepositoryChangeKind::Added => "Added",
            RepositoryChangeKind::Deleted => "Deleted",
            RepositoryChangeKind::Renamed => "Renamed",
            _ => "Modified",
        };
        let file = file.clone();
        tabbable_button(
            Button::new(("queue-file", index))
                .ghost()
                .disabled(self.busy())
                .w_full()
                .accessibility_label(format!("{change} {path}"))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(11.))
                                .text_color(cx.theme().muted_foreground)
                                .child(change),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(cx.theme().mono_font_family.clone())
                                .text_size(px(12.))
                                .child(path),
                        ),
                )
                .on_click(
                    cx.listener(move |view, _, window, cx| view.preview(file.clone(), window, cx)),
                ),
            !self.busy(),
        )
        .into_any_element()
    }
}
