use super::*;
use crate::components::visual::tabbable_button;

mod branch_render;
mod branches;
mod filters;
mod handoff;
mod render;
mod review;
mod review_render;
mod worktree;

pub(super) use branches::BranchReview;
pub(super) use filters::{ChangeFilter, kind_label, status_marker};
pub(super) use review::GitReview;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum ChangesView {
    #[default]
    WorkingTree,
    Branch,
}

pub(super) fn branch_label(status: &RepositoryStatus) -> &str {
    if status.detached {
        "Detached HEAD"
    } else {
        status.branch.as_deref().unwrap_or("Repository")
    }
}

impl AgentWorkbench {
    pub(crate) fn current_branch(&self) -> Option<&str> {
        self.repository_status.as_ref().map(branch_label)
    }

    pub(crate) fn project_git(&self) -> Option<(PathBuf, Option<String>)> {
        let project = self.project.as_ref()?;
        let summary = self.repository_status.as_ref().map(|status| {
            let branch = branch_label(status);
            match status.changes.len() {
                0 if status.unborn => format!("{branch} · No commits"),
                0 => format!("{branch} · Clean"),
                1 => format!("{branch} · 1 change"),
                count => format!("{branch} · {count} changes"),
            }
        });
        Some((project.root.clone(), summary))
    }

    pub fn show_section(
        &mut self,
        section: WorkbenchSection,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.bookmarks = None;
        self.section = section;
        self.explorer_open = true;

        if section == WorkbenchSection::Changes {
            self.refresh_repository(cx);
            self.start_repository_poll(window, cx);
        } else {
            self.repository_poll_task.take();
            self.git_review.stop_preview_load();
            self.branch_review.stop_refresh();
            self.branch_review.close_preview();
        }

        cx.notify();
    }

    pub(super) fn start_repository_poll(&mut self, window: &Window, cx: &Context<'_, Self>) {
        if self.repository_poll_task.is_some() {
            return;
        }

        self.repository_poll_task = Some(cx.spawn_in(window, async move |view, window| {
            loop {
                window
                    .background_executor()
                    .timer(Duration::from_secs(2))
                    .await;

                let keep_polling = view
                    .update_in(window, |workbench, _, cx| {
                        if workbench.section != WorkbenchSection::Changes
                            || workbench.project.is_none()
                        {
                            workbench.repository_poll_task = None;
                            return false;
                        }

                        if workbench.repository_task.is_none() {
                            workbench.refresh_repository(cx);
                        }
                        true
                    })
                    .unwrap_or(false);

                if !keep_polling {
                    break;
                }
            }
        }));
    }

    pub fn begin_agent_run(&mut self, cx: &mut Context<'_, Self>) {
        self.run_changes.clear();
        self.run_baseline = self
            .repository_status
            .as_ref()
            .map(|status| {
                status
                    .changes
                    .iter()
                    .map(|change| change.path.clone())
                    .collect()
            })
            .unwrap_or_default();
        self.refresh_repository(cx);
        cx.notify();
    }

    /// On return from another tab or app, update the active checkout once.
    /// Changes already polls while visible. Never interrupt an in-flight read.
    pub(crate) fn resume_project_status(&mut self, cx: &mut Context<'_, Self>) {
        if self.repository_poll_task.is_none() && self.repository_task.is_none() {
            self.refresh_repository(cx);
        }
    }

    pub(super) fn refresh_repository(&mut self, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project.clone() else {
            return;
        };
        self.repository_generation = self.repository_generation.wrapping_add(1);
        let generation = self.repository_generation;
        self.repository_loading = true;
        if self.repository_status.is_none() && self.repository_error.is_none() {
            cx.notify();
        }
        let repository = Arc::clone(&self.repository);
        self.repository_task = Some(cx.spawn(async move |view, cx| {
            let result = repository.status(project.root).await;
            _ = view.update(cx, |workbench, cx| {
                if workbench.repository_generation != generation {
                    return;
                }
                workbench.repository_task = None;
                workbench.repository_loading = false;
                let changed = match result {
                    Ok(status) => {
                        let changed = workbench.repository_status.as_ref() != Some(&status);
                        if changed {
                            workbench.tree_status = Arc::new(explorer::TreeStatus::new(&status));
                        }
                        if workbench.repository_status.replace(status).is_none() {
                            workbench.repository_error = None;
                        }
                        changed
                    }
                    Err(error) => {
                        let message = repository_error_message(&error);
                        let changed = workbench.repository_status.take().is_some()
                            || workbench.repository_error.as_ref() != Some(&message);
                        workbench.tree_status = Arc::default();
                        workbench.repository_error = Some(message);
                        changed
                    }
                };
                workbench.refresh_branch_review(cx);
                workbench.refresh_reviewed_diffs(cx);
                if changed {
                    cx.notify();
                }
            });
        }));
    }

    fn mutate_repository_paths(
        &mut self,
        paths: Vec<String>,
        stage: bool,
        cx: &mut Context<'_, Self>,
    ) {
        if self.repository_operation.is_some() {
            return;
        }
        let Some(project) = self.project.clone() else {
            return;
        };
        let repository = Arc::clone(&self.repository);
        self.repository_error = None;
        self.pending_commit = None;

        self.repository_operation = Some(cx.spawn(async move |view, cx| {
            let result = if stage {
                repository.stage(project.root, paths).await
            } else {
                repository.unstage(project.root, paths).await
            };
            _ = view.update(cx, |workbench, cx| {
                workbench.repository_operation = None;
                if let Err(error) = result {
                    workbench.repository_error = Some(repository_error_message(&error));
                }
                workbench.refresh_repository(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn prepare_commit(&mut self, cx: &mut Context<'_, Self>) {
        let message = self.commit_input.read(cx).value().trim().to_owned();

        if message.is_empty() {
            self.commit_error = Some("Enter a commit message first.".to_owned());
            cx.notify();
            return;
        }

        self.commit_error = None;
        self.pending_commit = Some(message);
        cx.notify();
    }

    fn commit_repository(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(project) = self.project.clone() else {
            return;
        };
        let Some(message) = self.pending_commit.take() else {
            return;
        };

        let repository = Arc::clone(&self.repository);
        self.commit_error = None;
        self.last_commit = None;

        self.repository_operation = Some(cx.spawn_in(window, async move |view, window| {
            let result = repository.commit(project.root, message).await;
            _ = view.update_in(window, |workbench, window, cx| {
                workbench.repository_operation = None;
                match result {
                    Ok(commit) => {
                        workbench.last_commit =
                            Some(format!("Committed {} · {}", commit.oid, commit.summary));
                        workbench
                            .commit_input
                            .update(cx, |input, cx| input.set_value("", window, cx));
                    }
                    Err(error) => {
                        workbench.commit_error = Some(repository_error_message(&error));
                    }
                }

                workbench.refresh_repository(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }
}

fn repository_error_message(error: &magenta_core::RepositoryError) -> String {
    match error.kind {
        magenta_core::RepositoryErrorKind::GitUnavailable => {
            "Git is not installed or could not be started.".to_owned()
        }
        magenta_core::RepositoryErrorKind::NotRepository => {
            "This workspace is not a Git repository.".to_owned()
        }
        magenta_core::RepositoryErrorKind::WorkspaceIsNotRepositoryRoot => {
            "Open the repository root as the project to use Changes.".to_owned()
        }
        _ => error.source.to_string(),
    }
}
