pub(super) mod patch;
mod render;

use std::{path::PathBuf, sync::Arc};

use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, KeyBinding, ScrollHandle,
    Subscription, Task, Window,
    component::input::{InputEvent, InputState},
};
use magenta_core::{
    RepositoryAccess, RepositoryBranchFile, RepositoryCommitChanges, RepositoryCommitHistory,
    RepositoryCommitSummary, RepositoryErrorKind,
};

use super::MainView;
use patch::PatchPreview;

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
enum CommitAction {
    Back,
    Previous,
    Next,
    OpenFile,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    let navigation = Some("(CommitSearch > Input) || CommitFileList");
    cx.bind_keys([
        KeyBinding::new("escape", CommitAction::Back, Some("ProjectCommits")),
        KeyBinding::new("up", CommitAction::Previous, navigation),
        KeyBinding::new("down", CommitAction::Next, navigation),
        KeyBinding::new("enter", CommitAction::OpenFile, Some("CommitFileList")),
    ]);
}

pub(super) struct CommitPanel {
    project: magenta_core::Project,
    path: Option<PathBuf>,
    repository: Arc<dyn RepositoryAccess>,
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    search: Entity<InputState>,
    _search_subscription: Subscription,
    history: Load<RepositoryCommitHistory>,
    results: Vec<usize>,
    selected: usize,
    scroll: ScrollHandle,
    details: Option<CommitDetails>,
    task: Option<Task<()>>,
}

enum Load<T> {
    Pending,
    Ready(T),
    Failed(&'static str),
}

impl<T> Load<T> {
    const fn ready(&self) -> Option<&T> {
        match self {
            Self::Ready(value) => Some(value),
            Self::Pending | Self::Failed(_) => None,
        }
    }
}

struct CommitDetails {
    commit: RepositoryCommitSummary,
    changes: Load<RepositoryCommitChanges>,
    selected: usize,
    focus: FocusHandle,
    scroll: ScrollHandle,
    diff: Option<FileDiff>,
}

struct FileDiff {
    file: RepositoryBranchFile,
    preview: Load<PatchPreview>,
}

impl CommitPanel {
    fn filter(&mut self, cx: &gpui_kit::App) {
        let query = self.search.read(cx).value().to_lowercase();
        let words = query.split_whitespace().collect::<Vec<_>>();
        self.results = self
            .history
            .ready()
            .into_iter()
            .flat_map(|history| history.commits.iter().enumerate())
            .filter_map(|(index, commit)| {
                let matches = words.is_empty() || matches_commit(commit, &words);
                matches.then_some(index)
            })
            .collect();
        self.selected = 0;
        self.scroll.set_offset(gpui_kit::Point::default());
    }

    fn commit(&self, result: usize) -> Option<&RepositoryCommitSummary> {
        self.history
            .ready()?
            .commits
            .get(*self.results.get(result)?)
    }

    fn move_selection(&mut self, forward: bool) {
        if let Some(details) = &mut self.details {
            if details.diff.is_none()
                && let Some(changes) = details.changes.ready()
                && move_index(&mut details.selected, changes.files.len(), forward)
            {
                // The summary and the section header precede the file rows.
                details.scroll.scroll_to_item(details.selected + 2);
            }
        } else if move_index(&mut self.selected, self.results.len(), forward) {
            self.scroll.scroll_to_item(self.selected);
        }
    }
}

fn matches_commit(commit: &RepositoryCommitSummary, words: &[&str]) -> bool {
    let fields = [
        commit.author.to_lowercase(),
        commit.author_email.to_lowercase(),
        commit.summary.to_lowercase(),
        commit.message.to_lowercase(),
        commit.oid.to_lowercase(),
    ];
    words
        .iter()
        .all(|word| fields.iter().any(|field| field.contains(word)))
}

const fn move_index(index: &mut usize, count: usize, forward: bool) -> bool {
    if count == 0 {
        return false;
    }
    *index = if forward {
        (*index + 1) % count
    } else {
        (*index + count - 1) % count
    };
    true
}

impl MainView {
    pub(super) fn open_project_commits(
        &mut self,
        path: Option<String>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_open_dialog(cx) || !crate::settings::active_backend(cx).supports_projects() {
            return;
        }
        let (Some(root), Some(repository)) = (
            self.tab.composer.read(cx).workspace_root(),
            self.tabs.repository.clone(),
        ) else {
            return;
        };
        let project = self.project_for_history(root, cx);
        let search = cx
            .new(|cx| InputState::new(window, cx).placeholder("Search by message, author or SHA"));
        let search_subscription = cx.subscribe_in(&search, window, |main, _, event, window, cx| {
            let Some(panel) = main
                .commits
                .as_mut()
                .filter(|panel| panel.details.is_none())
            else {
                return;
            };
            match event {
                InputEvent::Change => {
                    panel.filter(cx);
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let selected = panel.selected;
                    main.open_commit_details(selected, window, cx);
                }
                _ => {}
            }
        });
        let return_focus = window.focused(cx);
        search.read(cx).focus_handle(cx).focus(window, cx);
        self.commits = Some(CommitPanel {
            project,
            path: path.map(PathBuf::from),
            repository,
            focus: cx.focus_handle(),
            return_focus,
            search,
            _search_subscription: search_subscription,
            history: Load::Pending,
            results: Vec::new(),
            selected: 0,
            scroll: ScrollHandle::new(),
            details: None,
            task: None,
        });
        self.update_composer_availability(cx);
        self.load_commit_history(window, cx);
    }

    fn load_commit_history(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self
            .commits
            .as_mut()
            .filter(|panel| panel.details.is_none() && panel.task.is_none())
        else {
            return;
        };
        panel.history = Load::Pending;
        panel.results.clear();
        let repository = Arc::clone(&panel.repository);
        let (root, path) = (panel.project.root.clone(), panel.path.clone());
        panel.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = repository.commit_history(root, path).await;
            _ = view.update_in(window, |main, _, cx| {
                if let Some(panel) = &mut main.commits {
                    panel.task = None;
                    panel.history = match result {
                        Ok(history) => Load::Ready(history),
                        Err(error) => Load::Failed(history_error(error.kind)),
                    };
                    panel.filter(cx);
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn open_commit_details(
        &mut self,
        position: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(panel) = self
            .commits
            .as_mut()
            .filter(|panel| panel.details.is_none())
        else {
            return;
        };
        let Some(commit) = panel.commit(position).cloned() else {
            return;
        };
        panel.selected = position;
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let oid = commit.oid.clone();
        panel.details = Some(CommitDetails {
            commit,
            changes: Load::Pending,
            selected: 0,
            focus,
            scroll: ScrollHandle::new(),
            diff: None,
        });
        let repository = Arc::clone(&panel.repository);
        let root = panel.project.root.clone();
        panel.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = repository.commit_changes(root, oid).await;
            _ = view.update_in(window, |main, _, cx| {
                if let Some(panel) = &mut main.commits
                    && let Some(details) = &mut panel.details
                {
                    panel.task = None;
                    details.changes = match result {
                        Ok(changes) => {
                            if let Some(path) = panel.path.as_deref() {
                                details.selected = changes
                                    .files
                                    .iter()
                                    .position(|file| {
                                        file.path == path
                                            || file.original_path.as_deref() == Some(path)
                                    })
                                    .unwrap_or(0);
                                if details.selected > 0 {
                                    details.scroll.scroll_to_item(details.selected + 2);
                                }
                            }
                            Load::Ready(changes)
                        }
                        Err(_) => {
                            Load::Failed("Could not read this commit and its first parent locally.")
                        }
                    };
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn open_commit_file(
        &mut self,
        position: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(panel) = &mut self.commits else {
            return;
        };
        let Some(details) = panel
            .details
            .as_mut()
            .filter(|details| details.diff.is_none())
        else {
            return;
        };
        let Some(file) = details
            .changes
            .ready()
            .and_then(|changes| changes.files.get(position))
            .cloned()
        else {
            return;
        };
        details.selected = position;
        details.diff = Some(FileDiff {
            file: file.clone(),
            preview: Load::Pending,
        });
        panel.focus.focus(window, cx);
        let repository = Arc::clone(&panel.repository);
        let (root, oid) = (panel.project.root.clone(), details.commit.oid.clone());
        panel.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = repository.commit_diff(root, oid, file).await;
            _ = view.update_in(window, |main, window, cx| {
                if let Some(panel) = &mut main.commits
                    && let Some(diff) = panel
                        .details
                        .as_mut()
                        .and_then(|details| details.diff.as_mut())
                {
                    panel.task = None;
                    diff.preview = result.map_or_else(
                        |_| Load::Failed("Could not read the committed file diff locally."),
                        |patch| Load::Ready(PatchPreview::new(patch, window, cx)),
                    );
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn on_commit_action(
        &mut self,
        action: CommitAction,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match action {
            CommitAction::Back => self.back_commits(window, cx),
            CommitAction::Previous | CommitAction::Next => {
                if let Some(panel) = &mut self.commits {
                    panel.move_selection(action == CommitAction::Next);
                    cx.notify();
                }
            }
            CommitAction::OpenFile => {
                if let Some(details) = self
                    .commits
                    .as_ref()
                    .and_then(|panel| panel.details.as_ref())
                {
                    self.open_commit_file(details.selected, window, cx);
                }
            }
        }
    }

    fn back_commits(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = &mut self.commits else {
            return;
        };
        if let Some(details) = &mut panel.details {
            panel.task = None;
            if details.diff.take().is_some() {
                details.focus.focus(window, cx);
            } else {
                panel.details = None;
                panel.search.read(cx).focus_handle(cx).focus(window, cx);
            }
            cx.notify();
        } else {
            self.dismiss_commits(window, cx);
        }
    }

    fn dismiss_commits(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(panel) = self.commits.take() {
            panel
                .return_focus
                .as_ref()
                .unwrap_or(&self.focus_handle)
                .focus(window, cx);
            self.update_composer_availability(cx);
            cx.notify();
        }
    }
}

const fn history_error(kind: RepositoryErrorKind) -> &'static str {
    match kind {
        RepositoryErrorKind::GitUnavailable => "Git is required to read commit history.",
        RepositoryErrorKind::NotRepository => "This project has no Git repository.",
        RepositoryErrorKind::WorkspaceIsNotRepositoryRoot => {
            "Open the Git repository root to read its history."
        }
        RepositoryErrorKind::HeadUnavailable => "The checkout’s HEAD is unavailable locally.",
        RepositoryErrorKind::InvalidPath => "Choose a file in this project to view its history.",
        _ => "Could not read commit history locally.",
    }
}
