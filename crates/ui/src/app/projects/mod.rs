use std::path::{Path, PathBuf};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::{App, Context, Entity, PathPromptOptions, Window};
use magenta_core::{Project, Timestamp};

use super::{
    AgentWorkbench, MainView, WorkbenchSection,
    history::{Navigation, Operation},
};
use crate::MagentaError;

enum OpenProject {
    Register(PathBuf),
    AttachPath(PathBuf),
    Attach(Project),
    NewChat(Project, Option<super::project_tasks::PlanLink>),
}

impl MainView {
    pub(super) fn refresh_projects(&self, cx: &Context<'_, Self>) {
        let Some(catalog) = self.projects.clone() else {
            return;
        };
        let sidebar = self.sidebar.clone();
        cx.spawn(async move |_, cx| {
            if let Ok(projects) = catalog.list().await {
                sidebar.update(cx, |sidebar, cx| sidebar.set_projects(projects, cx));
            }
        })
        .detach();
    }

    fn project_access_available(&self, cx: &mut Context<'_, Self>) -> bool {
        if crate::settings::active_backend(cx).supports_projects() {
            return true;
        }
        self.tab.composer.update(cx, |composer, cx| {
            composer.set_inline_error(
                crate::ErrorPresentation {
                    code: "MAG-PROVIDER-PROJECT",
                    title: "Project requests require OpenAI",
                    message: "Choose OpenAI in provider settings and restart to attach a folder.",
                    severity: crate::ErrorSeverity::Warning,
                },
                cx,
            );
        });
        false
    }

    pub(crate) fn choose_project(&self, window: &Window, cx: &mut Context<'_, Self>) {
        if !self.project_access_available(cx) {
            return;
        }
        self.tab
            .composer
            .update(cx, |composer, cx| composer.choose_workspace(window, cx));
    }

    // Adding a folder opens a separate project tab. The chat composer can
    // legitimately be blocked while a CLI owns the center of the window.
    fn can_add_project(&self, cx: &Context<'_, Self>) -> bool {
        let composer = self.tab.composer.read(cx);
        self.projects.is_some()
            && self.configuration.is_none()
            && self.storage_ready.is_ready()
            && self.operation == Operation::Idle
            && self.loading_conversation.is_none()
            && self.can_open_dialog(cx)
            && (self.coding_agents.visible()
                || (composer.can_change_project() && composer.agent_capability().available()))
    }

    pub(super) fn choose_sidebar_project(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.sidebar_picker.is_some()
            || !self.can_add_project(cx)
            || !self.project_access_available(cx)
        {
            return;
        }
        let generation = self.load_generation;
        let origin = self.workspace_selection();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Add project".into()),
        });
        self.sidebar_picker = Some(cx.spawn_in(window, async move |view, window| {
            let result = picker.await;
            _ = view.update_in(window, |main, window, cx| {
                main.sidebar_picker = None;
                if main.load_generation != generation
                    || main.workspace_selection() != origin
                    || !main.can_add_project(cx)
                {
                    return;
                }
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(root) = paths.into_iter().next() {
                            main.resolve_project(OpenProject::Register(root), window, cx);
                        }
                    }
                    Ok(Err(source)) => {
                        let error = MagentaError::ProjectPicker { source };
                        window.push_notification(crate::notification_for_error(&error), cx);
                        main.focus_conversation_input(window, cx);
                    }
                    _ => main.focus_conversation_input(window, cx),
                }
            });
        }));
    }

    // A saved project can be opened before the sidebar catalog finishes loading,
    // or after the user has removed its shortcut.
    pub(super) fn project_for_history(&self, root: PathBuf, cx: &App) -> Project {
        self.sidebar
            .read(cx)
            .project_for_root(&root)
            .unwrap_or_else(|| Project {
                name: root
                    .file_name()
                    .unwrap_or(root.as_os_str())
                    .to_string_lossy()
                    .into_owned(),
                root,
                added_at: Timestamp(0),
                last_opened_at: Timestamp(0),
            })
    }

    pub(super) fn change_project(
        &mut self,
        root: Option<PathBuf>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_write(cx) || !self.project_access_available(cx) {
            return;
        }
        let Some(root) = root else {
            self.set_project(None, window, cx);
            return;
        };
        self.resolve_project(OpenProject::AttachPath(root), window, cx);
    }

    pub(super) fn open_project_chat(
        &mut self,
        project: Project,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.storage_ready.is_ready()
            && self.can_open_dialog(cx)
            && self.project_access_available(cx)
        {
            self.start_navigation(Navigation::Project(project, None), window, cx);
        }
    }

    pub(super) fn open_plan_project(
        &mut self,
        project: Project,
        link: super::project_tasks::PlanLink,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.storage_ready.is_ready()
            && self.can_open_dialog(cx)
            && self.project_access_available(cx)
        {
            self.start_navigation(Navigation::Project(project, Some(link)), window, cx);
        }
    }
    pub(super) fn prepare_project_chat(
        &mut self,
        project: Project,
        plan: Option<super::project_tasks::PlanLink>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.resolve_project(OpenProject::NewChat(project, plan), window, cx);
    }

    fn resolve_project(
        &mut self,
        action: OpenProject,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(catalog) = self.projects.clone() else {
            return;
        };
        // Canonicalize before exposing the folder to tools. During the lookup
        // the old selection stays visible and no turn can be submitted.
        let generation = self.load_generation;
        let origin = self.workspace_selection();
        self.operation = Operation::OpeningProject;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let new_chat = matches!(action, OpenProject::NewChat(..) | OpenProject::Register(_));
            let plan = match &action {
                OpenProject::NewChat(project, Some(link)) => Some((project.root.clone(), *link)),
                _ => None,
            };
            let result = match action {
                OpenProject::Register(root) | OpenProject::AttachPath(root) => {
                    catalog.add(root).await
                }
                OpenProject::Attach(project) | OpenProject::NewChat(project, _) => {
                    catalog.touch(project).await
                }
            };
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(project) => {
                        main.refresh_projects(cx);
                        if generation == main.load_generation
                            && !main.close_requested.is_requested()
                        {
                            if !new_chat {
                                main.set_project(Some(project), window, cx);
                            } else if main.workspace_selection() == origin {
                                main.fold_agents(window, cx);
                                main.new_project_tab(project, window, cx);
                                if let Some((root, link)) = plan
                                    && main.finder_project(cx).is_some_and(|(_, p)| p == root)
                                {
                                    main.open_inbox_plan(&root, link, window, cx);
                                }
                            }
                        }
                    }
                    Err(source) if generation == main.load_generation => {
                        let error = MagentaError::ProjectSelection { source };
                        if main.coding_agents.visible() {
                            window.push_notification(crate::notification_for_error(&error), cx);
                        } else {
                            main.present_composer_error(&error, cx);
                        }
                    }
                    Err(_) => {}
                }
                main.continue_navigation(window, cx);
                main.update_composer_availability(cx);
                main.close_if_run_work_done(window);
            });
        }));
    }

    pub(super) fn set_project(
        &mut self,
        project: Option<Project>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let project = project.map(|project| {
            self.sidebar
                .read(cx)
                .project_for_root(&project.root)
                .unwrap_or(project)
        });
        let root = project.as_ref().map(|project| project.root.clone());
        if self.tab.composer.read(cx).workspace_root() != root {
            self.invalidate_code_search();
        }
        self.tab.composer.update(cx, |composer, cx| {
            composer.set_workspace(root.clone(), cx);
            if let Some(project) = &project {
                composer.set_workspace_display_name(&project.name, cx);
            }
        });
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.set_active_project(root, cx));
        if project.is_none() {
            self.tab.workbench_open = false;
        }
        if let Some(workbench) = &self.tab.workbench {
            workbench.update(cx, |workbench, cx| {
                workbench.set_project(project, window, cx);
            });
        }
        self.sync_settings_setup(cx);
        cx.notify();
    }

    pub(super) fn attach_project(
        &mut self,
        project: Project,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.coding_agents.visible() {
            self.fold_agents(window, cx);
            self.focus_conversation_input(window, cx);
        }
        if !self.can_write(cx)
            || !self.project_access_available(cx)
            || !self.tab.composer.read(cx).can_change_project()
        {
            return;
        }
        self.resolve_project(OpenProject::Attach(project), window, cx);
    }

    pub(super) fn sync_project_git(
        &self,
        workbench: &Entity<AgentWorkbench>,
        cx: &mut Context<'_, Self>,
    ) {
        if self.tab.workbench.as_ref() == Some(workbench)
            && let Some((root, label)) = workbench.read(cx).project_git()
        {
            self.sidebar.update(cx, |sidebar, cx| {
                sidebar.set_project_git(root, label, cx);
            });
        }
    }

    pub(super) fn prepare_workbench_draft(
        &mut self,
        workbench: &Entity<AgentWorkbench>,
        root: &Path,
        prompt: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.tab.workbench_open
            || self.tab.workbench.as_ref() != Some(workbench)
            || self.tab.composer.read(cx).workspace_root().as_deref() != Some(root)
        {
            return;
        }
        if !self.can_write(cx)
            || self.has_dialog()
            || self.finder_open.is_open()
            || self.tab.composer.read(cx).is_model_retry()
        {
            window.push_notification(
                Notification::new()
                    .title("Chat draft unavailable")
                    .message("Return to an editable chat draft to add your feedback.")
                    .autohide(true),
                cx,
            );
            return;
        }
        self.tab.composer.update(cx, |composer, cx| {
            composer.append_follow_up(prompt, window, cx);
        });
        self.reveal_chat(window, cx);
        self.focus_conversation_input(window, cx);
    }

    pub(super) fn sync_project_name(&self, cx: &mut Context<'_, Self>) {
        if let Some(root) = self.tab.composer.read(cx).workspace_root() {
            let name = self.project_for_history(root, cx).name;
            self.tab.composer.update(cx, |composer, cx| {
                composer.set_workspace_display_name(&name, cx);
            });
            if let Some(workbench) = &self.tab.workbench {
                workbench.update(cx, |workbench, cx| {
                    workbench.set_project_name(name, cx);
                });
            }
        }
    }

    pub(super) fn open_workspace_section(
        &mut self,
        section: WorkbenchSection,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.leave_configuration(cx) {
            return;
        }
        self.park_tools(cx);
        if let Some(workbench) = &self.tab.workbench {
            self.tab.workbench_open = true;
            workbench.update(cx, |workbench, cx| {
                workbench.show_section(section, window, cx);
                workbench.prepare_to_show(window, cx);
            });
            cx.notify();
        }
    }

    pub(super) fn forget_project(
        &mut self,
        root: PathBuf,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(catalog) = self.projects.clone() else {
            return;
        };
        if self.tab.composer.read(cx).workspace_root().as_ref() == Some(&root) {
            if !self.can_write(cx) {
                return;
            }
            self.set_project(None, window, cx);
        }
        let sidebar = self.sidebar.clone();
        cx.spawn_in(window, async move |_, window| {
            let _ = catalog.forget(root).await;
            if let Ok(projects) = catalog.list().await {
                _ = sidebar.update_in(window, |sidebar, _, cx| sidebar.set_projects(projects, cx));
            }
        })
        .detach();
    }
}
