use std::path::PathBuf;

use gpui_kit::{Context, Window};
use magenta_core::{Project, Timestamp};

use super::{MainView, history::Operation};
use crate::MagentaError;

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

    // A saved project can be opened before the sidebar catalog finishes loading,
    // or after the user has removed its shortcut.
    pub(super) fn project_for_history(&self, root: PathBuf, cx: &Context<'_, Self>) -> Project {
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
        let Some(catalog) = self.projects.clone() else {
            return;
        };
        // Canonicalize before exposing the folder to tools. During the lookup
        // the old selection stays visible and no turn can be submitted.
        let generation = self.load_generation;
        self.operation = Operation::Preparing;
        self.update_composer_availability(cx);
        self.operation_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = catalog.add(root).await;
            _ = view.update_in(window, |main, window, cx| {
                main.operation_task = None;
                main.operation = Operation::Idle;
                match result {
                    Ok(project) => {
                        main.refresh_projects(cx);
                        if generation == main.load_generation {
                            main.set_project(Some(project), window, cx);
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
        let root = project.as_ref().map(|project| project.root.clone());
        self.tab.composer.update(cx, |composer, cx| {
            composer.set_workspace(root.clone(), cx);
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

    pub(super) fn activate_project(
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
        self.set_project(Some(project.clone()), window, cx);
        if let Some(catalog) = self.projects.clone() {
            let sidebar = self.sidebar.clone();
            cx.spawn_in(window, async move |_, window| {
                let _ = catalog.touch(project).await;
                if let Ok(projects) = catalog.list().await {
                    _ = sidebar
                        .update_in(window, |sidebar, _, cx| sidebar.set_projects(projects, cx));
                }
            })
            .detach();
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
