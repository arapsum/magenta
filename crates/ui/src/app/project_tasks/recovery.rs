//! Recovery must name the run independently of the plan open in the editor.
use super::controls::{actions, button, named_button};
use super::*;
use gpui_kit::component::tooltip::Tooltip;

impl TaskPanel {
    pub(super) fn interruption(run: &AgentRun, cx: &App) -> impl IntoElement {
        let label = format!(
            "Review #{} paused. {} Return to the board to retry.",
            run.id,
            run.answer.status.label()
        );
        div()
            .id("task-interrupted")
            .debug_selector(|| "task-interrupted".into())
            .role(Role::Status)
            .aria_label(label.clone())
            .text_color(cx.theme().warning)
            .child(format!("#{} paused", run.id))
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
    }

    pub(super) fn confirmation(&self, intent: Intent, cx: &Context<'_, MainView>) -> AnyElement {
        let (message, label) = match intent {
            Intent::Delete => (
                "Delete this task and all its revisions?".to_owned(),
                "Delete task",
            ),
            Intent::DiscardReview(id) => (
                if self.editing_feedback {
                    format!("Discard unsaved review #{id}? Your feedback stays open.")
                } else {
                    format!("Discard unsaved review #{id}?")
                },
                "Discard review",
            ),
            _ if self.editing_feedback => (
                format!(
                    "Discard feedback for task #{}, revision {}?",
                    self.selected.unwrap_or_default(),
                    self.revision + 1
                ),
                "Discard feedback",
            ),
            _ => ("Discard unsaved work on this task?".to_owned(), "Discard"),
        };
        actions()
            .when(matches!(intent, Intent::DiscardReview(_)), |v| {
                v.debug_selector(|| "task-confirm-review".into())
            })
            .child(div().flex_1().min_w(px(140.)).child(message))
            .child(button(
                "task-cancel",
                "Cancel",
                false,
                true,
                cx,
                |main, window, cx| {
                    main.task_intent(Intent::Close, false, window, cx);
                },
            ))
            .child(button(
                "task-confirm",
                label,
                true,
                true,
                cx,
                move |main, window, cx| {
                    main.task_intent(intent, true, window, cx);
                },
            ))
            .into_any_element()
    }

    pub(super) fn review_controls(&self, cx: &Context<'_, MainView>) -> Option<AnyElement> {
        if !self.editing_feedback || self.confirmation.is_some() || self.saving.is_some() {
            return None;
        }
        let run = self.run.as_ref()?;
        if run.active() {
            return Some(
                h_flex()
                    .gap(px(6.))
                    .child(Self::background_button(cx))
                    .child(self.stop_button(cx))
                    .into_any_element(),
            );
        }
        self.failed_review_controls(cx)
    }

    pub(super) fn failed_review_controls(&self, cx: &Context<'_, MainView>) -> Option<AnyElement> {
        let id = self.unsaved_review()?;
        let view = cx.weak_entity();
        let error = self.run.as_ref()?.write_error;
        let retry = if error.is_some() { "Retry" } else { "Save" };
        Some(
            h_flex()
                .gap(px(6.))
                .child(
                    div()
                        .font_medium()
                        .text_size(px(13.))
                        .child(format!("Review #{id}")),
                )
                .child(
                    gpui_kit::component::clipboard::Clipboard::new("copy-other-review")
                        .value_fn(move |_, cx| {
                            view.read_with(cx, |main, _| {
                                main.project_tasks
                                    .as_ref()
                                    .filter(|panel| panel.unsaved_review() == Some(id))
                                    .and_then(|panel| panel.run.as_ref())
                                    .map(|run| SharedString::from(run.answer.text.clone()))
                            })
                            .ok()
                            .flatten()
                            .unwrap_or_default()
                        })
                        .accessibility_label(format!("Copy unsaved review #{id}"))
                        .tooltip(format!("Copy unsaved review #{id}")),
                )
                .when(error != Some(BoardError::Conflict), |row| {
                    row.child(named_button(
                        "task-retry-save",
                        retry,
                        if error.is_some() {
                            format!("Retry save for review #{id}").into()
                        } else {
                            format!("Save review #{id}").into()
                        },
                        false,
                        true,
                        cx,
                        |main, window, cx| {
                            if let Some(panel) =
                                main.project_tasks.as_ref().filter(|p| p.editing_feedback)
                            {
                                panel.input.focus_handle(cx).focus(window, cx);
                            }
                            main.save_contribution(window, cx);
                        },
                    ))
                })
                .child(named_button(
                    "task-discard-review",
                    "Discard…",
                    format!("Discard review #{id}").into(),
                    false,
                    true,
                    cx,
                    move |main, window, cx| {
                        main.task_intent(Intent::DiscardReview(id), false, window, cx);
                    },
                ))
                .into_any_element(),
        )
    }
}
