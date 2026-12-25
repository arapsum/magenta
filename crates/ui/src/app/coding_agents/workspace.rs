use super::*;
use crate::components::sidebar::AgentRow;

impl Desk {
    pub(in crate::app) fn project_matches(&self, root: &Path) -> bool {
        !self.visible()
            || self.session().map_or_else(
                || {
                    self.launcher
                        .as_ref()
                        .and_then(|draft| draft.folder.as_deref())
                },
                |session| Some(session.launch.folder()),
            ) == Some(root)
    }

    pub(in crate::app) fn focus(&self, window: &mut Window, cx: &mut App) {
        if let Some(session) = self.session() {
            session.focus(window, cx);
        } else if let Some(panel) = &self.panel {
            panel.focus.focus(window, cx);
        }
    }
}

impl MainView {
    pub(in crate::app) fn sync_agent_rows(&self, cx: &mut Context<'_, Self>) {
        let desk = &self.coding_agents;
        let rows = desk
            .rows()
            .map(|r| AgentRow {
                id: r.id,
                name: r.name.into(),
                folder: r.folder.into(),
                status: r.status,
                attention: r.attention,
                busy: r.busy,
                unread: r.unread,
                active: desk.visible() && desk.active == Some(r.id),
            })
            .collect::<Vec<_>>();
        if self.sidebar.read(cx).agents != rows {
            self.sidebar.update(cx, |sidebar, cx| {
                sidebar.agents = rows;
                cx.notify();
            });
        }
    }

    pub(super) fn reveal_agent(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.compact_workbench(window, cx) {
            self.park_tools(cx);
        }
        self.dock.expanded = false;
        self.reveal_chat(window, cx);
    }
}
