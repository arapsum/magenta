use super::*;
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        Disableable as _,
        input::Textarea,
        menu::{DropdownMenu as _, PopupMenuItem},
    },
};
mod launch;
mod live;
mod terminal_chat;

pub(super) fn button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    enabled: bool,
    cx: &Context<'_, MainView>,
    action: impl Fn(&mut MainView, &mut Window, &mut Context<'_, MainView>) + 'static,
) -> AnyElement {
    let button = Button::new(id)
        .small()
        .label(label)
        .accessibility_label(label)
        .accessibility_id(id)
        .debug_selector(move || id.into())
        .when(primary, Button::primary)
        .when(!primary, Button::outline)
        .disabled(!enabled)
        .on_click(cx.listener(move |main, _, window, cx| action(main, window, cx)));
    tabbable_button(button, enabled)
        .raised(primary)
        .into_any_element()
}

// Match the terminal grid's type in reflowable command and output rows.
pub(super) fn terminal_text(cx: &App) -> gpui_kit::Div {
    div()
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(13.))
        .line_height(px(19.))
}

fn hint(text: impl Into<SharedString>, cx: &App) -> gpui_kit::Div {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

fn section(text: &'static str) -> gpui_kit::Div {
    div().font_semibold().text_size(px(13.)).child(text)
}

fn folder_label(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

impl MainView {
    pub(in crate::app) fn agent_bar(
        &self,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let desk = &self.coding_agents;
        if self.agent_center_visible(window, cx) {
            return None;
        }
        let row = desk
            .rows()
            .max_by_key(|r| (r.attention, r.unread, r.busy, Some(r.id) == desk.active))?;
        let id = row.id;
        let color = if row.attention {
            cx.theme().warning
        } else {
            cx.theme().magenta
        };
        let label = format!(
            "{}  /  {}{}",
            row.name,
            folder_label(row.folder),
            row.suffix()
        );
        let pending = desk.rows().filter(|r| r.attention).count();
        let status = if pending > 1 {
            format!("{pending} decisions")
        } else {
            row.status.to_owned()
        };
        Some(
            h_flex()
                .id("agent-bar")
                .role(Role::Status)
                .aria_label(format!(
                    "{} · {}{} · {status}",
                    row.name,
                    row.folder.display(),
                    row.suffix()
                ))
                .flex_none()
                .h(px(36.))
                .px(px(12.))
                .gap(px(8.))
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(color.opacity(0.04))
                .child(Icon::new(Glyph::Bot).small().text_color(color))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_ellipsis_start()
                        .text_size(px(13.))
                        .child(label),
                )
                .child(div().text_size(px(12.)).text_color(color).child(status))
                .child(button(
                    "agent-restore",
                    "Open",
                    false,
                    self.can_open_dialog(cx),
                    cx,
                    move |main, w, cx| main.visit_agent(id, w, cx),
                ))
                .into_any_element(),
        )
    }

    pub(in crate::app) fn render_coding_agents(
        &self,
        viewport: Size<Pixels>,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let desk = &self.coding_agents;
        let panel = desk.panel.as_ref()?;
        let compact = viewport.width < px(670.);
        let session = desk.session();
        let body = if let Some(s) = session {
            s.render(compact, window, cx)
        } else {
            desk.launcher.as_ref()?.render(desk, compact, cx)
        };
        let panel = v_flex()
            .id("coding-agents")
            .debug_selector(|| "coding-agents".into())
            .track_focus(&panel.focus)
            .tab_group()
            .key_context(if session.is_some_and(|s| s.terminal.is_some()) {
                "CodingAgents TerminalSession"
            } else {
                "CodingAgents"
            })
            .on_action(
                cx.listener(|main, _: &SwitchAgentView, w, cx| main.switch_agent_view(w, cx)),
            )
            .on_action(cx.listener(|main, _: &FoldAgents, w, cx| main.fold_agents(w, cx)))
            .on_action(cx.listener(|main, _: &SendToAgent, w, cx| main.agent_submit(w, cx)))
            .role(Role::Group)
            .aria_label("Coding agents")
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .text_size(px(13.))
            .child(self.agent_header(cx))
            .when(
                desk.sessions.len() > usize::from(session.is_some()),
                |panel| panel.child(self.agent_tabs(cx)),
            )
            .when(desk.storage_error, |panel| {
                panel.child(
                    hint(
                        "Can’t save session history. Check the private profile and restart.",
                        cx,
                    )
                    .px(px(12.))
                    .py(px(4.)),
                )
            })
            .child(body);
        Some(panel.into_any_element())
    }

    fn agent_header(&self, cx: &Context<'_, Self>) -> AnyElement {
        let desk = &self.coding_agents;
        let close = Button::new("agents-hide")
            .debug_selector(|| "agents-hide".into())
            .ghost()
            .small()
            .icon(IconName::Close)
            .accessibility_label("Hide coding agents")
            .tooltip("Hide coding agents · Keep sessions running")
            .on_click(cx.listener(|main, _, w, cx| main.fold_agents(w, cx)));
        h_flex()
            .items_center()
            .gap(px(9.))
            .flex_none()
            .h(px(46.))
            .px(px(12.))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(Icon::new(Glyph::Bot).small().text_color(cx.theme().magenta))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .font_semibold()
                    .text_size(px(15.))
                    .child("Coding agents"),
            )
            .when(
                self.agent_project_available(cx) && !self.dock_visible(cx),
                |row| {
                    row.child(tabbable_button(
                        Button::new("agents-project")
                            .debug_selector(|| "agents-project".into())
                            .small()
                            .ghost()
                            .icon(Icon::new(Glyph::PanelRightOpen).small())
                            .tooltip("Open project tools")
                            .accessibility_label("Open project tools")
                            .on_click(cx.listener(|main, _, w, cx| {
                                main.open_workspace_section(WorkbenchSection::Files, w, cx);
                            })),
                        true,
                    ))
                },
            )
            .when(desk.session().is_some(), |row| {
                row.child(button(
                    "agents-new",
                    if desk.launcher.is_some() {
                        "Resume draft"
                    } else {
                        "New session"
                    },
                    false,
                    true,
                    cx,
                    Self::new_agent_here,
                ))
            })
            .child(tabbable_button(close, true))
            .into_any_element()
    }

    fn new_agent_here(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.resume_agent_setup(window, cx) {
            return;
        }
        let folder = self
            .coding_agents
            .session()
            .map(|s| s.launch.folder().to_owned());
        self.start_agent_setup(folder, String::new(), window, cx);
    }

    fn agent_tabs(&self, cx: &Context<'_, Self>) -> AnyElement {
        // The native window can include resize margins outside this panel.
        // Reserve space for a second session inside the actual tab strip.
        let mut row = h_flex()
            .id("agent-tabs")
            .gap(px(5.))
            .px(px(10.))
            .h(px(40.))
            .flex_none()
            .overflow_x_scroll()
            .border_b_1()
            .border_color(cx.theme().border);
        let tab_limit = if self.coding_agents.sessions.len() == 1 {
            1.0
        } else {
            0.48
        };
        for s in self.coding_agents.rows() {
            let id = s.id;
            let suffix = s.suffix();
            let label = format!("{} · {}{suffix}", s.name, folder_label(s.folder));
            let tip = format!("{} · {}{suffix} · {}", s.name, s.folder.display(), s.status);
            let tab = Button::new(("agent-tab", id))
                .small()
                .ghost()
                .flex_none()
                .max_w(gpui_kit::relative(tab_limit))
                .selected(self.coding_agents.active == Some(id))
                .accessibility_label(tip.clone())
                .tooltip(tip)
                .when(s.attention, |tab| {
                    tab.child(div().text_color(cx.theme().warning).child("Decision"))
                })
                .when(!s.attention && s.unread, |tab| {
                    tab.child(div().text_color(cx.theme().magenta).child("New"))
                })
                .child(
                    div()
                        .truncate()
                        .text_ellipsis_start()
                        .min_w_0()
                        .child(label),
                )
                .on_click(cx.listener(move |main, _, w, cx| main.visit_agent(id, w, cx)));
            row = row.child(tabbable_button(tab, true));
        }
        row.into_any_element()
    }
}
