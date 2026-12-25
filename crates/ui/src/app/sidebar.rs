//! Sidebar actions that affect the active window.
use super::*;

impl MainView {
    pub(super) fn new_sidebar(
        projects: Option<ProjectCatalog>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Entity<SidebarView> {
        cx.new(|cx| {
            let mut sidebar = SidebarView::new(window, cx);
            sidebar.set_project_catalog(projects, cx);
            sidebar
        })
    }

    fn sidebar_new_chat(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        tracing::info!(operation = "sidebar.new_chat", "started a new chat");
        self.navigate(None, window, cx);
        self.focus_conversation_input(window, cx);
    }

    pub(super) fn on_sidebar_event(
        &mut self,
        event: &SidebarEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !matches!(event, SidebarEvent::Configuration)
            && self.configuration.is_some()
            && !self.leave_configuration(cx)
        {
            return;
        }
        match event {
            SidebarEvent::Configuration => self.open_configuration(window, cx),
            SidebarEvent::CodingAgents => self.open_coding_agents(window, cx),
            SidebarEvent::VisitAgent(id) => self.visit_agent(*id, window, cx),
            SidebarEvent::NewChat => self.sidebar_new_chat(window, cx),
            SidebarEvent::OpenConversation(id) => {
                tracing::info!(
                    conversation_id = id.0,
                    operation = "sidebar.open_conversation",
                    "selected a conversation"
                );
                self.navigate(Some(*id), window, cx);
            }
            SidebarEvent::RenameConversation(id, title) => {
                self.rename_conversation(*id, title.clone(), window, cx);
            }
            SidebarEvent::GenerateTitle(id) => {
                if self.can_edit_history() {
                    self.request_title(*id, history::TitleRequest::Manual, window, cx);
                }
            }
            SidebarEvent::SetPinned(id, pinned) => {
                self.set_pinned(*id, *pinned, window, cx);
            }
            SidebarEvent::SetArchived(id, archived) => {
                self.set_conversation_archived(*id, *archived, window, cx);
            }
            SidebarEvent::ExportConversation(id) => {
                let id = *id;
                cx.defer_in(window, move |main, window, cx| {
                    main.open_export(id, window, cx);
                });
            }
            SidebarEvent::DeleteConversation(id) => {
                self.confirm_delete_conversation(*id, window, cx);
            }
            SidebarEvent::RetryHistory => self.load_history(window, cx),
            SidebarEvent::OpenReviewInbox => self.open_review_inbox(window, cx),
            SidebarEvent::AddProject => self.choose_sidebar_project(window, cx),
            SidebarEvent::AttachProject(project) => {
                self.attach_project(project.clone(), window, cx);
            }
            SidebarEvent::NewProjectChat(project) => {
                let project = project.clone();
                cx.defer_in(window, move |main, window, cx| {
                    main.open_project_chat(project, window, cx);
                });
            }
            SidebarEvent::ProjectChanges => {
                self.open_workspace_section(WorkbenchSection::Changes, window, cx);
            }
            SidebarEvent::OpenProjectSwitcher => {
                self.on_finder_action(&FinderAction::Projects, window, cx);
            }
            SidebarEvent::SearchProject(project) => {
                let project = project.clone();
                cx.defer_in(window, move |main, window, cx| {
                    main.search_project_chats(project, window, cx);
                });
            }
            SidebarEvent::ProjectAgents(project) => {
                let folder = project.root.clone();
                cx.defer_in(window, move |main, window, cx| {
                    main.start_agent_setup(Some(folder), String::new(), window, cx);
                });
            }
            SidebarEvent::ProjectWorktrees(project) => {
                let project = project.clone();
                cx.defer_in(window, move |main, window, cx| {
                    main.open_worktrees(project, window, cx);
                });
            }
            SidebarEvent::ForgetProject(root) => {
                self.forget_project(root.clone(), window, cx);
            }
            SidebarEvent::OpenSettings => {
                tracing::info!(operation = "sidebar.open_settings", "settings requested");
                self.open_settings(window, cx);
            }
            SidebarEvent::OpenSetup => {
                tracing::info!(operation = "sidebar.open_setup", "setup requested");
                self.open_setup(window, cx);
            }
            SidebarEvent::Account(action) => self.run_account_action(*action, window, cx),
            SidebarEvent::ToggleTheme => {
                if let Err(error) = crate::theme::toggle(cx) {
                    tracing::error!(?error, "could not toggle the application theme");
                }
                cx.notify();
            }
        }
    }
}
