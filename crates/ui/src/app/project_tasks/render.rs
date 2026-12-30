use super::*;
use crate::components::visual::FloatingSurface as _;
use crate::components::{tabbable_button, visual};
use gpui_kit::{
    Pixels,
    assets::IconName as Glyph,
    component::{
        Disableable as _,
        clipboard::Clipboard,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
};

pub(super) fn title(task: &ProjectTask) -> String {
    task.brief()
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .take(100)
        .collect()
}

impl TaskPanel {
    pub(super) fn status(&self, task: &ProjectTask, cx: &App) -> (&'static str, gpui_kit::Hsla) {
        if self
            .run
            .as_ref()
            .is_some_and(|r| r.active() && r.owns(task))
        {
            return (
                if task.stage() == Stage::NeedsPlan {
                    "Planning…"
                } else {
                    "Reviewing…"
                },
                cx.theme().magenta,
            );
        }
        match task.stage() {
            Stage::NeedsPlan if task.steps().is_empty() => {
                ("Ready to plan", cx.theme().muted_foreground)
            }
            Stage::NeedsPlan => ("Changes requested", cx.theme().warning),
            Stage::NeedsReview => ("Ready for review", cx.theme().info),
            Stage::NeedsDecision => ("Your decision", cx.theme().magenta),
            Stage::Approved => ("Approved", cx.theme().success),
        }
    }

    pub(in crate::app) fn render(
        &self,
        width: Pixels,
        window: &Window,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let compact = width < px(780.);
        let has_tasks = self
            .board
            .as_ref()
            .is_some_and(|board| !board.tasks().is_empty());
        let board = self.on_board();
        let show_layout = self.board.is_some()
            && self.preview.is_none()
            && (width >= px(480.) || board || self.view.page == Page::Detail);
        let wide = width >= px(1260.)
            && MainView::content_size(window).height >= px(790.)
            && self.wide_board();
        let heading = wide && board;
        let inspect = wide && self.inspects_revision();
        let header =
            !heading && (width < px(480.) || (!board && !inspect) || self.saving_with_run());
        let panel = v_flex()
            .id("project-tasks")
            .debug_selector(|| "project-tasks".into())
            .track_focus(&self.focus)
            .key_context("ProjectTasks")
            .when(inspect || !board, |panel| self.detail_keys(panel, inspect))
            .on_action(cx.listener(|main, _: &DismissTasks, window, cx| {
                let intent = if main
                    .project_tasks
                    .as_ref()
                    .is_some_and(|p| p.view.page == Page::Detail)
                {
                    Intent::Board
                } else {
                    Intent::Close
                };
                main.task_intent(intent, false, window, cx);
            }))
            .role(Role::Group)
            .aria_label("Project tasks")
            .size_full()
            .min_w_0()
            .min_h_0()
            .bg(cx.theme().background)
            .overflow_hidden()
            .text_size(px(if wide { 16. } else { 13. }))
            .when(heading, |v| v.child(self.board_heading(cx)))
            .when(header, |v| v.child(self.header(compact, cx)))
            .when(show_layout && !heading, |panel| {
                panel.child(self.layout_bar(compact, width, inspect, cx))
            })
            .child(if inspect && !board {
                self.plan_inspector(false, cx)
            } else if board {
                if inspect {
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        .child(self.board_body(width, heading, cx))
                        .child(self.plan_inspector(true, cx))
                        .into_any_element()
                } else if self.inspects_revision() && width >= px(480.) {
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        .child(self.board_body(width, heading, cx))
                        .child(self.plan_summary(cx))
                        .into_any_element()
                } else {
                    self.board_body(width, heading, cx)
                }
            } else {
                let list = has_tasks
                    && width >= px(562.)
                    && self.preview.is_none()
                    && self.view.page == Page::List;
                self.detail(list, compact, self.detail_focus(window), cx)
            });
        panel.into_any_element()
    }

    fn detail(
        &self,
        show_list: bool,
        compact: bool,
        focus: &FocusHandle,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        h_flex()
            .items_stretch()
            .flex_1()
            .min_h_0()
            .w_full()
            .when(show_list, |row| row.child(self.list(compact, cx)))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when_some(
                        self.selected_task().filter(|_| {
                            self.preview.is_none() && !(compact && self.editing_feedback)
                        }),
                        |column, task| column.child(self.toolbar(task, compact, cx)),
                    )
                    .child(self.body(focus, cx))
                    .when_some(self.visible_error(), |column, error| {
                        column.child(Self::task_error(error, cx))
                    })
                    .child(self.task_footer(show_list, cx)),
            )
            .into_any_element()
    }

    pub(super) fn task_error(error: &str, cx: &App) -> impl IntoElement {
        div()
            .id("task-error")
            .debug_selector(|| "task-error".into())
            .role(Role::Alert)
            .flex_none()
            .px(px(18.))
            .py(px(6.))
            .text_color(cx.theme().danger)
            .child(error.to_owned())
    }

    pub(super) fn task_footer(&self, show_list: bool, cx: &Context<'_, MainView>) -> AnyElement {
        v_flex()
            .flex_none()
            .w_full()
            .px(px(18.))
            .py(px(if self.editing_feedback { 8. } else { 14. }))
            .border_t_1()
            .border_color(cx.theme().border)
            .rounded_br(px(13.))
            .when(!show_list, |footer| footer.rounded_bl(px(13.)))
            .bg(cx.theme().secondary)
            .child(self.footer(cx))
            .into_any_element()
    }

    fn header(&self, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let review = self.review_controls(cx);
        let actions = self.preview.is_none() && review.is_none();
        // Detail already identifies the project next to Back to board.
        let show_project = self.preview.is_some() || (!compact && self.view.page != Page::Detail);
        h_flex()
            .items_center()
            .gap(px(if compact { 4. } else { 10. }))
            .px(px(if compact { 8. } else { 16. }))
            .h(px(52.))
            .flex_none()
            .panel_header(cx)
            .child(
                Icon::new(Glyph::ListTodo)
                    .size(px(17.))
                    .text_color(cx.theme().magenta),
            )
            .when(!compact, |row| {
                row.child(
                    div()
                        .font_semibold()
                        .text_size(px(15.))
                        .child("Project tasks"),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(compact, gpui_kit::component::StyledExt::font_semibold)
                    .when(!compact, |label| {
                        label.text_color(cx.theme().muted_foreground)
                    })
                    .when(show_project, |label| {
                        label
                            .debug_selector(|| "task-header-project".into())
                            .child(self.project_label.clone())
                    }),
            )
            .children(review)
            .when(actions, |row| {
                row.child(controls::button(
                    "task-room",
                    if compact { "Room" } else { "Project room" },
                    false,
                    self.can_share(cx),
                    cx,
                    MainView::open_project_room,
                ))
                .child(controls::button(
                    "task-import",
                    "Import",
                    false,
                    self.can_share(cx),
                    cx,
                    |main, window, cx| main.preview_packet(true, window, cx),
                ))
            })
            .when(compact && actions, |row| {
                row.child(self.task_menu(cx)).child(self.new_button(cx))
            })
            .child(self.close_button(cx))
            .into_any_element()
    }

    pub(super) fn close_button(&self, cx: &Context<'_, MainView>) -> impl IntoElement {
        tabbable_button(
            Button::new("task-close")
                .debug_selector(|| "task-close".into())
                .ghost()
                .small()
                .icon(IconName::Close)
                .accessibility_label("Close project tasks")
                .tooltip(if self.busy() {
                    "Wait for saving or stop the active run first"
                } else {
                    "Close (Esc)"
                })
                .disabled(self.busy())
                .on_click(cx.listener(|main, _, window, cx| {
                    main.task_intent(Intent::Close, false, window, cx);
                })),
            !self.busy(),
        )
    }
    pub(super) fn new_button(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let enabled = (self.on_board() || self.selected.is_some()) && !self.busy();
        tabbable_button(
            Button::new("task-new")
                .debug_selector(|| "task-new".into())
                .small()
                .outline()
                .icon(IconName::Plus)
                .label("New task")
                .disabled(!enabled)
                .on_click(cx.listener(|main, _, window, cx| {
                    main.task_intent(Intent::New, false, window, cx);
                })),
            enabled,
        )
        .into_any_element()
    }

    pub(super) fn task_menu(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let view = cx.entity();
        Button::new("task-menu")
            .debug_selector(|| "task-menu".into())
            .small()
            .ghost()
            .icon(IconName::Ellipsis)
            .accessibility_label("Task actions")
            .tooltip("Task actions")
            .disabled(self.board.is_none() || self.saving.is_some())
            .dropdown_menu(move |mut menu, window, cx| {
                menu = menu.scrollable(true);
                if let Some(panel) = &view.read(cx).project_tasks
                    && let Some(board) = &panel.board
                {
                    let (label, intent) = if panel.on_board() {
                        ("List view", Intent::List)
                    } else {
                        ("Kanban board", Intent::Board)
                    };
                    if panel.allows(intent) {
                        menu = menu.item(PopupMenuItem::new(label).on_click(window.listener_for(
                            &view,
                            move |main, _, window, cx| {
                                main.task_intent(intent, false, window, cx);
                            },
                        )));
                    }
                    if panel.can_share(cx) {
                        menu =
                            menu.item(PopupMenuItem::new("Project room").on_click(
                                window.listener_for(&view, |main, _, w, cx| {
                                    main.open_project_room(w, cx);
                                }),
                            ))
                            .item(
                                PopupMenuItem::new("Import task").on_click(window.listener_for(
                                    &view,
                                    |main, _, w, cx| {
                                        main.preview_packet(true, w, cx);
                                    },
                                )),
                            );
                    }
                    for task in board.tasks().iter().rev() {
                        if !panel.allows(Intent::Select(task.id())) {
                            continue;
                        }
                        let id = task.id();
                        menu = menu.item(
                            PopupMenuItem::new(title(task))
                                .checked(panel.selected == Some(id))
                                .on_click(window.listener_for(
                                    &view,
                                    move |main, _, window, cx| {
                                        main.task_intent(Intent::Select(id), false, window, cx);
                                    },
                                )),
                        );
                    }
                }
                menu
            })
            .into_any_element()
    }

    fn list(&self, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let tasks = self.board.as_ref().map_or(&[][..], TaskBoard::tasks);
        v_flex()
            .w(px(if compact { 174. } else { 236. }))
            .h_full()
            .flex_none()
            .p(px(10.))
            .gap(px(10.))
            .border_r_1()
            .border_color(cx.theme().border)
            .rounded_bl(px(13.))
            .bg(visual::surface(visual::SurfaceLevel::Navigation, cx))
            .child(
                div()
                    .id("task-list")
                    .debug_selector(|| "task-list".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        v_flex()
                            .gap(px(4.))
                            .children(tasks.iter().rev().map(|task| self.task_item(task, cx))),
                    ),
            )
            .into_any_element()
    }

    fn task_item(&self, task: &ProjectTask, cx: &Context<'_, MainView>) -> AnyElement {
        let (label, color) = self.status(task, cx);
        let id = task.id();
        let selected = Some(id) == self.selected;
        let text = title(task);
        let enabled = !self.busy() && !selected;
        tabbable_button(
            Button::new(("task-item", id))
                .debug_selector(move || format!("task-item-{id}"))
                .accessibility_label(format!("{text}, {label}"))
                .ghost()
                .selected(selected)
                .when(selected, |button| {
                    button
                        .bg(cx.theme().sidebar_accent)
                        .text_color(cx.theme().sidebar_accent_foreground)
                        .shadow(vec![
                            gpui_kit::component::box_shadow(2., 0., 0., 0., cx.theme().magenta)
                                .inset(),
                        ])
                })
                .disabled(self.busy())
                .w_full()
                .h(px(58.))
                .px(px(10.))
                .child(
                    v_flex()
                        .w_full()
                        .min_w_0()
                        .gap(px(5.))
                        .child(div().w_full().truncate().font_medium().child(text))
                        .child(
                            h_flex()
                                .gap(px(7.))
                                .items_center()
                                .child(div().size(px(6.)).rounded_full().bg(color))
                                .child(
                                    div()
                                        .text_color(cx.theme().muted_foreground)
                                        .text_size(px(12.))
                                        .child(label),
                                ),
                        ),
                )
                .when(enabled, |button| {
                    button.on_click(cx.listener(move |main, _, window, cx| {
                        main.task_intent(Intent::Select(id), false, window, cx);
                    }))
                }),
            enabled,
        )
        .into_any_element()
    }

    fn toolbar(&self, task: &ProjectTask, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let latest = self.latest();
        let (label, color) = if self.revision == latest {
            self.status(task, cx)
        } else {
            ("Earlier revision", cx.theme().muted_foreground)
        };
        h_flex()
            .flex_none()
            .items_center()
            .flex_wrap()
            .gap(px(8.))
            .px(px(17.))
            .py(px(9.))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(div().text_color(color).font_semibold().child(label))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(if compact {
                        format!("·  #{}", task.id())
                    } else {
                        format!("·  #{}  ·  You own this task", task.id())
                    }),
            )
            .child(div().flex_1())
            .when(latest > 0, |row| {
                row.child(self.revision_button(false, cx))
                    .child(format!("v{} of {}", self.revision + 1, latest + 1))
                    .child(self.revision_button(true, cx))
            })
            .when(self.revision == latest, |row| {
                row.child(controls::button(
                    "task-handoff",
                    "Handoff",
                    false,
                    self.can_share(cx),
                    cx,
                    |main, window, cx| main.preview_packet(false, window, cx),
                ))
                .child(
                    Clipboard::new("task-copy")
                        .value(handoff_markdown(task))
                        .tooltip("Copy task summary as Markdown"),
                )
            })
            .child(tabbable_button(
                Button::new("task-delete")
                    .debug_selector(|| "task-delete".into())
                    .small()
                    .ghost()
                    .icon(Icon::new(Glyph::Trash))
                    .accessibility_label("Delete task")
                    .tooltip("Delete task")
                    .disabled(self.busy())
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.task_intent(Intent::Delete, false, window, cx);
                    })),
                !self.busy(),
            ))
            .into_any_element()
    }

    pub(super) fn revision_button(&self, next: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let (id, label, icon) = if next {
            ("task-next", "Next revision", IconName::ChevronRight)
        } else {
            ("task-previous", "Previous revision", IconName::ChevronLeft)
        };
        let revision = if next {
            self.revision + 1
        } else {
            self.revision.saturating_sub(1)
        };
        let enabled = revision != self.revision
            && revision <= self.latest()
            && self.saving.is_none()
            && !self.editing_feedback
            && !self.dirty(cx);
        tabbable_button(
            Button::new(id)
                .debug_selector(move || id.into())
                .ghost()
                .xsmall()
                .icon(icon)
                .accessibility_label(label)
                .tooltip(label)
                .disabled(!enabled)
                .on_click(cx.listener(move |main, _, _, cx| {
                    if let Some(panel) = &mut main.project_tasks
                        && enabled
                    {
                        panel.set_revision(revision, cx);
                    }
                })),
            enabled,
        )
        .into_any_element()
    }

    fn body(&self, focus: &FocusHandle, cx: &Context<'_, MainView>) -> AnyElement {
        if let Some(preview) = &self.preview {
            return preview.body(cx);
        }
        div()
            .id("task-body")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .px(px(20.))
                    .py(px(if self.editing_feedback { 6. } else { 20. }))
                    .gap(px(19.))
                    .when(self.board.is_some() && self.selected.is_none(), |body| {
                        body.child(
                            div()
                                .text_size(px(18.))
                                .font_semibold()
                                .child("New project task"),
                        )
                        .child(div().text_color(cx.theme().muted_foreground).child(
                            "Describe the goal, constraints and how you’ll know the work is done.",
                        ))
                        .child(self.editor(cx))
                        .child(Self::workflow(cx))
                    })
                    .when_some(self.selected_task(), |body, task| {
                        body.child(self.details(task, cx))
                    }),
            )
            .map(|area| {
                if self.selected.is_some() && self.confirmation.is_none() {
                    Self::reading_area(area, "Task details", &self.scroll, focus, cx)
                        .into_any_element()
                } else {
                    area.track_scroll(&self.scroll)
                        .overflow_y_scroll()
                        .vertical_scrollbar(&self.scroll)
                        .into_any_element()
                }
            })
    }

    fn workflow(cx: &App) -> AnyElement {
        v_flex().gap(px(8.))
            .child(h_flex().gap(px(8.)).items_center()
                .child(Icon::new(Glyph::Sparkles).size(px(15.)).text_color(cx.theme().magenta))
                .child("Planner").child(Icon::new(IconName::ChevronRight).xsmall())
                .child("Reviewer").child(Icon::new(IconName::ChevronRight).xsmall()).child("You"))
            .child(div().text_size(px(12.)).text_color(cx.theme().muted_foreground)
                .child("You choose when agents run. They get task text only, without files, tools or chat history."))
            .into_any_element()
    }

    fn details(&self, task: &ProjectTask, cx: &App) -> AnyElement {
        let older = self.revision != self.latest();
        let steps = self.current_steps();
        v_flex()
            .gap(px(18.))
            .w_full()
            .min_w_0()
            .child(
                div()
                    .debug_selector(|| "task-brief-title".into())
                    .font_semibold()
                    .text_size(px(16.))
                    .line_height(px(23.))
                    .child(task.brief().to_owned()),
            )
            .when_some(
                self.revision
                    .checked_mul(3)
                    .and_then(|start| start.checked_sub(1))
                    .and_then(|i| task.steps().get(i)),
                |column, feedback| {
                    if let Step::RequestChanges(text) = feedback {
                        column.child(Self::feedback(text, cx))
                    } else {
                        column
                    }
                },
            )
            .when(steps.is_empty() && self.run.is_none(), |column| {
                column.child(Self::workflow(cx))
            })
            .when_some(self.plan.as_ref(), |column, markdown| {
                column.child(Self::contribution("Planner", steps.first(), markdown, cx))
            })
            .when_some(self.review.as_ref(), |column, markdown| {
                column.child(Self::contribution("Reviewer", steps.get(1), markdown, cx))
            })
            .when_some(steps.get(2), |column, step| {
                if let Step::RequestChanges(text) = step {
                    column.child(Self::feedback(text, cx))
                } else {
                    column
                }
            })
            .when_some(
                self.run.as_ref().filter(|r| !older && r.owns(task)),
                |column, run| {
                    let role = if task.stage() == Stage::NeedsPlan {
                        "Planner"
                    } else {
                        "Reviewer"
                    };
                    column.child(
                        v_flex()
                            .gap(px(10.))
                            .w_full()
                            .child(Self::role(role, &run.answer.model, cx))
                            .when_some(run.answer.formatted.as_ref(), |section, body| {
                                section.child(body.render(cx))
                            })
                            .when(!run.active() && !run.unsaved(), |section| {
                                section.child(
                                    div()
                                        .id("task-interrupted")
                                        .role(Role::Status)
                                        .text_color(cx.theme().warning)
                                        .child(run.answer.status.label()),
                                )
                            }),
                    )
                },
            )
            .into_any_element()
    }

    fn feedback(text: &str, cx: &App) -> AnyElement {
        v_flex()
            .gap(px(6.))
            .pl(px(12.))
            .border_l_2()
            .border_color(cx.theme().magenta)
            .child(div().font_medium().child("Changes requested"))
            .child(text.to_owned())
            .into_any_element()
    }

    fn role(role: &'static str, model: &str, cx: &App) -> AnyElement {
        let glyph = if role == "Planner" {
            Glyph::ListTodo
        } else {
            Glyph::ListChecks
        };
        h_flex()
            .w_full()
            .items_center()
            .gap(px(8.))
            .border_t_1()
            .border_color(cx.theme().border)
            .pt(px(14.))
            .child(
                Icon::new(glyph)
                    .size(px(15.))
                    .text_color(cx.theme().magenta),
            )
            .child(div().font_semibold().child(role))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(model.to_owned()),
            )
            .into_any_element()
    }

    fn contribution(
        role: &'static str,
        step: Option<&Step>,
        body: &MessageMarkdown,
        cx: &App,
    ) -> AnyElement {
        let model = match step {
            Some(Step::Review(item) | Step::Plan(item))
                if item.generation.provider.0 == "handoff" =>
            {
                "Imported handoff".to_owned()
            }
            Some(Step::Review(item) | Step::Plan(item)) => format!(
                "{} · {} · {}",
                item.generation.provider.0,
                item.generation.model.0,
                item.generation.effort.label()
            ),
            _ => String::new(),
        };
        v_flex()
            .min_w_0()
            .w_full()
            .gap(px(10.))
            .child(Self::role(role, &model, cx))
            .child(body.render(cx))
            .into_any_element()
    }
}
