use super::*;
use crate::components::sidebar::{AgentRow, WorkspaceSelection};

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
    pub(in crate::app) fn workspace_selection(&self) -> WorkspaceSelection {
        if self.configuration.is_some() {
            WorkspaceSelection::Configuration
        } else if self.coding_agents.visible() {
            self.coding_agents
                .active
                .map_or(WorkspaceSelection::Launcher, WorkspaceSelection::Agent)
        } else {
            WorkspaceSelection::Chat
        }
    }

    pub(in crate::app) fn sync_agent_rows(&self, cx: &mut Context<'_, Self>) {
        let desk = &self.coding_agents;
        let rows = desk
            .rows()
            .map(|r| AgentRow {
                id: r.id,
                name: r.name.into(),
                suffix: r.suffix(),
                folder: r.folder.into(),
                status: r.status,
                attention: r.attention,
                busy: r.busy,
                unread: r.unread,
            })
            .collect::<Vec<_>>();
        let selection = self.workspace_selection();
        if self.sidebar.read(cx).agents != rows || self.sidebar.read(cx).selection != selection {
            self.sidebar.update(cx, |sidebar, cx| {
                sidebar.selection = selection;
                sidebar.agents = rows;
                cx.notify();
            });
        }
    }

    pub(super) fn reveal_agent(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.leave_configuration(cx);
        if self.compact_workbench(window, cx) {
            self.park_tools(cx);
        }
        self.dock.expanded = false;
        self.reveal_chat(window, cx);
    }
}

impl Desk {
    pub(in crate::app) const fn active_id(&self) -> Option<u64> {
        self.active
    }
    pub(in crate::app) fn catalog(&mut self, cx: &App) -> Vec<(Profile, Option<PathBuf>)> {
        self.load(cx);
        let mut profiles: Vec<_> = self
            .library
            .profiles()
            .iter()
            .cloned()
            .chain(magenta_agents::builtins())
            .map(|p| {
                let path = p.locate();
                (p, path)
            })
            .collect();
        profiles.sort_by_key(|(p, path)| (self.preferred() != Some(p), path.is_none()));
        profiles
    }
    pub(in crate::app) const fn preferred(&self) -> Option<&Profile> {
        self.library.preferred()
    }
    pub(in crate::app) const fn storage_failed(&self) -> bool {
        self.storage_error
    }
    pub(in crate::app) fn set_preference(
        &mut self,
        profile: Option<&Profile>,
        cx: &Context<'_, MainView>,
    ) {
        let previous = self.library.clone();
        self.library.prefer(profile);
        self.save(previous, cx);
    }
}

impl MainView {
    pub(in crate::app) fn configure_launch(
        &mut self,
        profile: &Profile,
        w: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.leave_configuration(cx) {
            return;
        }
        self.open_coding_agents(w, cx);
        if let Some(launcher) = &mut self.coding_agents.launcher
            && launcher.review.is_none()
            && launcher.build.is_none()
            && launcher.custom.is_none()
        {
            launcher.terminal = profile.transport == Transport::Terminal;
            launcher.profiles.sort_by_key(|(p, _)| p != profile);
            if launcher.folder.is_some() {
                launcher.prepare(profile, None);
            }
        }
        cx.notify();
    }
}
