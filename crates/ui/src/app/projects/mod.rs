use std::path::{Path, PathBuf};

use gpui_kit::component::{WindowExt as _, notification::Notification};
use gpui_kit::{App, Context, Entity, Window};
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
    NewChat(Project),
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

    pub(super) fn choose_sidebar_project(&self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.project_access_available(cx) {
            self.tab
                .composer
                .update(cx, |composer, cx| composer.choose_new_project(window, cx));
        }
    }

    pub(super) fn register_project(
        &mut self,
        root: PathBuf,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.can_write(cx) && self.project_access_available(cx) {
            self.resolve_project(OpenProject::Register(root), window, cx);
        }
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
            self.start_navigation(Navigation::Project(project), window, cx);
        }
    }

    pub(super) fn prepare_project_chat(
        &mut self,
        project: Project,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.resolve_project(OpenProject::NewChat(project), window, cx);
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
        self.operation = Operation::OpeningProject;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let new_chat = matches!(action, OpenProject::NewChat(_) | OpenProject::Register(_));
            let result = match action {
                OpenProject::Register(root) | OpenProject::AttachPath(root) => {
                    catalog.add(root).await
                }
                OpenProject::Attach(project) | OpenProject::NewChat(project) => {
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
                            if new_chat {
                                main.new_project_tab(project, window, cx);
                            } else {
                                main.set_project(Some(project), window, cx);
                            }
                        }
                    }
                    Err(source) if generation == main.load_generation => {
                        main.present_composer_error(&MagentaError::ProjectSelection { source }, cx);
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
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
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
