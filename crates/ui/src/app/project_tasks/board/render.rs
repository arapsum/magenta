use super::*;
use crate::components::motion;
use crate::components::visual::{SurfaceLevel, surface};
use gpui_kit::base::{ElementExt as _, TestSupportExt as _};

const INSET: Pixels = px(16.);
const GAP: Pixels = px(12.);
const MIN_LANE: Pixels = px(207.);

// Leave room for whole columns between the fixed panel margins.
fn lane_width(width: Pixels) -> Option<Pixels> {
    let available = width - INSET * 2.;
    if available >= MIN_LANE * 4. + GAP * 3. {
        None
    } else if available >= MIN_LANE * 3. + GAP * 2. {
        Some(((available - GAP * 2.) / 3.).floor())
    } else {
        Some(((available - GAP) / 2.).floor())
    }
}

impl TaskPanel {
    pub(in crate::app::project_tasks) fn layout_button(
        &self,
        board: bool,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let (id, label, icon, intent) = if board {
            ("task-board", "Kanban", Glyph::Kanban, Intent::Board)
        } else {
            ("task-list-view", "List", Glyph::List, Intent::List)
        };
        let active = self.on_board() == board;
        let enabled = !active && self.allows(intent) && self.saving.is_none();
        let button = Button::new(id)
            .debug_selector(move || id.into())
            .small()
            .ghost()
            .icon(Icon::new(icon))
            .label(label)
            .accessibility_label(if board { "Kanban board" } else { "Task list" })
            .selected(active)
            .disabled(!active && !enabled)
            .when(active, |button| {
                button
                    .bg(cx.theme().tab_active)
                    .text_color(cx.theme().foreground)
                    .shadow(visual::elevation(visual::Elevation::Control, cx))
            })
            .when(enabled, |button| {
                button.on_click(cx.listener(move |main, _, window, cx| {
                    main.task_intent(intent, false, window, cx);
                }))
            });
        tabbable_button(button, enabled)
    }

    fn detail_project(&self, width: Pixels) -> impl IntoElement {
        // Keep one shrinkable label while another task runs. The full
        // project name remains available to assistive technology.
        let name = self.project_label.clone();
        div()
            .id("task-detail-project")
            .debug_selector(|| "task-detail-project".into())
            .role(Role::Label)
            .aria_value(name.clone())
            .test_support()
            .max_w(width * 0.32)
            .min_w_0()
            .truncate()
            .font_semibold()
            .child(name)
    }

    fn back_to_board(&self, cx: &Context<'_, MainView>) -> impl IntoElement {
        tabbable_button(
            Button::new("task-back-board")
                .small()
                .ghost()
                .icon(IconName::ChevronLeft)
                .label("Back to board")
                .debug_selector(|| "task-back-board".into())
                .disabled(self.saving.is_some())
                .on_click(cx.listener(|main, _, window, cx| {
                    main.task_intent(Intent::Board, false, window, cx);
                })),
            self.saving.is_none(),
        )
    }

    // Lane counts describe the cards on screen. The open-plan total
    // describes actual work, which we cannot infer from an old revision.
    pub(in crate::app::project_tasks) fn open_plan_status(&self) -> String {
        let mut count = 0;
        for task in self.board.iter().flat_map(TaskBoard::tasks) {
            if !self.conflicts.is_empty() && self.outdated(task) {
                return "Board changed".into();
            }
            if task.stage() != Stage::Approved {
                count += 1;
            }
        }
        if count == 1 {
            "1 open plan".into()
        } else {
            format!("{count} open plans")
        }
    }

    pub(in crate::app::project_tasks) fn layout_bar(
        &self,
        compact: bool,
        width: Pixels,
        full_plan: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        if self.on_board() && width >= px(480.) {
            return self.context_header(width, cx);
        }
        let back = self.view.page == Page::Detail;
        let mut row = h_flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(if compact { 40. } else { 48. }))
            .px(px(16.))
            .border_b_1()
            .border_color(cx.theme().border);
        if back {
            row = row
                .child(self.back_to_board(cx))
                .child(self.detail_project(width));
        } else if !compact || width >= px(480.) {
            row = row.child(
                h_flex()
                    .gap(px(2.))
                    .p(px(3.))
                    .rounded(px(8.))
                    .bg(surface(SurfaceLevel::Recessed, cx))
                    .shadow(visual::well_shadow(cx))
                    .child(self.layout_button(false, cx))
                    .child(self.layout_button(true, cx)),
            );
        }
        if full_plan && let Some(id) = self.saving_review() {
            row = row.child(Self::review_progress(id, cx));
        } else if full_plan && let Some(actions) = self.pending_result_controls(cx) {
            row = row
                .when_some(self.visible_error(), |v, error| {
                    v.child(Self::task_error(error, cx))
                })
                .child(actions);
        } else if back
            && let Some(run) = self
                .run
                .as_ref()
                .filter(|run| run.interrupted() && !self.run_selected())
        {
            row = row.child(Self::interruption(run, cx));
        } else if back
            && self.header_run()
            && let Some(id) = self.running_id()
        {
            row = row
                .child(
                    div()
                        .id("task-running-indicator")
                        .debug_selector(|| "task-running-indicator".into())
                        .role(Role::Label)
                        .aria_value(format!("Running task #{id}"))
                        .flex_none()
                        .text_color(cx.theme().info)
                        .child(format!("Running #{id}")),
                )
                .when(full_plan, |row| {
                    row.child(Self::background_button(cx))
                        .child(self.stop_button(cx))
                });
        } else if compact && !back {
            row = row.child(
                div()
                    .debug_selector(|| "task-compact-project".into())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_medium()
                    .child(self.project_label.clone()),
            );
        }
        row.when(!back, |row| {
            row.child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(self.open_plan_status()),
            )
        })
        .when(
            self.on_board() && !Self::stacked(width, cx) && lane_width(width).is_some(),
            |row| row.child(self.stage_navigation(cx)),
        )
        .when(!compact, |row| {
            row.child(div().flex_1()).child(self.new_button(cx))
        })
        .into_any_element()
    }

    fn context_header(&self, width: Pixels, cx: &Context<'_, MainView>) -> AnyElement {
        let name = self.project_label.clone();
        h_flex()
            .items_center()
            .h(px(50.))
            .px(px(12.))
            .gap(px(8.))
            .w_full()
            .flex_none()
            .child(Icon::new(Glyph::Folder).size(px(16.)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_semibold()
                    .child(name),
            )
            .when(width >= px(595.), |v| {
                v.child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(self.open_plan_status()),
                )
            })
            .when(
                !Self::stacked(width, cx) && lane_width(width).is_some(),
                |row| row.child(self.stage_navigation(cx)),
            )
            .child(self.layout_button(false, cx))
            .child(self.new_button(cx))
            .child(self.task_menu(cx))
            .child(self.close_button(cx))
            .into_any_element()
    }

    fn stage_navigation(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let mut arrows = h_flex().flex_none().gap(px(2.));
        for (id, label, icon, column) in [
            (
                "kanban-earlier",
                "Show earlier stages",
                Glyph::ChevronLeft,
                0,
            ),
            (
                "kanban-later",
                "Show later stages",
                Glyph::ChevronRight,
                STAGES.len() - 1,
            ),
        ] {
            let lanes = self.view.lanes.clone();
            let button = Button::new(id)
                .debug_selector(move || id.into())
                .small()
                .ghost()
                .icon(Icon::new(icon).size(px(14.)))
                .accessibility_label(label)
                .tooltip(label)
                .on_click(cx.listener(move |_, _, _, cx| {
                    lanes.scroll_to_item(column);
                    cx.notify();
                }));
            arrows = arrows.child(tabbable_button(button, true));
        }
        arrows.into_any_element()
    }

    fn column_header(
        &self,
        i: usize,
        count: usize,
        stacked: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let stage = STAGES[i];
        let theme = cx.theme();
        let color = match stage {
            Stage::NeedsPlan => theme.muted_foreground,
            Stage::NeedsReview => theme.info,
            Stage::NeedsDecision => theme.magenta,
            Stage::Approved => theme.success,
        };
        let content = h_flex()
            .items_center()
            .gap(px(8.))
            .child(div().rounded_full().size(px(8.)).bg(color))
            .child(div().font_semibold().child(heading(stage)))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(count.to_string()),
            );
        if !stacked {
            return content.h(px(28.)).flex_none().px(px(4.)).into_any_element();
        }
        let collapsed = self.view.folded[i];
        tabbable_button(
            Button::new(("kanban-section", i))
                .ghost()
                .small()
                .debug_selector(move || format!("kanban-section-{i}"))
                .accessibility_label(format!(
                    "{}, {count} tasks, {}",
                    heading(stage),
                    if collapsed { "collapsed" } else { "expanded" }
                ))
                .w_full()
                .flex_none()
                .justify_start()
                .icon(if collapsed {
                    IconName::ChevronRight
                } else {
                    IconName::ChevronDown
                })
                .child(content)
                .on_click(cx.listener(move |main, _, _, cx| main.fold_column(i, cx))),
            true,
        )
        .into_any_element()
    }

    fn empty_column(cx: &App) -> AnyElement {
        div()
            .flex_none()
            .px(px(4.))
            .py(px(6.))
            .text_size(px(12.))
            .text_color(cx.theme().muted_foreground)
            .child("No tasks")
            .into_any_element()
    }

    fn stack(&self, columns: Columns<'_>, cx: &Context<'_, MainView>) -> AnyElement {
        let handle = &self.view.stack;
        let mut column = v_flex()
            .id("kanban-stack")
            .debug_selector(|| "kanban-stack".into())
            .size_full()
            .min_h_0()
            .min_w_0()
            .gap(px(10.))
            .p(px(12.))
            .track_scroll(handle)
            .overflow_y_scroll();
        for (i, tasks) in columns.into_iter().enumerate() {
            column = column.child(self.column_header(i, tasks.len(), true, cx));
            if !self.view.folded[i] {
                column = column.children(
                    tasks
                        .into_iter()
                        .map(|task| self.card(task, true, false, cx)),
                );
            }
        }
        column.vertical_scrollbar(handle).into_any_element()
    }

    fn lanes(&self, columns: Columns<'_>, width: Pixels, cx: &Context<'_, MainView>) -> AnyElement {
        let lane = lane_width(width);
        // A fully expanded board must not inherit the split pane's scroll offset.
        let content = h_flex()
            .id(if lane.is_some() {
                "kanban-columns"
            } else {
                "kanban-all-columns"
            })
            .debug_selector(|| "kanban-columns".into())
            .when(lane.is_some(), |row| {
                row.track_scroll(&self.view.lanes).overflow_x_scroll()
            })
            .items_stretch()
            .size_full()
            .min_h_0()
            .gap(if width >= px(1260.) { px(19.) } else { GAP })
            .children(columns.into_iter().enumerate().map(|(i, tasks)| {
                let handle = &self.view.scroll[i];
                v_flex()
                    .flex_1()
                    .min_w(lane.unwrap_or(MIN_LANE))
                    .min_h_0()
                    .rounded(px(12.))
                    .p(px(9.))
                    .bg(cx.theme().tab_bar_segmented)
                    .shadow(visual::inset(cx))
                    .gap(px(8.))
                    .child(self.column_header(i, tasks.len(), false, cx))
                    .child(
                        v_flex()
                            .id(("kanban-lane", i))
                            .debug_selector(move || format!("kanban-lane-{i}"))
                            .flex_1()
                            .min_h_0()
                            .gap(px(10.))
                            .px(px(3.))
                            .py(px(3.))
                            .track_scroll(handle)
                            .overflow_y_scroll()
                            .when(tasks.is_empty(), |column| {
                                column.child(Self::empty_column(cx))
                            })
                            .children(
                                tasks
                                    .into_iter()
                                    .map(|task| self.card(task, false, width >= px(1260.), cx)),
                            )
                            .vertical_scrollbar(handle),
                    )
            }));
        div()
            .size_full()
            .min_h_0()
            .px(if width >= px(1260.) { px(34.) } else { INSET })
            .py(px(12.))
            .child(if lane.is_some() {
                content
                    .horizontal_scrollbar(&self.view.lanes)
                    .into_any_element()
            } else {
                content.into_any_element()
            })
            .into_any_element()
    }

    pub(in crate::app::project_tasks) fn board_body(
        &self,
        width: Pixels,
        heading: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let stacked = Self::stacked(width, cx);
        let columns = self.columns();
        let footer = (self.busy() && !(heading && self.header_run()))
            || self.confirmation.is_some()
            || self.run.as_ref().is_some_and(AgentRun::unsaved);
        let empty = columns.iter().all(Vec::is_empty);
        let previous = self.view.viewport;
        let view = cx.entity();
        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(motion::Reveal {
                id: "task-board-reveal".into(),
                duration: motion::MENU,
                content: v_flex()
                    .id("task-kanban")
                    .debug_selector(|| "task-kanban".into())
                    .on_key_down(cx.listener(MainView::board_key))
                    .flex_1()
                    .min_h_0()
                    .bg(if width >= px(1260.) {
                        cx.theme().background
                    } else {
                        surface(SurfaceLevel::Navigation, cx)
                    })
                    .when(!footer, |body| body.rounded_b(px(13.)))
                    .child(if empty {
                        v_flex()
                            .size_full()
                            .items_center()
                            .justify_center()
                            .gap(px(8.))
                            .child(
                                Icon::new(Glyph::Kanban)
                                    .size(px(20.))
                                    .text_color(cx.theme().magenta),
                            )
                            .child(div().font_semibold().child("No project tasks yet"))
                            .child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child("Choose New task to write your first brief."),
                            )
                            .into_any_element()
                    } else if stacked {
                        self.stack(columns, cx)
                    } else {
                        self.lanes(columns, width, cx)
                    })
                    .on_prepaint(move |bounds, window, cx| {
                        let viewport = (stacked, bounds.size);
                        if previous != Some(viewport) {
                            // ScrollHandle uses the last painted viewport.
                            // Revisit the cursor once the new layout has bounds.
                            view.update(cx, |main, cx| {
                                if let Some(panel) =
                                    main.project_tasks.as_mut().filter(|p| p.on_board())
                                {
                                    panel.view.viewport = Some(viewport);
                                    panel.reveal_card(panel.view.cursor);
                                    cx.notify();
                                }
                            });
                            window.request_animation_frame();
                        }
                    }),
            })
            .when_some(
                self.visible_error().or(self.view.refresh_error.as_deref()),
                |body, error| body.child(Self::task_error(error, cx)),
            )
            .when(footer, |body| body.child(self.task_footer(false, cx)))
            .into_any_element()
    }
}
