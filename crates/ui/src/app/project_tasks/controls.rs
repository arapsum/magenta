use super::*;
use crate::components::{tabbable_button, visual};
use gpui_kit::component::{
    Disableable as _,
    input::Textarea,
    menu::{DropdownMenu as _, PopupMenuItem},
};

pub(super) fn button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    enabled: bool,
    cx: &Context<'_, MainView>,
    action: impl Fn(&mut MainView, &mut Window, &mut Context<'_, MainView>) + 'static,
) -> AnyElement {
    named_button(id, label, label.into(), primary, enabled, cx, action)
}

fn named_button(
    id: &'static str,
    label: &'static str,
    name: SharedString,
    primary: bool,
    enabled: bool,
    cx: &Context<'_, MainView>,
    action: impl Fn(&mut MainView, &mut Window, &mut Context<'_, MainView>) + 'static,
) -> AnyElement {
    let button = Button::new(id)
        .small()
        .label(label)
        .debug_selector(move || id.into())
        .accessibility_id(id)
        .accessibility_label(name)
        .when(primary, Button::primary)
        .when(!primary, Button::outline)
        .disabled(!enabled)
        .on_click(cx.listener(move |main, _, window, cx| action(main, window, cx)));
    tabbable_button(button, enabled)
        .raised(primary)
        .into_any_element()
}

impl TaskPanel {
    // Keep the active column's focus when both fold into one reading area.
    pub(super) fn detail_focus(&self, window: &Window) -> &FocusHandle {
        if self.review_reading.is_focused(window) {
            &self.review_reading
        } else {
            &self.reading
        }
    }

    pub(super) fn detail_keys(
        &self,
        panel: gpui_kit::Stateful<gpui_kit::Div>,
        split: bool,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        if self.selected.is_none() || self.preview.is_some() || self.confirmation.is_some() {
            return panel;
        }
        let focus = self.focus.clone();
        let reading = self.reading.clone();
        let reviewer = self.review_reading.clone();
        let plan = self.scroll.clone();
        let feedback = split.then(|| self.review_scroll.clone());
        panel.on_key_down(move |event, window, cx| {
            let scroll = if reviewer.is_focused(window) {
                feedback.as_ref().unwrap_or(&plan)
            } else if focus.is_focused(window) || reading.is_focused(window) {
                &plan
            } else {
                return;
            };
            let before = scroll.offset();
            visual::page_scroll(event, scroll, cx);
            if scroll.offset() != before {
                window.refresh();
            }
        })
    }

    pub(super) fn reading_area(
        area: gpui_kit::Stateful<gpui_kit::Div>,
        label: &'static str,
        scroll: &ScrollHandle,
        focus: &FocusHandle,
        cx: &App,
    ) -> impl IntoElement {
        use gpui_kit::base::TestSupportExt as _;
        use gpui_kit::component::scroll::{Scrollbar, ScrollbarMode};

        let ring = cx.theme().ring;
        area.role(Role::Group)
            .aria_label(label)
            .track_scroll(scroll)
            .overflow_y_scroll()
            .border_1()
            .border_color(cx.theme().transparent)
            .focus_visible(move |style| style.border_color(ring))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(Scrollbar::vertical(scroll).mode(ScrollbarMode::Always)),
            )
            .test_support()
            .track_focus(focus)
    }

    pub(super) fn editor(&self, cx: &App) -> impl IntoElement {
        let label = if self.editing_feedback {
            "What should change?"
        } else {
            "Task brief"
        };
        v_flex()
            .w_full()
            .gap(px(8.))
            .child(div().font_medium().child(if self.editing_feedback {
                self.decision_label("Feedback")
            } else {
                label.into()
            }))
            .child(
                div()
                    .debug_selector(|| "task-input".into())
                    .when(self.editing_feedback, |field| {
                        field
                            .capture_action(
                                |_: &gpui_kit::component::input::IndentInline, w, cx| {
                                    cx.stop_propagation();
                                    w.focus_next(cx);
                                },
                            )
                            .capture_action(
                                |_: &gpui_kit::component::input::OutdentInline, w, cx| {
                                    cx.stop_propagation();
                                    w.focus_prev(cx);
                                },
                            )
                    })
                    .child(
                        Textarea::new(&self.input)
                            .when(self.editing_feedback, |input| input.h(px(78.)))
                            .disabled(
                                self.confirmation.is_some()
                                    || (self.busy()
                                        && !(self.editing_feedback
                                            && (self.accepts_feedback()
                                                || self.saving_review().is_some()))),
                            )
                            .aria_label(label)
                            .rounded(visual::CONTROL_RADIUS)
                            .bg(visual::surface(visual::SurfaceLevel::Recessed, cx))
                            .shadow(visual::well_shadow(cx))
                            .w_full()
                            .text_size(px(14.))
                            .line_height(px(21.)),
                    ),
            )
            .when(self.input.read(cx).value().len() > 32 * 1024, |editor| {
                editor.child(
                    div()
                        .text_color(cx.theme().danger)
                        .child("Shorten this text to 32 KiB."),
                )
            })
    }

    fn picker(
        agent: usize,
        generation: &GenerationConfig,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let (id, role) = if agent == 0 {
            ("task-planner", "Planner")
        } else {
            ("task-reviewer", "Reviewer")
        };
        let label = format!("{} · {}", generation.model.0, generation.effort.label());
        let view = cx.entity();
        let selected = generation.clone();
        v_flex()
            .flex_1()
            .min_w(px(128.))
            .gap(px(3.))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .truncate()
                    .child(format!("{role} · {}", generation.effort.label())),
            )
            .child(
                Button::new(id)
                    .debug_selector(move || id.into())
                    .small()
                    .outline()
                    .w_full()
                    .accessibility_label(format!("{role} model and effort, {label}"))
                    .tooltip(label)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(generation.model.0.clone()),
                    )
                    .child(Icon::new(IconName::ChevronDown).xsmall())
                    .dropdown_menu(move |mut menu, window, cx| {
                        menu = menu.label(role).scrollable(true);
                        for model in view
                            .read(cx)
                            .models
                            .iter()
                            .filter(|model| model.provider == selected.provider)
                        {
                            for effort in model.available_efforts() {
                                let choice = run::configuration(model, effort);
                                menu = menu.item(
                                    PopupMenuItem::new(format!(
                                        "{} · {}",
                                        model.display_name,
                                        effort.label()
                                    ))
                                    .checked(choice == selected)
                                    .on_click(
                                        window.listener_for(&view, move |main, _, _, cx| {
                                            if let Some(panel) =
                                                main.project_tasks.as_mut().filter(|p| !p.busy())
                                                && let Some(agents) = &mut panel.agents
                                            {
                                                agents[agent] = choice.clone();
                                                panel.error = None;
                                                cx.notify();
                                            }
                                        }),
                                    ),
                                );
                            }
                        }
                        menu
                    })
                    .anchor(gpui_kit::Anchor::BottomLeft),
            )
            .into_any_element()
    }

    fn launch(&self, task: &ProjectTask, cx: &Context<'_, MainView>) -> AnyElement {
        let review = task.stage() == Stage::NeedsReview;
        let label = if review {
            "Run review"
        } else if task.steps().is_empty() {
            "Plan & review"
        } else {
            "Revise & review"
        };
        let Some(agents) = &self.agents else {
            return div()
                .child("Connect a model and reopen project tasks to run agents.")
                .into_any_element();
        };
        let scope = if review {
            "1 request · Brief, owner feedback and plan only"
        } else if task.steps().is_empty() {
            "2 requests · The planner receives your brief. The reviewer also gets the plan."
        } else {
            "2 requests · The planner revises using your feedback and the last review."
        };
        v_flex()
            .w_full()
            .gap(px(10.))
            .child(
                h_flex()
                    .w_full()
                    .items_end()
                    .flex_wrap()
                    .gap(px(10.))
                    .when(!review, |row| row.child(Self::picker(0, &agents[0], cx)))
                    .child(Self::picker(1, &agents[1], cx))
                    .child(button(
                        "task-run",
                        label,
                        true,
                        true,
                        cx,
                        |main, window, cx| main.start_task_stage(false, window, cx),
                    )),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(scope),
            )
            .into_any_element()
    }

    fn confirmation(&self, intent: Intent, cx: &Context<'_, MainView>) -> AnyElement {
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
            _ => ("Discard unsaved work on this task?".to_owned(), "Discard"),
        };
        actions()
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

    fn save_input(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let feedback = self.editing_feedback;
        let value = self.input.read(cx).value();
        let enabled = (!feedback || self.accepts_feedback())
            && !value.trim().is_empty()
            && value.len() <= 32 * 1024;
        let label = if feedback {
            "Save feedback"
        } else {
            "Create task"
        };
        v_flex()
            .gap(px(12.))
            .w_full()
            .when(feedback, |column| column.child(self.editor(cx)))
            .child(
                actions()
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(100.))
                            .text_size(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .map(|label| {
                                if let Some(id) = self.saving_review() {
                                    label.child(Self::review_progress(id, cx))
                                } else if let Some(id) = self.unsaved_review() {
                                    label.child(format!("Resolve review #{id} first"))
                                } else if feedback && !self.accepts_feedback() {
                                    label.child("Plan changed")
                                } else {
                                    label.child("Saves locally · No requests")
                                }
                            }),
                    )
                    .when(feedback, |row| {
                        row.child(button(
                            "task-cancel-feedback",
                            "Cancel",
                            false,
                            self.saving.is_none(),
                            cx,
                            |main, window, cx| {
                                if let Some(panel) = &mut main.project_tasks {
                                    panel.editing_feedback = false;
                                    panel
                                        .input
                                        .update(cx, |input, cx| input.set_value("", window, cx));
                                    panel.focus.focus(window, cx);
                                    cx.notify();
                                }
                            },
                        ))
                    })
                    .child(button(
                        "task-save",
                        label,
                        true,
                        enabled,
                        cx,
                        |main, window, cx| {
                            main.save_task_input(window, cx);
                        },
                    )),
            )
            .into_any_element()
    }

    pub(super) fn background_button(cx: &Context<'_, MainView>) -> AnyElement {
        button(
            "task-minimize",
            "Run in background",
            false,
            true,
            cx,
            MainView::minimize_task,
        )
    }

    pub(super) fn stop_button(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let name = self.running_task().map_or_else(
            || "Stop".into(),
            |t| format!("Stop task #{}", t.id()).into(),
        );
        named_button(
            "task-stop",
            "Stop",
            name,
            false,
            true,
            cx,
            |main, window, cx| {
                if let Some(panel) = &mut main.project_tasks {
                    panel.stop();
                    if panel.editing_feedback {
                        panel.input.focus_handle(cx).focus(window, cx);
                    }
                    cx.notify();
                }
            },
        )
    }

    pub(super) fn decision_label(&self, action: &'static str) -> SharedString {
        self.selected.map_or_else(
            || action.into(),
            |id| format!("{action}, task #{id}, revision {}", self.revision + 1).into(),
        )
    }

    fn decision(&self, cx: &Context<'_, MainView>) -> AnyElement {
        actions()
            .when_some(self.selected.filter(|_| self.header_run()), |row, id| {
                row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_medium()
                        .child(format!("#{id}")),
                )
            })
            .child(named_button(
                "task-feedback",
                "Request changes",
                self.decision_label("Request changes"),
                false,
                self.accepts_feedback(),
                cx,
                |main, window, cx| {
                    if let Some(panel) =
                        main.project_tasks.as_mut().filter(|p| p.accepts_feedback())
                    {
                        panel.editing_feedback = true;
                        panel.input.focus_handle(cx).focus(window, cx);
                        cx.notify();
                    }
                },
            ))
            .child(named_button(
                "task-approve",
                "Approve plan",
                self.decision_label("Approve plan"),
                true,
                self.accepts_feedback(),
                cx,
                |main, window, cx| {
                    main.approve_task(window, cx);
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

    fn failed_review_controls(&self, cx: &Context<'_, MainView>) -> Option<AnyElement> {
        let id = self.unsaved_review()?;
        let view = cx.weak_entity();
        let stale = self
            .running_task()
            .is_some_and(|task| Some(task.version()) == self.conflict);
        Some(
            h_flex()
                .gap(px(6.))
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
                .when(!stale, |row| {
                    row.child(named_button(
                        "task-retry-save",
                        "Retry save",
                        format!("Retry save for review #{id}").into(),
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
                    "Discard review",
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

    pub(super) fn review_progress(id: u64, cx: &App) -> impl IntoElement {
        div()
            .id("task-saving-review")
            .role(Role::Status)
            .text_color(cx.theme().muted_foreground)
            .child(format!("Saving review #{id}…"))
    }

    fn storage_status(&self, cx: &Context<'_, MainView>) -> AnyElement {
        if let Some(id) = self.saving_review() {
            return Self::review_progress(id, cx).into_any_element();
        }
        if self.saving.is_some() {
            return div()
                .id("task-progress")
                .role(Role::Status)
                .child(if self.board.is_none() {
                    "Opening project tasks…"
                } else {
                    "Saving locally…"
                })
                .into_any_element();
        }
        button(
            "task-reload",
            "Try again",
            false,
            true,
            cx,
            |main, window, cx| {
                main.persist_tasks(None, window, cx);
            },
        )
    }

    pub(super) fn footer(&self, cx: &Context<'_, MainView>) -> AnyElement {
        if let Some(intent) = self.confirmation {
            return self.confirmation(intent, cx);
        }
        if self.editing_feedback && self.saving_review().is_some() {
            return self.save_input(cx);
        }
        if self.saving.is_some() || self.board.is_none() {
            return self.storage_status(cx);
        }
        if let Some(preview) = &self.preview {
            return preview.footer(cx);
        }
        if self.editing_feedback && !self.run_selected() {
            return self.save_input(cx);
        }
        if let Some(run) = &self.run {
            if run.active() {
                let status = self.running_task().map_or_else(
                    || run.answer.status.label().to_owned(),
                    |t| format!("#{} · {}", t.id(), run.answer.status.label()),
                );
                let running = actions()
                    .child(
                        div()
                            .id("task-progress")
                            .role(Role::Status)
                            .flex_1()
                            .child(status),
                    )
                    .child(Self::background_button(cx))
                    .child(self.stop_button(cx))
                    .into_any_element();
                if !self.on_board() && self.accepts_feedback() {
                    return v_flex()
                        .gap(px(8.))
                        .child(running)
                        .child(self.decision(cx))
                        .into_any_element();
                }
                return running;
            }
            if let Some(controls) = self.failed_review_controls(cx) {
                return controls;
            }
            if run.unsaved() {
                return button(
                    "task-retry-save",
                    "Retry save",
                    true,
                    true,
                    cx,
                    |main, window, cx| {
                        main.save_contribution(window, cx);
                    },
                );
            }
        }
        let Some(task) = self.selected_task() else {
            return self.save_input(cx);
        };
        if self.revision != self.latest() {
            return button(
                "task-latest",
                "Back to latest",
                false,
                true,
                cx,
                |main, _, cx| {
                    if let Some(panel) = &mut main.project_tasks {
                        panel.set_revision(panel.latest(), cx);
                    }
                },
            );
        }
        match task.stage() {
            Stage::NeedsPlan | Stage::NeedsReview => self.launch(task, cx),
            Stage::NeedsDecision if self.editing_feedback => self.save_input(cx),
            Stage::NeedsDecision => self.decision(cx),
            Stage::Approved => Self::approved(cx),
        }
    }

    fn approved(cx: &Context<'_, MainView>) -> AnyElement {
        actions()
            .child(
                div()
                    .flex_1()
                    .min_w(px(120.))
                    .text_color(cx.theme().muted_foreground)
                    .child("Review the draft before sending."),
            )
            .child(button(
                "task-agent",
                "Run with agent…",
                false,
                true,
                cx,
                MainView::delegate_task,
            ))
            .child(button(
                "task-queue",
                "Build queue",
                false,
                true,
                cx,
                |main, window, cx| {
                    if let Some(panel) = main
                        .project_tasks
                        .as_ref()
                        .filter(|panel| panel.can_share(cx))
                        && let Some(task) = panel
                            .selected_task()
                            .filter(|task| task.stage() == Stage::Approved)
                    {
                        main.open_task_queue(panel.origin.1.clone(), task.clone(), window, cx);
                    }
                },
            ))
            .child(button(
                "task-draft",
                "Add to project draft",
                true,
                true,
                cx,
                MainView::draft_approved_task,
            ))
            .into_any_element()
    }
}

fn actions() -> gpui_kit::Div {
    h_flex()
        .w_full()
        .items_center()
        .justify_end()
        .flex_wrap()
        .gap(px(8.))
}
