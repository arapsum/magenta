use super::*;
use magenta_core::RepositoryDiff;

impl AgentWorkbench {
    pub(super) fn open_repository_diff(
        &mut self,
        path: String,
        area: RepositoryDiffArea,
        window: &Window,
        cx: &Context<'_, Self>,
    ) {
        let Some(project) = self.project.as_ref() else {
            return;
        };
        let root = project.root.clone();
        let repository = Arc::clone(&self.repository);
        self.git_review.load_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = repository.diff(root, path.clone(), area).await;
            _ = view.update_in(window, |workbench, window, cx| {
                workbench.git_review.load_task = None;
                if workbench.section != WorkbenchSection::Changes
                    || workbench.changes_view != ChangesView::WorkingTree
                {
                    return;
                }
                match result {
                    Ok(diff) if diff.path == path && diff.area == area => {
                        workbench.set_repository_diff(diff, window, cx);
                    }
                    Ok(_) => {
                        workbench.repository_error =
                            Some("The repository returned a different file or diff area.".into());
                    }
                    Err(error) => {
                        workbench.repository_error = Some(repository_error_message(&error));
                    }
                }
                cx.notify();
            });
        }));
    }

    fn set_repository_diff(
        &mut self,
        snapshot: RepositoryDiff,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let path = snapshot.path.clone();
        let existing = self.tab_index(&path);
        let diff_text = if snapshot.binary {
            "Binary, unsupported encoding or oversized file; a textual diff is unavailable.\n"
                .to_owned()
        } else if snapshot.unified_diff.is_empty() {
            "No textual changes in this area.\n".to_owned()
        } else {
            snapshot.unified_diff.clone()
        };
        let hunk_lines = parse_hunk_lines(&diff_text);
        let selected_hunk = existing
            .and_then(|index| self.tabs[index].diff.as_ref())
            .filter(|diff| diff.repository_area == Some(snapshot.area))
            .map_or(0, |diff| {
                diff.selected_hunk.min(hunk_lines.len().saturating_sub(1))
            });
        let diff_editor = Self::new_editor(window, cx, "diff");
        let gutter = apply_diff(&diff_editor, &diff_text, window, cx);
        self.git_review.invalidate_diff(&snapshot);
        let area = snapshot.area;
        let diff = WorkbenchDiff {
            gutter: Some(gutter),
            editor: Some(diff_editor),
            raw: diff_text,
            call_id: String::new(),
            kind: WorkspaceChangeKind::Modify,
            state: WorkspaceChangeState::Committed,
            error: None,
            hunk_lines,
            selected_hunk,
            repository_area: Some(area),
            repository_diff: Some(Arc::new(snapshot)),
        };
        let index = if let Some(index) = existing {
            index
        } else {
            let editor = Self::new_editor(window, cx, "text");
            self.tabs.push(WorkbenchTab::loading(path.clone(), editor));
            self.tabs.len() - 1
        };
        let tab = &mut self.tabs[index];
        tab.diff = Some(diff);
        tab.mode = WorkbenchViewMode::Diff;
        tab.state = TabLoadState::Ready;
        self.activate_tab(path.clone(), cx);
        self.position_active_diff(&path, window, cx);
        if window.viewport_size().width < COMPACT_WIDTH {
            self.explorer_open = false;
            self.focus_active_file(window, cx);
        }
    }

    pub(super) fn move_reviewed_hunk(
        &mut self,
        snapshot: Arc<RepositoryDiff>,
        selected_hunk: usize,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.repository_operation.is_some()
            || self.git_review.load_task.is_some()
            || !snapshot.hunk_staging
            || self.active_path.as_ref() != Some(&snapshot.path)
            || !self.tab_index(&snapshot.path).is_some_and(|index| {
                self.tabs[index].diff.as_ref().is_some_and(|diff| {
                    diff.selected_hunk == selected_hunk && shows_snapshot(diff, &snapshot)
                })
            })
        {
            return;
        }
        let Some(project) = self.project.as_ref() else {
            return;
        };
        let root = project.root.clone();
        let repository = Arc::clone(&self.repository);
        self.repository_error = None;
        self.pending_commit = None;
        self.git_review.action_error = None;
        self.repository_operation = Some(cx.spawn_in(window, async move |view, window| {
            let result = repository
                .apply_hunk(root, (*snapshot).clone(), selected_hunk)
                .await;
            _ = view.update_in(window, |workbench, window, cx| {
                workbench.repository_operation = None;
                if let Err(error) = result {
                    workbench.git_review.action_error = Some(repository_error_message(&error));
                }
                workbench.refresh_repository(cx);
                if workbench.section == WorkbenchSection::Changes
                    && workbench.changes_view == ChangesView::WorkingTree
                    && workbench.active_path.as_ref() == Some(&snapshot.path)
                    && workbench.git_review.load_task.is_none()
                    && workbench.tab_index(&snapshot.path).is_some_and(|index| {
                        workbench.tabs[index]
                            .diff
                            .as_ref()
                            .is_some_and(|diff| shows_snapshot(diff, &snapshot))
                    })
                {
                    workbench.open_repository_diff(
                        snapshot.path.clone(),
                        snapshot.area,
                        window,
                        cx,
                    );
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}

fn shows_snapshot(diff: &WorkbenchDiff, snapshot: &Arc<RepositoryDiff>) -> bool {
    diff.repository_diff
        .as_ref()
        .is_some_and(|current| Arc::ptr_eq(current, snapshot))
}
