use super::*;
use crate::components::{tabbable_button, visual};
use gpui_kit::{App, Pixels, assets::IconName as Glyph};

pub(super) const RAIL: Pixels = px(54.);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Destination {
    Chat,
    Files,
    Changes,
    Search,
    Inbox,
    Sessions,
    Tasks,
    Agents,
    Settings,
}

impl Destination {
    const fn item(self) -> (&'static str, &'static str, Glyph) {
        match self {
            Self::Chat => (
                "titlebar-sidebar-toggle",
                "Conversations",
                Glyph::MessageSquareText,
            ),
            Self::Files => ("rail-files", "Project files", Glyph::Files),
            Self::Changes => ("rail-changes", "Changes", Glyph::Diff),
            Self::Search => ("rail-search", "Search (Ctrl+K)", Glyph::Search),
            Self::Inbox => ("sidebar-review-inbox", "Review inbox", Glyph::Inbox),
            Self::Sessions => ("rail-sessions", "Session board (Ctrl+Alt+B)", Glyph::Layers),
            Self::Tasks => ("rail-tasks", "Project tasks", Glyph::Kanban),
            Self::Agents => ("sidebar-agents", "Coding agents", Glyph::Terminal),
            Self::Settings => (
                "sidebar-configuration",
                "Configuration",
                Glyph::SlidersHorizontal,
            ),
        }
    }
}

impl MainView {
    pub(in crate::app) fn rail_width(viewport: Pixels) -> Pixels {
        if viewport >= px(720.) { RAIL } else { px(0.) }
    }

    fn destination(&self, cx: &App) -> Destination {
        if self.finder_open.is_open() {
            Destination::Search
        } else if self.review_inbox.is_some() {
            Destination::Inbox
        } else if self.session_board_is_open() {
            Destination::Sessions
        } else if self.configuration.is_some() {
            Destination::Settings
        } else if let Some(dest) = self.review_section(cx) {
            if dest {
                Destination::Inbox
            } else {
                Destination::Changes
            }
        } else if self.visible_task_board().is_some() {
            Destination::Tasks
        } else if self.tab.workbench_open
            && let Some(w) = &self.tab.workbench
        {
            match w.read(cx).section() {
                WorkbenchSection::Files => Destination::Files,
                WorkbenchSection::Changes => Destination::Changes,
            }
        } else if self.coding_agents.visible() {
            Destination::Agents
        } else {
            Destination::Chat
        }
    }

    fn visit_rail(&mut self, dest: Destination, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.close_navigation_page(window, cx);
        if !self.can_open_dialog(cx) {
            return;
        }
        if matches!(dest, Destination::Files | Destination::Chat) {
            self.leave_review_summary(cx);
        } else if dest == Destination::Changes {
            self.dock.review.raw = None;
        }
        match dest {
            Destination::Chat => {
                if self.configuration.is_some() {
                    self.configuration_back(window, cx);
                    return;
                }
                if self.coding_agents.visible() {
                    self.fold_agents(window, cx);
                    return;
                }
                if self.dock_visible(cx) {
                    self.park_tools(cx);
                    self.tab.workbench_open = false;
                    self.focus_conversation_input(window, cx);
                } else {
                    self.sidebar.update(cx, SidebarView::toggle_collapsed);
                }
            }
            Destination::Search => self.open_finder(window, cx),
            Destination::Inbox => self.open_review_inbox(window, cx),
            Destination::Sessions => self.on_tab_action(tabs::TabAction::SessionBoard, window, cx),
            Destination::Tasks => self.open_kanban(window, cx),
            Destination::Agents => self.sidebar.update(cx, |_, cx| {
                cx.emit(crate::components::sidebar::SidebarEvent::CodingAgents);
            }),
            Destination::Settings => self.sidebar.update(cx, |_, cx| {
                cx.emit(crate::components::sidebar::SidebarEvent::Configuration);
            }),
            Destination::Files | Destination::Changes => {
                if self.agent_project_available(cx) {
                    self.open_workspace_section(
                        if dest == Destination::Files {
                            WorkbenchSection::Files
                        } else {
                            WorkbenchSection::Changes
                        },
                        window,
                        cx,
                    );
                } else {
                    self.on_finder_action(&FinderAction::Projects, window, cx);
                }
            }
        }
        cx.notify();
    }

    fn navigation_button(
        dest: Destination,
        active: Destination,
        short: bool,
        inline: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let (id, label, glyph) = dest.item();
        let id = if dest == Destination::Chat {
            "rail-conversations"
        } else {
            id
        };
        let selected = active == dest;
        let b = Button::new(id)
            .debug_selector(move || id.into())
            .ghost()
            .accessibility_id(id)
            .accessibility_label(label)
            .tooltip(label)
            .size(px(if short || inline { 33. } else { 39. }))
            .rounded(px(10.))
            .p_0()
            .child(Icon::new(glyph).size(px(if short || inline { 17. } else { 20. })))
            .text_color(if selected {
                cx.theme().magenta
            } else {
                cx.theme().muted_foreground
            })
            .when(selected, |b| b.bg(cx.theme().sidebar_accent))
            .on_click(cx.listener(move |m, _, w, cx| m.visit_rail(dest, w, cx)));
        h_flex()
            .relative()
            .flex_none()
            .when(!inline, gpui_kit::Styled::w_full)
            .justify_center()
            .items_center()
            .when(selected && !inline, |v| {
                v.child(
                    div()
                        .absolute()
                        .left_0()
                        .w(px(3.))
                        .h(px(32.))
                        .rounded_full()
                        .bg(cx.theme().magenta),
                )
            })
            .child(tabbable_button(b, true).raised(selected))
    }
    pub(super) fn rail(&self, window: &Window, cx: &Context<'_, Self>) -> impl IntoElement {
        let active = self.destination(cx);
        let short = Self::content_size(window).height < px(638.);
        let inline = self.show_sidebar(Self::content_size(window).width, cx);
        let item = |dest| Self::navigation_button(dest, active, short, inline, cx);
        if inline {
            return h_flex()
                .flex_none()
                .h(px(42.))
                .w_full()
                .items_center()
                .justify_around()
                .bg(cx.theme().sidebar)
                .border_r_1()
                .border_color(cx.theme().sidebar_border)
                .children(
                    [
                        Destination::Files,
                        Destination::Changes,
                        Destination::Tasks,
                        Destination::Sessions,
                        Destination::Agents,
                        Destination::Settings,
                    ]
                    .map(item),
                )
                .into_any_element();
        }
        v_flex()
            .id("workspace-rail")
            .debug_selector(|| "workspace-rail".into())
            .w(RAIL)
            .flex_none()
            .h_full()
            .overflow_y_scroll()
            .bg(cx.theme().tab_bar)
            .border_r_1()
            .border_color(cx.theme().border)
            .gap(px(if short { 3. } else { 13. }))
            .py(px(if short { 5. } else { 16. }))
            .children(
                [
                    Destination::Chat,
                    Destination::Files,
                    Destination::Changes,
                    Destination::Search,
                    Destination::Inbox,
                    Destination::Sessions,
                ]
                .map(item),
            )
            .child(
                div()
                    .flex_none()
                    .mx(px(20.))
                    .h(px(1.))
                    .bg(cx.theme().border),
            )
            .when(
                self.agent_project_available(cx) || active == Destination::Tasks,
                |v| v.child(item(Destination::Tasks)),
            )
            .child(div().flex_1())
            .child(item(Destination::Agents))
            .child(item(Destination::Settings))
            .into_any_element()
    }

    pub(super) fn identity(&self, width: Pixels, cx: &Context<'_, Self>) -> AnyElement {
        if width < px(720.) {
            return self.titlebar_controls(width, cx);
        }
        let expanded = width >= px(970.);
        let tree = self.show_sidebar(width, cx);
        h_flex()
            .id("titlebar-controls")
            .h_full()
            .items_center()
            .min_w_0()
            .gap(px(10.))
            .child(
                h_flex()
                    .h_full()
                    .items_center()
                    .pl(px(15.))
                    .pr(px(9.))
                    .gap(px(10.))
                    .flex_none()
                    .when(tree && expanded, |bar| {
                        bar.w(crate::components::sidebar::EXPANDED_WIDTH)
                    })
                    .child(
                        div()
                            .flex_none()
                            .text_color(cx.theme().magenta)
                            .child(visual::brand_mark(25.)),
                    )
                    .when(expanded, |bar| {
                        bar.child(
                            div()
                                .flex_none()
                                .text_size(px(17.))
                                .font_bold()
                                .child("Magenta"),
                        )
                    })
                    .when(tree && expanded, |r| r.child(div().flex_1()))
                    .when(width >= Self::SIDEBAR_MIN_WIDTH, |row| {
                        row.child(SidebarView::toggle_button(self.sidebar.clone(), !tree))
                    })
                    .border_r_1()
                    .border_color(cx.theme().border),
            )
            .when(!tree, |bar| bar.child(self.frame_project(width, cx)))
            .child(self.conversation_tabs(width, cx))
            .into_any_element()
    }

    fn frame_project(&self, width: Pixels, cx: &Context<'_, Self>) -> AnyElement {
        let root = self
            .tab
            .composer
            .read(cx)
            .workspace_root()
            .or_else(|| self.finder_project(cx).map(|(_, path)| path));
        let project = root.as_ref().map(|r| {
            self.sidebar.read(cx).project_for_root(r).map_or_else(
                || {
                    r.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                },
                |p| p.name,
            )
        });
        let branch = self
            .tab
            .workbench
            .as_ref()
            .and_then(|w| w.read(cx).current_branch());

        let expanded = width >= px(970.);
        let project_name = project.clone().unwrap_or_default();
        let details = expanded && project.is_some();
        let divider = || {
            div()
                .flex_none()
                .mx(px(5.))
                .w(px(1.))
                .h(px(19.))
                .bg(cx.theme().border)
        };
        h_flex()
            .items_center()
            .gap(px(8.))
            .child(tabbable_button(
                Button::new("frame-project")
                    .debug_selector(|| "frame-project".into())
                    .ghost()
                    .h(px(34.))
                    .px(px(6.))
                    .max_w(px(188.))
                    .accessibility_label(project.as_deref().map_or_else(
                        || "Switch project".into(),
                        |p| format!("Switch project, {p}"),
                    ))
                    .tooltip(project.unwrap_or_else(|| "Switch project".into()))
                    .icon(Icon::new(Glyph::Folder).size(px(19.)))
                    .when(details, |b| {
                        b.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(15.))
                                .child(project_name),
                        )
                        .child(Icon::new(IconName::ChevronDown).size(px(14.)))
                    })
                    .on_click(cx.listener(|m, _, w, cx| {
                        m.on_finder_action(&FinderAction::Projects, w, cx);
                    })),
                true,
            ))
            .when_some(
                branch.filter(|_| details && width >= px(1340.)),
                |bar, name| {
                    bar.child(Icon::new(Glyph::GitBranch).size(px(16.))).child(
                        div()
                            .debug_selector(|| "frame-branch".into())
                            .max_w(px(156.))
                            .truncate()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(14.))
                            .text_color(cx.theme().secondary_foreground)
                            .child(name.to_owned()),
                    )
                },
            )
            .child(divider())
            .into_any_element()
    }

    pub(super) fn frame_tools(&self, width: Pixels, cx: &Context<'_, Self>) -> AnyElement {
        let summary = (width >= px(1240.))
            .then(|| {
                let activity = self.response_runs.inbox_items();
                let mut items = activity
                    .iter()
                    .filter(|item| Some(item.target.conversation) != self.tab.id);
                let item = items.next()?;
                let count = items.filter(|i| i.state == item.state).count() + 1;
                let status = match item.state {
                    runs::ReviewState::Running => format!("{count} running"),
                    runs::ReviewState::PendingEdits => format!("{count} in review"),
                    state => state.label().to_owned(),
                };
                let mut title = item.activity_label(&activity, self.sidebar.read(cx).projects());
                if matches!(
                    item.state,
                    runs::ReviewState::Running | runs::ReviewState::PendingEdits
                ) {
                    title = format!("{count} · {title}");
                }
                Some((
                    status,
                    item.target,
                    title,
                    item.state == runs::ReviewState::Running,
                ))
            })
            .flatten();
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .when_some(summary, |row, (status, target, title, running)| {
                let color = if running {
                    cx.theme().cyan
                } else {
                    cx.theme().warning
                };
                if !self.storage_ready.is_ready() || !self.can_open_dialog(cx) {
                    return row.child(
                        div()
                            .id("background-status")
                            .role(gpui_kit::Role::Status)
                            .aria_label(title)
                            .text_color(color)
                            .text_size(px(13.))
                            .max_w(px(152.))
                            .truncate()
                            .child(status),
                    );
                }
                row.child(tabbable_button(
                    Button::new("background-chat")
                        .ghost()
                        .small()
                        .debug_selector(|| "background-chat".into())
                        .accessibility_label(title.clone())
                        .tooltip(title)
                        .text_color(color)
                        .child(div().max_w(px(128.)).truncate().child(status))
                        .on_click(
                            cx.listener(move |m, _, w, cx| m.visit_review_target(target, w, cx)),
                        ),
                    true,
                ))
            })
            .child(self.titlebar_tools(width, cx))
            .into_any_element()
    }
}
