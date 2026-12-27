//! The project tools share one pane. Hiding a tool retains its editor,
//! selection and background jobs. Each explicit close still goes through
//! the tool's own unsaved-work checks.
use super::*;
use crate::components::tabbable_button;
use gpui_kit::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui_kit::{App, Pixels, assets::IconName as Glyph, base::ElementExt as _};

pub(super) struct Dock {
    context_split: Entity<ResizableState>,
    pub(super) review: review::Reading,
    pub(super) expanded: bool,
    width: Option<Pixels>,
    context_width: Option<Pixels>,
    auxiliary_width: Option<Pixels>,
}

impl Dock {
    pub(super) fn new(cx: &mut App) -> Self {
        Self {
            // Keep both measured panel sizes when a different tool replaces
            // the editor. Recreating the split from the rounded inner width
            // alone loses the divider offset on every return.
            context_split: cx.new(|_| ResizableState::default()),
            review: review::Reading::default(),
            expanded: false,
            width: None,
            context_width: None,
            auxiliary_width: None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    Code(WorkbenchSection),
    Kanban,
    Notes,
}

impl MainView {
    pub(super) fn park_tools(&mut self, cx: &App) {
        self.hide_notes();
        self.park_task(cx);
        self.dock.expanded = false;
    }

    pub(super) fn dock_visible(&self, cx: &App) -> bool {
        self.active_tool(cx).is_some()
    }

    pub(super) fn agent_center_visible(&self, window: &Window, cx: &App) -> bool {
        self.coding_agents.visible()
            && self.configuration.is_none()
            && (self.thread_find.conversation.is_some()
                || !self.active_tool(cx).is_some_and(|tool| {
                    self.wide_plan(tool, window)
                        || self.solo_tool(tool, self.compact_workbench(window, cx), cx)
                }))
    }

    fn wide_plan(&self, tool: Tool, window: &Window) -> bool {
        tool == Tool::Kanban
            && self.dock.expanded
            && !self.coding_agents.visible()
            && Self::content_size(window).width >= px(1430.)
            && Self::content_size(window).height >= px(790.)
            && self
                .visible_task_board()
                .is_some_and(project_tasks::TaskPanel::wide_board)
    }
    fn solo_tool(&self, tool: Tool, narrow: bool, cx: &App) -> bool {
        let expanded = match tool {
            Tool::Code(_) => self
                .tab
                .workbench
                .as_ref()
                .is_some_and(|w| w.read(cx).expanded_view()),
            _ => self.dock.expanded,
        };
        narrow || expanded
    }

    pub(super) fn active_code_selection(&self, window: &Window, cx: &App) -> Option<String> {
        if self.configuration.is_some() || !matches!(self.active_tool(cx), Some(Tool::Code(_))) {
            return None;
        }
        self.tab
            .workbench
            .as_ref()?
            .read(cx)
            .selected_code(Some(window), cx)
    }

    pub(super) fn sync_visible_changes(
        &self,
        narrow: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(bench) = self.tab.workbench.as_ref() else {
            return;
        };
        let visible = self.configuration.is_none()
            && self.active_tool(cx).is_some_and(|tool| {
                matches!(tool, Tool::Code(_))
                    && !(self.thread_find.conversation.is_some()
                        && self.solo_tool(tool, narrow, cx))
            });
        if bench.read(cx).needs_poll_change(visible) {
            bench.update(cx, |bench, cx| {
                if visible {
                    bench.prepare_to_show(window, cx);
                } else {
                    bench.suspend();
                }
            });
        }
    }

    fn active_tool(&self, cx: &App) -> Option<Tool> {
        if self.coding_agents.visible() && !self.agent_project_available(cx) {
            return self
                .notes
                .as_ref()
                .filter(|n| n.docked)
                .map(|_| Tool::Notes);
        }
        if self.visible_task_board().is_some() {
            return Some(Tool::Kanban);
        }
        if self.notes.as_ref().is_some_and(|n| n.docked) {
            return Some(Tool::Notes);
        }
        self.tab
            .workbench
            .as_ref()
            .filter(|_| self.tab.workbench_open)
            .map(|bench| Tool::Code(bench.read(cx).section()))
    }

    pub(super) fn agent_project_available(&self, cx: &App) -> bool {
        self.finder_project(cx)
            .is_some_and(|(_, root)| self.coding_agents.project_matches(&root))
    }

    fn choose_tool(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_open_dialog(cx) {
            return;
        }
        if tool == Tool::Code(WorkbenchSection::Files) {
            self.leave_review_summary(cx);
        }
        if tool == Tool::Code(WorkbenchSection::Changes) {
            self.dock.review.raw = None;
        }
        match tool {
            Tool::Code(section) => self.open_workspace_section(section, window, cx),
            Tool::Notes => self.open_notes(None, window, cx),
            Tool::Kanban => self.open_kanban(window, cx),
        }
        cx.notify();
    }

    pub(super) fn file_tabs(&self, width: Pixels, cx: &Context<'_, Self>) -> AnyElement {
        self.dock_bar(Tool::Code(WorkbenchSection::Files), width, true, cx)
    }

    pub(super) fn change_tabs(&self, width: Pixels, cx: &Context<'_, Self>) -> AnyElement {
        self.dock_bar(Tool::Code(WorkbenchSection::Changes), width, true, cx)
    }

    fn dock_bar(
        &self,
        active: Tool,
        width: Pixels,
        split: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let compact = width < px(470.);
        let project = self.agent_project_available(cx);
        let mut bar = h_flex()
            .id("project-panel-tabs")
            .debug_selector(|| "project-panel-tabs".into())
            .flex_none()
            .items_center()
            .h(px(44.))
            .px(px(6.))
            .gap(px(2.))
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().border);
        for (tool, label, glyph, id) in [
            (
                Tool::Code(WorkbenchSection::Files),
                "Files",
                Glyph::Folder,
                "workbench-files",
            ),
            (
                Tool::Code(WorkbenchSection::Changes),
                "Changes",
                Glyph::GitBranch,
                "workbench-changes",
            ),
            (Tool::Kanban, "Kanban", Glyph::Kanban, "dock-kanban"),
            (Tool::Notes, "Notes", Glyph::NotebookPen, "dock-notes"),
        ] {
            if !project && tool != Tool::Notes && active != tool {
                continue;
            }
            let selected = active == tool;
            let button = Button::new(id)
                .debug_selector(move || id.into())
                .ghost()
                .small()
                .selected(selected)
                .accessibility_label(label)
                .px(px(if compact { 6. } else { 9. }))
                .when(!compact, |b| {
                    b.icon(
                        Icon::new(glyph)
                            .size(px(14.))
                            .when(selected, |i| i.text_color(cx.theme().magenta)),
                    )
                })
                .label(label)
                .when(selected, |b| {
                    b.bg(cx.theme().tab_active).font_semibold().shadow(
                        crate::components::visual::elevation(
                            crate::components::visual::Elevation::Control,
                            cx,
                        ),
                    )
                })
                .when(!selected, |b| {
                    b.on_click(
                        cx.listener(move |main, _, window, cx| main.choose_tool(tool, window, cx)),
                    )
                });
            bar = bar.child(tabbable_button(button, !selected));
        }
        bar.child(div().flex_1())
            .when(split && !matches!(active, Tool::Code(_)), |bar| {
                let label = if self.dock.expanded {
                    "Show beside chat"
                } else {
                    "Expand panel"
                };
                bar.child(tabbable_button(
                    Button::new("dock-expand")
                        .debug_selector(|| "dock-expand".into())
                        .ghost()
                        .small()
                        .icon(Icon::new(if self.dock.expanded {
                            Glyph::Minimize2
                        } else {
                            Glyph::Maximize2
                        }))
                        .tooltip(label)
                        .accessibility_label(label)
                        .on_click(cx.listener(|main, _, w, cx| {
                            main.dock.expanded = !main.dock.expanded;
                            if let Some(panel) = main.visible_task_board() {
                                panel.focus_page(w, cx);
                            }
                            cx.notify();
                        })),
                    true,
                ))
            })
            .into_any_element()
    }

    pub(super) fn dock_width(&self, window: &Window, cx: &App) -> Pixels {
        let width = self.panel_width(Self::content_size(window).width, cx);
        if self.compact_workbench(window, cx) || self.dock.expanded {
            width
        } else if matches!(self.active_tool(cx), Some(Tool::Notes | Tool::Kanban)) {
            self.dock
                .auxiliary_width
                .unwrap_or(width * 0.585)
                .clamp(px(480.), width - px(360.))
        } else if !self.focused_review(cx) {
            self.dock
                .context_width
                .unwrap_or(width * 0.585)
                .clamp(px(480.), width - px(360.))
        } else {
            self.dock
                .width
                .unwrap_or(width - px(452.))
                .clamp(px(480.), width - px(360.))
        }
    }

    fn source_links(&self, cx: &App) -> Option<AnyElement> {
        if self.coding_agents.visible() {
            return None;
        }
        let panel = self.tab.workbench.as_ref()?;
        let root = self.tab.composer.read(cx).workspace_root()?;
        panel.read(cx).answer_links(
            panel,
            self.tab.conversation.read(cx).latest_answer()?,
            &root,
            cx,
        )
    }
    pub(super) fn with_dock(
        &self,
        center: AnyElement,
        narrow: bool,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        if !narrow && let Some(panes) = self.review_panes(window, cx) {
            return panes;
        }
        let Some(tool) = self.active_tool(cx) else {
            return center;
        };
        let wide_plan = self.wide_plan(tool, window);
        let solo = wide_plan || self.solo_tool(tool, narrow, cx);
        if solo && self.thread_find.conversation.is_some() {
            return center;
        }
        let width = if wide_plan {
            self.panel_width(Self::content_size(window).width, cx)
        } else {
            self.dock_width(window, cx)
        };
        let body = match tool {
            Tool::Code(_) => self
                .tab
                .workbench
                .clone()
                .map(IntoElement::into_any_element),
            Tool::Notes => self
                .notes
                .as_ref()
                .map(|n| n.view.clone().into_any_element()),
            Tool::Kanban => self
                .visible_task_board()
                .map(|panel| panel.render(width, Self::content_size(window).height, cx)),
        };
        let dock = v_flex()
            .id("project-panel")
            .debug_selector(|| "project-panel".into())
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .when(!wide_plan, |v| {
                v.child(self.dock_bar(tool, width, !narrow, cx))
            })
            .child(
                div()
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .overflow_hidden()
                    .children(body),
            );
        if solo {
            return dock.into_any_element();
        }
        let available = self.panel_width(Self::content_size(window).width, cx);
        if !matches!(tool, Tool::Code(_)) {
            let view = cx.entity();
            let aux = dock.on_prepaint(move |b, _, cx| {
                if view.read(cx).dock.auxiliary_width != Some(b.size.width) {
                    view.update(cx, |m, cx| {
                        m.dock.auxiliary_width = Some(b.size.width);
                        cx.notify();
                    });
                }
            });
            return h_resizable("project-utilities")
                .child(
                    resizable_panel()
                        .size(available - width)
                        .size_range(px(360.)..px(960.))
                        .child(center),
                )
                .child(
                    resizable_panel()
                        .size(width)
                        .size_range(px(480.)..Pixels::MAX)
                        .child(aux),
                )
                .into_any_element();
        }
        let chat = v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .children(self.return_to_request(cx))
            .children(self.source_links(cx))
            .child(div().flex_1().min_h_0().w_full().child(center));
        self.beside_chat(
            chat.into_any_element(),
            dock.into_any_element(),
            available,
            width,
            cx,
        )
    }

    pub(super) fn beside_chat(
        &self,
        chat: AnyElement,
        tools: AnyElement,
        available: Pixels,
        width: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let view = cx.entity();
        let tools = div()
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .border_l_1()
            .border_color(cx.theme().border)
            .on_prepaint(move |bounds, _, cx| {
                if view.read(cx).dock.context_width != Some(bounds.size.width) {
                    view.update(cx, |m, cx| {
                        m.dock.context_width = Some(bounds.size.width);
                        cx.notify();
                    });
                }
            })
            .child(tools);
        h_resizable("contextual-tools")
            .with_state(&self.dock.context_split)
            .child(
                resizable_panel()
                    .size(available - width)
                    .size_range(px(360.)..px(960.))
                    .child(chat),
            )
            .child(
                resizable_panel()
                    .size(width)
                    .size_range(px(480.)..Pixels::MAX)
                    .child(tools),
            )
            .into_any_element()
    }

    pub(super) fn split_tools(
        &self,
        left: AnyElement,
        right: AnyElement,
        available: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let width = self
            .dock
            .width
            .unwrap_or(available - px(452.))
            .clamp(px(480.), available - px(360.));
        let view = cx.entity();
        let primary = div()
            .size_full()
            .min_w_0()
            .overflow_hidden()
            .on_prepaint(move |bounds, _, cx| {
                if view.read(cx).dock.width != Some(bounds.size.width) {
                    view.update(cx, |m, cx| {
                        m.dock.width = Some(bounds.size.width);
                        cx.notify();
                    });
                }
            })
            .child(left);
        h_resizable("conversation-workbench")
            .child(
                resizable_panel()
                    .size(width)
                    .size_range(px(480.)..Pixels::MAX)
                    .child(primary),
            )
            .child(
                resizable_panel()
                    .size(available - width)
                    .size_range(px(360.)..px(960.))
                    .child(right),
            )
            .into_any_element()
    }
}
