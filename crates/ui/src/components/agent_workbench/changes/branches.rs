use super::{handoff::HandoffPreview, *};
use magenta_core::{
    RepositoryBranchChanges, RepositoryBranchComparison, RepositoryBranchDiff, RepositoryBranchFile,
};

#[derive(Default)]
pub(in crate::components::agent_workbench) struct BranchReview {
    pub(super) branches: Vec<String>,
    pub(super) base: Option<String>,
    pub(super) changes: Option<Arc<RepositoryBranchChanges>>,
    pub(super) error: Option<String>,
    pub(super) refresh_task: Option<Task<()>>,
    pub(super) preview: Option<BranchPreview>,
    pub(super) reviewed: HashSet<PathBuf>,
    pub(super) handoff: Option<HandoffPreview>,
    pub(super) handoff_task: Option<Task<()>>,
    diff_task: Option<Task<()>>,
}

pub(super) struct BranchPreview {
    pub(super) file: RepositoryBranchFile,
    pub(super) comparison: RepositoryBranchComparison,
    pub(super) state: BranchPreviewState,
    pub(super) reviewable: bool,
}

pub(super) enum BranchPreviewState {
    Loading,
    Ready(Entity<EditorState>, String),
    Message(String),
}

impl BranchReview {
    pub(in crate::components::agent_workbench) fn stop_refresh(&mut self) {
        self.refresh_task.take();
    }

    pub(in crate::components::agent_workbench) fn close_preview(&mut self) -> bool {
        self.diff_task.take();
        self.handoff_task.take();
        let diff = self.preview.take().is_some();
        self.handoff.take().is_some() || diff
    }

    pub(in crate::components::agent_workbench) const fn has_preview(&self) -> bool {
        self.preview.is_some() || self.handoff.is_some()
    }

    fn update_snapshot(
        &mut self,
        branches: Vec<String>,
        base: Option<String>,
        changes: Option<RepositoryBranchChanges>,
        error: Option<String>,
    ) -> bool {
        if self.branches == branches
            && self.base == base
            && self.changes.as_deref() == changes.as_ref()
            && self.error == error
        {
            return false;
        }

        if self.preview.as_ref().is_some_and(|preview| {
            changes.as_ref().map(|result| &result.comparison) != Some(&preview.comparison)
        }) {
            self.diff_task.take();
            if let Some(preview) = self.preview.as_mut() {
                preview.state = BranchPreviewState::Message(
                    "The branch comparison changed. Open a file from the refreshed list.".into(),
                );
            }
        }
        if self.changes.as_deref().map(|result| &result.comparison)
            != changes.as_ref().map(|result| &result.comparison)
        {
            self.reviewed.clear();
            self.handoff_task.take();
            self.handoff = None;
        }
        self.branches = branches;
        self.base = base;
        self.changes = changes.map(Arc::new);
        self.error = error;
        true
    }
}

impl AgentWorkbench {
    pub(super) fn show_changes_view(&mut self, view: ChangesView, cx: &mut Context<'_, Self>) {
        if self.changes_view == view {
            return;
        }
        self.changes_view = view;
        if view == ChangesView::Branch {
            self.git_review.stop_preview_load();
            self.refresh_branch_review(cx);
        } else {
            self.branch_review.stop_refresh();
            self.branch_review.close_preview();
        }
        cx.notify();
    }

    pub(super) fn refresh_branch_review(&mut self, cx: &Context<'_, Self>) {
        if self.section != WorkbenchSection::Changes
            || self.changes_view != ChangesView::Branch
            || self.branch_review.refresh_task.is_some()
        {
            return;
        }
        let Some(project) = self.project.as_ref() else {
            return;
        };
        if self
            .repository_status
            .as_ref()
            .is_some_and(|status| status.unborn)
        {
            if self.branch_review.has_preview() {
                self.explorer_open = true;
            }
            self.branch_review = BranchReview::default();
            return;
        }

        let root = project.root.clone();
        let head_branch = self
            .repository_status
            .as_ref()
            .and_then(|status| status.branch.clone());
        let chosen_base = self.branch_review.base.clone();
        let repository = Arc::clone(&self.repository);
        let session_generation = self.session_generation;
        self.branch_review.refresh_task = Some(cx.spawn(async move |view, cx| {
            let (branches, base, changes, error) =
                match repository.local_branches(root.clone()).await {
                    Ok(branches) => {
                        let base =
                            default_base(&branches, chosen_base.as_deref(), head_branch.as_deref());
                        let (changes, error) = if let Some(base) = &base {
                            match repository.branch_changes(root, base.clone()).await {
                                Ok(changes) => (Some(changes), None),
                                Err(error) => (None, Some(repository_error_message(&error))),
                            }
                        } else {
                            (None, None)
                        };
                        (branches, base, changes, error)
                    }
                    Err(error) => (
                        Vec::new(),
                        chosen_base,
                        None,
                        Some(repository_error_message(&error)),
                    ),
                };

            _ = view.update(cx, |workbench, cx| {
                if workbench.session_generation == session_generation {
                    workbench.branch_review.refresh_task = None;
                    let was_loading_initial = workbench.branch_review.changes.is_none()
                        && workbench.branch_review.error.is_none();
                    let had_preview = workbench.branch_review.has_preview();
                    if workbench
                        .branch_review
                        .update_snapshot(branches, base, changes, error)
                        || was_loading_initial
                    {
                        if had_preview && !workbench.branch_review.has_preview() {
                            workbench.explorer_open = true;
                        }
                        cx.notify();
                    }
                }
            });
        }));
    }

    pub(super) fn select_branch_base(&mut self, base: String, cx: &mut Context<'_, Self>) {
        if self.branch_review.base.as_ref() == Some(&base)
            || !self.branch_review.branches.contains(&base)
        {
            return;
        }
        self.branch_review.stop_refresh();
        self.branch_review.close_preview();
        self.branch_review.reviewed.clear();
        self.branch_review.base = Some(base);
        self.branch_review.changes = None;
        self.branch_review.error = None;
        self.refresh_branch_review(cx);
        cx.notify();
    }

    pub(super) fn open_branch_diff(
        &mut self,
        comparison: RepositoryBranchComparison,
        file: RepositoryBranchFile,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(project) = &self.project else {
            return;
        };
        if self.branch_review.changes.as_ref().is_none_or(|snapshot| {
            snapshot.comparison != comparison || !snapshot.files.contains(&file)
        }) {
            return;
        }

        let repository = Arc::clone(&self.repository);
        let root = project.root.clone();
        let session_generation = self.session_generation;
        self.branch_review.close_preview();
        self.branch_review.preview = Some(BranchPreview {
            file: file.clone(),
            comparison: comparison.clone(),
            state: BranchPreviewState::Loading,
            reviewable: false,
        });
        if window.viewport_size().width < COMPACT_WIDTH {
            self.explorer_open = false;
            self.panel_focus.focus(window, cx);
        }
        self.branch_review.diff_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = repository
                .branch_diff(root, comparison.clone(), file.clone())
                .await;
            _ = view.update_in(window, |workbench, window, cx| {
                if workbench.session_generation != session_generation {
                    return;
                }
                let Some(preview) = workbench.branch_review.preview.as_mut() else {
                    return;
                };
                if preview.file != file
                    || preview.comparison != comparison
                    || !matches!(preview.state, BranchPreviewState::Loading)
                {
                    return;
                }
                workbench.branch_review.diff_task = None;
                preview.reviewable = result.is_ok();
                preview.state = match result {
                    Ok(RepositoryBranchDiff::Text(text)) if !text.is_empty() => {
                        let editor = Self::new_editor(window, cx, "diff");
                        apply_diff(&editor, &text, window, cx);
                        BranchPreviewState::Ready(editor, text)
                    }
                    Ok(RepositoryBranchDiff::Text(_)) => {
                        BranchPreviewState::Message("No textual changes in this file.".into())
                    }
                    Ok(RepositoryBranchDiff::Binary) => BranchPreviewState::Message(
                        "Text diff unavailable for this binary file.".into(),
                    ),
                    Ok(RepositoryBranchDiff::Oversized) => BranchPreviewState::Message(
                        "This diff exceeds the 1 MiB preview limit.".into(),
                    ),
                    Err(error) => BranchPreviewState::Message(repository_error_message(&error)),
                };
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(in crate::components::agent_workbench) fn close_branch_preview(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if !self.branch_review.close_preview() {
            return false;
        }
        if window.viewport_size().width < COMPACT_WIDTH {
            self.explorer_open = true;
        }
        self.panel_focus.focus(window, cx);
        cx.notify();
        true
    }

    pub(super) fn toggle_branch_review(
        &mut self,
        comparison: &RepositoryBranchComparison,
        file: &RepositoryBranchFile,
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .branch_review
            .changes
            .as_deref()
            .is_some_and(|snapshot| {
                snapshot.comparison == *comparison && snapshot.files.contains(file)
            })
        {
            if !self.branch_review.reviewed.remove(&file.path) {
                self.branch_review.reviewed.insert(file.path.clone());
            }
            cx.notify();
        }
    }
}

fn default_base(branches: &[String], selected: Option<&str>, head: Option<&str>) -> Option<String> {
    if let Some(selected) = selected {
        return Some(selected.to_owned());
    }
    let find = |candidate: &str| branches.iter().find(|branch| *branch == candidate);
    ["main", "master", "trunk"]
        .into_iter()
        .filter(|branch| Some(*branch) != head)
        .find_map(find)
        .or_else(|| branches.iter().find(|branch| Some(branch.as_str()) != head))
        .or_else(|| branches.first())
        .cloned()
}
