//! Recovery must name the run independently of the plan open in the editor.
use super::controls::{actions, button, named_button};
use super::*;
use gpui_kit::component::tooltip::Tooltip;

impl TaskPanel {
    pub(super) fn task_error(error: &str, cx: &App) -> impl IntoElement {
        use gpui_kit::base::TestSupportExt as _;
        let message: SharedString = error.to_owned().into();
        div()
            .id("task-error")
            .debug_selector(|| "task-error".into())
            .aria_label(message.clone())
            .test_support()
            .role(Role::Alert)
            .flex_none()
            .px(px(18.))
            .py(px(6.))
            .text_color(cx.theme().danger)
            .child(message)
    }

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

    pub(super) fn cancel_feedback(
        &mut self,
        confirmed: bool,
        window: &mut Window,
        cx: &mut Context<'_, MainView>,
    ) {
        if !self.editing_feedback || self.saving.is_some() {
            return;
        }
        if !confirmed && !self.input.read(cx).value().is_empty() {
            self.confirmation = Some(Intent::DiscardFeedback);
        } else if !confirmed || self.confirmation == Some(Intent::DiscardFeedback) {
            self.confirmation = None;
            self.editing_feedback = false;
            self.decision_error = None;
            self.input
                .update(cx, |input, cx| input.set_value("", window, cx));
        }
        self.focus.focus(window, cx);
        cx.notify();
    }

    pub(super) fn confirmation(&self, intent: Intent, cx: &Context<'_, MainView>) -> AnyElement {
        let plan = self.run.as_ref().is_some_and(AgentRun::plan_conflict);
        let (message, label) = match intent {
            Intent::Delete => (
                "Delete this task and all its revisions?".to_owned(),
                "Delete task",
            ),
            Intent::DiscardResult(id) if plan => {
                (format!("Discard unsaved plan #{id}?"), "Discard plan")
            }
            Intent::DiscardResult(id) => (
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
            .when(matches!(intent, Intent::DiscardResult(_)), |v| {
                v.debug_selector(|| "task-confirm-review".into())
            })
            .child(div().flex_1().min_w(px(140.)).child(message))
            .child(button(
                "task-cancel",
                match intent {
                    Intent::DiscardResult(_) if plan => "Keep plan",
                    Intent::DiscardResult(_) => "Keep review",
                    Intent::DiscardFeedback => "Keep feedback",
                    _ => "Cancel",
                },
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

    // A second click on a decision must never hit Stop as the footer changes.
    pub(super) fn separate_run_controls(&self) -> bool {
        !self.run_selected() && (!self.on_board() || self.saving.is_some())
    }

    pub(super) fn saving_with_run(&self) -> bool {
        self.saving.is_some() && self.run.as_ref().is_some_and(AgentRun::active)
    }

    pub(super) fn review_controls(&self, cx: &Context<'_, MainView>) -> Option<AnyElement> {
        let run = self.run.as_ref()?;
        if run.active() && self.separate_run_controls() {
            return Some(
                h_flex()
                    .gap(px(6.))
                    .child(Self::background_button(cx))
                    .child(self.stop_button(cx))
                    .into_any_element(),
            );
        }
        if !self.editing_feedback || self.confirmation.is_some() || self.saving.is_some() {
            return None;
        }
        self.pending_result_controls(cx)
    }

    pub(super) fn pending_result_controls(&self, cx: &Context<'_, MainView>) -> Option<AnyElement> {
        let id = self.pending_result()?;
        let view = cx.weak_entity();
        let run = self.run.as_ref()?;
        let error = run.write_error;
        let (title, kind) = if run.plan_conflict() {
            ("Plan", "plan")
        } else {
            ("Review", "review")
        };
        let retry = if error.is_some() { "Retry" } else { "Save" };
        Some(
            h_flex()
                .gap(px(6.))
                .child(
                    div()
                        .font_medium()
                        .text_size(px(13.))
                        .child(format!("{title} #{id}")),
                )
                .child(
                    gpui_kit::component::clipboard::Clipboard::new("copy-other-review")
                        .value_fn(move |_, cx| {
                            view.read_with(cx, |main, _| {
                                main.project_tasks
                                    .as_ref()
                                    .filter(|panel| panel.pending_result() == Some(id))
                                    .and_then(|panel| panel.run.as_ref())
                                    .map(|run| SharedString::from(run.answer.text.clone()))
                            })
                            .ok()
                            .flatten()
                            .unwrap_or_default()
                        })
                        .accessibility_label(format!("Copy unsaved {kind} #{id}"))
                        .tooltip(format!("Copy unsaved {kind} #{id}")),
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
                    format!("Discard {kind} #{id}").into(),
                    false,
                    true,
                    cx,
                    move |main, window, cx| {
                        main.task_intent(Intent::DiscardResult(id), false, window, cx);
                    },
                ))
                .into_any_element(),
        )
    }
}
