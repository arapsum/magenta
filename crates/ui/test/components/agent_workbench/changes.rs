use super::*;
use futures_channel::oneshot;
use gpui_kit::{
    AppContext as _, Entity, Modifiers, VisualTestContext, WindowHandle, component::Root,
};
use magenta_core::{
    RepositoryBranchChanges, RepositoryBranchComparison, RepositoryBranchDiff,
    RepositoryBranchFile, RepositoryChange, RepositoryChangeKind, RepositoryError,
    RepositoryErrorKind,
};

#[derive(Default)]
struct ChangesRepository {
    delayed_diff: Mutex<Option<oneshot::Receiver<RepositoryBranchDiff>>>,
    delay_worktree: Mutex<Option<oneshot::Receiver<()>>>,
    external_filter: bool,
    working_version: Mutex<usize>,
    moved_hunks: Mutex<Vec<(RepositoryDiff, usize)>>,
}

impl RepositoryAccess for ChangesRepository {
    fn status(&self, root: PathBuf) -> RepositoryFuture<RepositoryStatus> {
        let external_filter = self.external_filter;
        Box::pin(async move {
            if root.ends_with("non-repository") {
                return Err(RepositoryError::new(
                    RepositoryErrorKind::NotRepository,
                    std::io::Error::other("Not a repository"),
                ));
            }
            if external_filter {
                return Err(RepositoryError::new(
                    RepositoryErrorKind::Unsupported,
                    std::io::Error::other("Tracked files use external Git filters"),
                ));
            }
            Ok(RepositoryStatus {
                branch: Some("feature".into()),
                detached: false,
                unborn: false,
                changes: vec![
                    RepositoryChange {
                        path: "src/shared.rs".into(),
                        original_path: None,
                        staged: Some(RepositoryChangeKind::Modified),
                        unstaged: Some(RepositoryChangeKind::Modified),
                    },
                    RepositoryChange {
                        path: "README.md".into(),
                        original_path: None,
                        staged: None,
                        unstaged: Some(RepositoryChangeKind::Untracked),
                    },
                ],
            })
        })
    }

    fn diff(
        &self,
        _: PathBuf,
        path: String,
        area: RepositoryDiffArea,
    ) -> RepositoryFuture<RepositoryDiff> {
        let version = *self.working_version.lock().unwrap();
        let wait = self.delay_worktree.lock().unwrap().take();
        Box::pin(async move {
            if let Some(wait) = wait {
                let _ = wait.await;
            }
            Ok(RepositoryDiff {
                hunk_staging: path == "src/shared.rs",
                path,
                area,
                unified_diff: format!("@@ -1 +1 @@\n-old\n+version {version}\n"),
                binary: false,
            })
        })
    }

    fn stage(&self, _: PathBuf, _: Vec<String>) -> RepositoryFuture<()> {
        panic!("review must never stage files")
    }

    fn unstage(&self, _: PathBuf, _: Vec<String>) -> RepositoryFuture<()> {
        panic!("review must never unstage files")
    }

    fn apply_hunk(&self, _: PathBuf, diff: RepositoryDiff, hunk: usize) -> RepositoryFuture<()> {
        self.moved_hunks.lock().unwrap().push((diff, hunk));
        *self.working_version.lock().unwrap() += 1;
        Box::pin(async { Ok(()) })
    }

    fn commit(&self, _: PathBuf, _: String) -> RepositoryFuture<RepositoryCommit> {
        panic!("review must never commit")
    }

    fn local_branches(&self, _: PathBuf) -> RepositoryFuture<Vec<String>> {
        Box::pin(async { Ok(vec!["main".into(), "release".into()]) })
    }

    fn branch_changes(
        &self,
        _: PathBuf,
        base: String,
    ) -> RepositoryFuture<RepositoryBranchChanges> {
        Box::pin(async move {
            let files = if base == "main" {
                vec![
                    RepositoryBranchFile {
                        path: "src/shared.rs".into(),
                        original_path: None,
                        kind: RepositoryChangeKind::Modified,
                    },
                    RepositoryBranchFile {
                        path: "docs/review.md".into(),
                        original_path: Some("src/notes.md".into()),
                        kind: RepositoryChangeKind::Renamed,
                    },
                ]
            } else {
                vec![RepositoryBranchFile {
                    path: "RELEASE.md".into(),
                    original_path: None,
                    kind: RepositoryChangeKind::Added,
                }]
            };
            Ok(RepositoryBranchChanges {
                comparison: RepositoryBranchComparison {
                    base,
                    base_oid: "a".repeat(40),
                    merge_base_oid: "b".repeat(40),
                    head_oid: "c".repeat(40),
                },
                files,
            })
        })
    }

    fn branch_diff(
        &self,
        _: PathBuf,
        _: RepositoryBranchComparison,
        _: RepositoryBranchFile,
    ) -> RepositoryFuture<RepositoryBranchDiff> {
        let delayed = self.delayed_diff.lock().unwrap().take();
        Box::pin(async move {
            match delayed {
                Some(gate) => gate
                    .await
                    .map_err(|error| RepositoryError::new(RepositoryErrorKind::Other, error)),
                None => Ok(RepositoryBranchDiff::Text(
                    "@@ -1 +1 @@\n-old\n+committed\n".into(),
                )),
            }
        })
    }

    fn branch_commit_summaries(
        &self,
        _: PathBuf,
        comparison: RepositoryBranchComparison,
    ) -> RepositoryFuture<Vec<RepositoryCommit>> {
        Box::pin(async move {
            Ok(vec![RepositoryCommit {
                oid: comparison.head_oid,
                summary: "Review committed changes".into(),
            }])
        })
    }
}

fn changes_panel(
    cx: &mut TestAppContext,
    width: f32,
    repository: Arc<ChangesRepository>,
) -> (WindowHandle<Root>, Entity<AgentWorkbench>) {
    changes_with_files(cx, width, repository, Arc::new(TestProjects::default()))
}

fn changes_with_files(
    cx: &mut TestAppContext,
    width: f32,
    repository: Arc<ChangesRepository>,
    projects: Arc<TestProjects>,
) -> (WindowHandle<Root>, Entity<AgentWorkbench>) {
    cx.update(gpui_kit::init);
    let workbench = std::rc::Rc::new(std::cell::RefCell::new(None));
    let slot = workbench.clone();
    let window = cx.open_window(size(px(width), px(640.)), move |window, cx| {
        let workbench = cx.new(|cx| {
            let mut workbench = AgentWorkbench::new(
                ProjectCatalog::new(projects.clone(), projects),
                repository,
                window,
                cx,
            );
            workbench.set_project(Some(project()), window, cx);
            workbench.show_section(WorkbenchSection::Changes, window, cx);
            workbench
        });
        slot.replace(Some(workbench.clone()));
        Root::new(workbench, window, cx)
    });
    cx.run_until_parked();
    (window, workbench.take().unwrap())
}

fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let bounds = visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("missing {selector}"));
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn filters_worktree_areas_and_committed_paths_through_the_keyboard(cx: &mut TestAppContext) {
    let (window, workbench) = changes_panel(cx, 960., Arc::new(ChangesRepository::default()));
    workbench.read_with(cx, |workbench, _| {
        assert_eq!(
            workbench.project_git(),
            Some((project().root, Some("feature · 2 changes".into())))
        );
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();

    click(&mut visual, "changes-path-filter");
    visual.simulate_input("SRC/");
    assert!(
        visual
            .debug_bounds("view-change-Staged-src/shared.rs")
            .is_some()
    );
    assert!(
        visual
            .debug_bounds("view-change-Unstaged-src/shared.rs")
            .is_some()
    );
    assert!(
        visual
            .debug_bounds("view-change-Unstaged-README.md")
            .is_none()
    );

    visual.simulate_keystrokes("tab");
    visual.update(|window, cx| window.draw(cx).clear(cx));
    window
        .update(cx, |_, window, cx| {
            assert!(workbench.read(cx).change_status_focus.is_focused(window));
        })
        .unwrap();
    visual.simulate_keystrokes("enter down down enter");
    visual.run_until_parked();
    assert!(
        visual
            .debug_bounds("view-change-Staged-src/shared.rs")
            .is_some()
    );
    assert!(
        visual
            .debug_bounds("view-change-Unstaged-src/shared.rs")
            .is_none()
    );

    click(&mut visual, "changes-branch");
    assert!(visual.debug_bounds("branch-change-src/shared.rs").is_some());
    assert!(
        visual
            .debug_bounds("branch-change-docs/review.md")
            .is_some()
    );
    assert!(
        visual
            .debug_bounds("view-change-Staged-src/shared.rs")
            .is_none()
    );

    click(&mut visual, "changes-status-filter");
    visual.simulate_keystrokes("down down down down down enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("branch-change-src/shared.rs").is_none());
    assert!(
        visual
            .debug_bounds("branch-change-docs/review.md")
            .is_some()
    );
    click(&mut visual, "branch-change-docs/review.md");
    assert!(visual.debug_bounds("branch-diff-preview").is_some());
    click(&mut visual, "close-branch-diff");
    click(&mut visual, "clear-change-filters");
    assert!(visual.debug_bounds("branch-change-src/shared.rs").is_some());
    assert!(visual.debug_bounds("clear-change-filters").is_none());
    workbench.read_with(cx, |workbench, _| assert!(workbench.tabs.is_empty()));
}

#[gpui_kit::test]
fn changing_base_discards_a_pending_diff_and_project_switch_clears_git(cx: &mut TestAppContext) {
    let (reply, pending) = oneshot::channel();
    let (window, workbench) = changes_panel(
        cx,
        960.,
        Arc::new(ChangesRepository {
            delayed_diff: Mutex::new(Some(pending)),
            ..ChangesRepository::default()
        }),
    );
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "changes-branch");
    click(&mut visual, "branch-change-src/shared.rs");
    assert!(visual.debug_bounds("branch-diff-preview").is_some());

    click(&mut visual, "branch-base");
    visual.simulate_keystrokes("down down enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("branch-change-RELEASE.md").is_some());
    _ = reply.send(RepositoryBranchDiff::Text("stale old base".into()));
    visual.run_until_parked();
    assert!(visual.debug_bounds("branch-diff-preview").is_none());

    window
        .update(cx, |_, window, cx| {
            let other = Project {
                root: "/workspace/non-repository".into(),
                ..project()
            };
            workbench.update(cx, |workbench, cx| {
                workbench.set_project(Some(other), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    workbench.read_with(cx, |workbench, _| {
        assert_eq!(
            workbench.project_git(),
            Some(("/workspace/non-repository".into(), None))
        );
    });
}

#[gpui_kit::test]
fn compact_branch_preview_returns_to_the_comparison_list(cx: &mut TestAppContext) {
    let (window, _) = changes_panel(cx, 360., Arc::new(ChangesRepository::default()));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "changes-branch");
    click(&mut visual, "branch-change-src/shared.rs");
    assert!(visual.debug_bounds("branch-diff-preview").is_some());
    assert!(visual.debug_bounds("changes-path-filter").is_none());
    click(&mut visual, "close-branch-diff");
    assert!(visual.debug_bounds("branch-change-src/shared.rs").is_some());
    assert!(visual.debug_bounds("branch-diff-preview").is_none());
}

#[gpui_kit::test]
fn committed_review_is_available_when_worktree_status_cannot_run(cx: &mut TestAppContext) {
    let (window, workbench) = changes_panel(
        cx,
        960.,
        Arc::new(ChangesRepository {
            external_filter: true,
            ..ChangesRepository::default()
        }),
    );
    workbench.read_with(cx, |workbench, _| {
        assert_eq!(workbench.project_git(), Some((project().root, None)));
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "changes-branch");
    assert!(visual.debug_bounds("branch-change-src/shared.rs").is_some());
}

#[gpui_kit::test]
fn sends_the_selected_hunk_and_invalidates_a_mark_when_the_diff_changes(cx: &mut TestAppContext) {
    let repository = Arc::new(ChangesRepository::default());
    let (window, _) = changes_panel(cx, 960., repository.clone());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();

    click(&mut visual, "view-change-Unstaged-src/shared.rs");
    click(&mut visual, "move-reviewed-hunk");
    {
        let requests = repository.moved_hunks.lock().unwrap().clone();
        let [(diff, hunk)] = requests.as_slice() else {
            panic!("expected one hunk operation");
        };
        assert_eq!(*hunk, 0);
        assert_eq!(diff.path, "src/shared.rs");
        assert_eq!(diff.area, RepositoryDiffArea::Unstaged);
        assert!(diff.unified_diff.contains("+version 0"));
    }
    click(&mut visual, "mark-git-reviewed");
    assert!(visual.debug_bounds("git-diff-reviewed").is_some());
    *repository.working_version.lock().unwrap() += 1;
    click(&mut visual, "refresh-repository");
    assert!(visual.debug_bounds("mark-git-reviewed").is_some());
    assert!(visual.debug_bounds("git-diff-reviewed").is_none());
}

#[gpui_kit::test]
fn gathers_worktree_comments_into_one_unsent_request(cx: &mut TestAppContext) {
    use super::super::AgentWorkbenchEvent;

    let (window, workbench) = changes_panel(cx, 960., Arc::new(ChangesRepository::default()));
    let prompts = Arc::new(Mutex::new(Vec::new()));
    let seen = prompts.clone();
    let _subscription = window
        .update(cx, |_, _, cx| {
            workbench.update(cx, |_, cx| {
                cx.subscribe(&cx.entity(), move |_, _, event: &AgentWorkbenchEvent, _| {
                    if let AgentWorkbenchEvent::PrepareDraft { root, prompt } = event {
                        assert_eq!(root, &project().root);
                        seen.lock().unwrap().push(prompt.clone());
                    }
                })
            })
        })
        .unwrap();

    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    for (selector, feedback) in [
        ("view-change-Unstaged-src/shared.rs", "Explain this change."),
        ("view-change-Staged-src/shared.rs", "Update its test."),
    ] {
        click(&mut visual, selector);
        click(&mut visual, "write-review-comment");
        visual.simulate_input(feedback);
        click(&mut visual, "add-review-comment");
    }
    assert_eq!(*prompts.lock().unwrap(), Vec::<String>::new());
    click(&mut visual, "prepare-review-draft");
    let draft = prompts.lock().unwrap().clone();
    assert_eq!(draft.len(), 1);
    assert!(draft[0].contains("src/shared.rs (Working tree, -1 +1)"));
    assert!(draft[0].contains("src/shared.rs (Staged, -1 +1)"));
    assert!(draft[0].contains("Explain this change."));
    assert!(draft[0].contains("Update its test."));
}

#[gpui_kit::test]
fn compact_handoff_previews_and_copies_committed_markdown(cx: &mut TestAppContext) {
    let (window, _) = changes_panel(cx, 360., Arc::new(ChangesRepository::default()));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "changes-branch");
    click(&mut visual, "open-pr-handoff");
    assert!(visual.debug_bounds("pr-handoff-preview").is_some());
    assert!(visual.debug_bounds("branch-change-src/shared.rs").is_none());
    click(&mut visual, "copy-pr-handoff");
    let source = visual.read_from_clipboard().unwrap().text().unwrap();
    assert!(source.contains("Review committed changes"));
    assert!(source.contains("## Testing"));
    assert!(source.contains("src\\/shared\\.rs"));
    click(&mut visual, "close-pr-handoff");
    assert!(visual.debug_bounds("branch-change-src/shared.rs").is_some());
}

#[gpui_kit::test]
fn file_mode_loads_source_once_and_keeps_the_patch_after_a_read_failure(cx: &mut TestAppContext) {
    for missing in [false, true] {
        let projects = Arc::new(TestProjects::default());
        projects
            .documents
            .lock()
            .unwrap()
            .push(Box::pin(async move {
                if missing {
                    return Err(magenta_core::WorkspaceError::new(std::io::Error::from(
                        std::io::ErrorKind::NotFound,
                    )));
                }
                Ok(WorkspaceDocument {
                    path: "src/shared.rs".into(),
                    content: "current source".into(),
                    language: "rust".into(),
                })
            }));
        let (window, bench) = changes_with_files(
            cx,
            960.,
            Arc::new(ChangesRepository::default()),
            projects.clone(),
        );
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        click(&mut visual, "view-change-Unstaged-src/shared.rs");
        for mode in [
            WorkbenchViewMode::File,
            WorkbenchViewMode::Diff,
            WorkbenchViewMode::File,
        ] {
            visual.update(|w, cx| bench.update(cx, |bench, cx| bench.set_view_mode(mode, w, cx)));
            visual.run_until_parked();
            bench.read_with(cx, |bench, cx| {
                let tab = &bench.tabs[0];
                assert_eq!(tab.mode, mode);
                if mode == WorkbenchViewMode::Diff {
                    assert_eq!(*tab.display_state(), TabLoadState::Ready);
                    assert!(tab.diff.as_ref().unwrap().raw.contains("+version 0"));
                } else if missing {
                    assert!(matches!(tab.state, TabLoadState::Failed(_)));
                } else {
                    assert_eq!(tab.editor.read(cx).value().as_ref(), "current source");
                }
            });
        }
        assert!(projects.documents.lock().unwrap().is_empty());
    }
}

#[gpui_kit::test]
fn suspending_changes_drops_the_pending_preview_and_poll(cx: &mut TestAppContext) {
    let repository = Arc::new(ChangesRepository::default());
    let (release, wait) = oneshot::channel();
    *repository.delay_worktree.lock().unwrap() = Some(wait);
    let (window, bench) = changes_panel(cx, 360., repository.clone());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "view-change-Unstaged-src/shared.rs");
    assert!(repository.delay_worktree.lock().unwrap().is_none());
    let notes = cx.update(|cx| cx.focus_handle());
    visual.update(|w, cx| {
        bench.update(cx, |bench, _| {
            assert!(bench.needs_poll_change(false));
            bench.suspend();
            assert!(!bench.needs_poll_change(false));
        });
        notes.focus(w, cx);
    });
    let _ = release.send(());
    visual.run_until_parked();
    visual.update(|w, cx| {
        assert!(notes.is_focused(w));
        bench.update(cx, |bench, cx| {
            assert!(bench.tabs.is_empty());
            bench.prepare_to_show(w, cx);
            assert!(!bench.needs_poll_change(true));
        });
    });
}
