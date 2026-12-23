mod render;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use gpui_kit::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, KeyBinding, Subscription, Task,
    Window,
    component::input::{InputEvent, InputState},
};
use magenta_application::ProjectCatalog;
use magenta_core::{
    Project, RepositoryAccess, RepositoryErrorKind as Kind, RepositoryWorktree,
    WorktreeAvailability, WorktreeCreateRequest, WorktreeCreation,
};

use super::MainView;

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct LeaveWorktrees;

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    cx.bind_keys([KeyBinding::new(
        "escape",
        LeaveWorktrees,
        Some("ProjectWorktrees || (ProjectWorktrees > Input)"),
    )]);
}

pub(super) struct WorktreePanel {
    services: Services,
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    entries: Option<Vec<RepositoryWorktree>>,
    form: Option<Form>,
    screen: Screen,
    pending: Option<Pending>,
    error: Option<&'static str>,
}

#[derive(Clone)]
struct Services {
    source: Project,
    repository: Arc<dyn RepositoryAccess>,
    catalog: ProjectCatalog,
}

struct Form {
    branch: Entity<InputState>,
    destination: Entity<InputState>,
    _subscriptions: [Subscription; 2],
}

enum Screen {
    Browse,
    Form,
    Review(WorktreeCreation),
    Created(RepositoryWorktree),
}

struct Pending {
    activity: Activity,
    _task: Task<()>,
}

#[derive(Clone, Copy)]
enum Activity {
    Loading,
    Preparing,
    Opening,
    Creating,
}

impl Activity {
    const fn label(self) -> &'static str {
        match self {
            Self::Loading => "Reading Git worktrees…",
            Self::Preparing => "Checking branch and destination…",
            Self::Opening => "Opening project chat…",
            Self::Creating => "Creating the worktree…",
        }
    }
}

impl WorktreePanel {
    pub(super) fn busy(&self) -> bool {
        self.pending.as_ref().is_some_and(|pending| {
            matches!(pending.activity, Activity::Opening | Activity::Creating)
        })
    }
}

impl Services {
    async fn check_source(&self) -> Result<(), &'static str> {
        let projects = self
            .catalog
            .list()
            .await
            .map_err(|_| "The Projects list is unavailable. Try again.")?;
        if projects.iter().any(|project| {
            project.root == self.source.root && project.added_at == self.source.added_at
        }) {
            Ok(())
        } else {
            Err("This folder was removed from Projects. Add it again to manage its worktrees.")
        }
    }

    async fn register(&self, path: PathBuf) -> Result<Project, &'static str> {
        self.check_source().await?;
        let projects = self
            .catalog
            .list()
            .await
            .map_err(|_| "The Projects list is unavailable. Try again.")?;
        let result = if projects.iter().any(|project| project.root == path) {
            self.catalog.open_registered(path).await
        } else {
            self.catalog.add_canonical(path).await
        };
        result.map_err(|_| "Could not open this folder in Projects. Check that the folder is available and try again.")
    }

    async fn open(&self, entry: RepositoryWorktree) -> Result<Project, &'static str> {
        self.check_source().await?;
        let path = self
            .repository
            .resolve_worktree(self.source.root.clone(), entry)
            .await
            .map_err(|error| failure(Activity::Opening, error.kind))?;
        self.register(path).await
    }
}

impl MainView {
    pub(super) fn open_worktrees(
        &mut self,
        project: Project,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_open_dialog(cx) || !crate::settings::active_backend(cx).supports_projects() {
            return;
        }
        let (Some(catalog), Some(repository)) =
            (self.projects.clone(), self.tabs.repository.clone())
        else {
            return;
        };
        let focus = cx.focus_handle();
        let return_focus = window.focused(cx);
        focus.focus(window, cx);
        self.worktrees = Some(WorktreePanel {
            services: Services {
                source: project,
                repository,
                catalog,
            },
            focus,
            return_focus,
            entries: None,
            form: None,
            screen: Screen::Browse,
            pending: None,
            error: None,
        });
        self.update_composer_availability(cx);
        self.reload_worktrees(window, cx);
    }

    fn dismiss_worktrees(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.worktrees.as_ref().is_some_and(WorktreePanel::busy) {
            return;
        }
        if let Some(panel) = self.worktrees.take() {
            panel
                .return_focus
                .as_ref()
                .unwrap_or(&self.focus_handle)
                .focus(window, cx);
            self.update_composer_availability(cx);
            cx.notify();
        }
    }

    fn back_worktrees(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self.worktrees.as_mut().filter(|panel| !panel.busy()) else {
            return;
        };
        panel.pending = None;
        panel.error = None;
        match panel.screen {
            Screen::Browse => self.dismiss_worktrees(window, cx),
            Screen::Review(_) => {
                panel.screen = Screen::Form;
                if let Some(form) = &panel.form {
                    form.branch.read(cx).focus_handle(cx).focus(window, cx);
                }
            }
            Screen::Form | Screen::Created(_) => {
                panel.screen = Screen::Browse;
                panel.form = None;
                panel.focus.focus(window, cx);
                self.reload_worktrees(window, cx);
            }
        }
        cx.notify();
    }

    fn reload_worktrees(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self
            .worktrees
            .as_mut()
            .filter(|panel| panel.pending.is_none())
        else {
            return;
        };
        panel.error = None;
        let services = panel.services.clone();
        panel.pending = Some(Pending {
            activity: Activity::Loading,
            _task: cx.spawn_in(window, async move |view, window| {
                let result = async {
                    services.check_source().await?;
                    services
                        .repository
                        .worktrees(services.source.root)
                        .await
                        .map_err(|error| failure(Activity::Loading, error.kind))
                }
                .await;
                _ = view.update_in(window, |main, _, cx| {
                    if let Some(panel) = &mut main.worktrees {
                        panel.pending = None;
                        match result {
                            Ok(mut entries) => {
                                entries.sort_by(|left, right| {
                                    right
                                        .current
                                        .cmp(&left.current)
                                        .then_with(|| {
                                            right.is_available().cmp(&left.is_available())
                                        })
                                        .then_with(|| left.path.cmp(&right.path))
                                });
                                panel.entries = Some(entries);
                            }
                            Err(message) => panel.error = Some(message),
                        }
                        cx.notify();
                    }
                });
            }),
        });
        cx.notify();
    }

    fn start_worktree_form(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self
            .worktrees
            .as_mut()
            .filter(|panel| panel.pending.is_none())
        else {
            return;
        };
        let root = panel.services.source.root.clone();
        let branch =
            cx.new(|cx| InputState::new(window, cx).placeholder("e.g. feature/release-notes"));
        let destination = cx.new(|cx| {
            InputState::new(window, cx).placeholder(display_path(&suggested_destination(&root, "")))
        });
        let update_destination = destination.clone();
        let subscriptions = [
            cx.subscribe_in(
                &branch,
                window,
                move |main, input, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::Change) {
                        let suggestion =
                            suggested_destination(&root, input.read(cx).value().as_ref());
                        update_destination.update(cx, |state, cx| {
                            state.set_placeholder(display_path(&suggestion), window, cx);
                        });
                        main.worktree_form_edited(cx);
                    } else if matches!(event, InputEvent::PressEnter { .. }) {
                        main.review_worktree(window, cx);
                    }
                },
            ),
            cx.subscribe_in(
                &destination,
                window,
                |main, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::Change) {
                        main.worktree_form_edited(cx);
                    } else if matches!(event, InputEvent::PressEnter { .. }) {
                        main.review_worktree(window, cx);
                    }
                },
            ),
        ];
        branch.read(cx).focus_handle(cx).focus(window, cx);
        panel.form = Some(Form {
            branch,
            destination,
            _subscriptions: subscriptions,
        });
        panel.screen = Screen::Form;
        panel.error = None;
        cx.notify();
    }

    fn worktree_form_edited(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(panel) = &mut self.worktrees {
            panel.error = None;
            cx.notify();
        }
    }

    fn review_worktree(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self
            .worktrees
            .as_mut()
            .filter(|panel| panel.pending.is_none() && matches!(panel.screen, Screen::Form))
        else {
            return;
        };
        let Some(form) = &panel.form else {
            return;
        };
        let branch = form.branch.read(cx).value().to_string();
        if branch.is_empty() {
            panel.error = Some("Enter a name for the new branch.");
            cx.notify();
            return;
        }
        let path = form.destination.read(cx).value();
        let services = panel.services.clone();
        let destination = if path.is_empty() {
            suggested_destination(&services.source.root, &branch)
        } else {
            PathBuf::from(path.as_ref())
        };
        panel.error = None;
        panel.pending = Some(Pending {
            activity: Activity::Preparing,
            _task: cx.spawn_in(window, async move |view, window| {
                let result = async {
                    services.check_source().await?;
                    services
                        .repository
                        .prepare_worktree(
                            services.source.root,
                            WorktreeCreateRequest {
                                destination,
                                branch,
                            },
                        )
                        .await
                        .map_err(|error| failure(Activity::Preparing, error.kind))
                }
                .await;
                _ = view.update_in(window, |main, window, cx| {
                    if let Some(panel) = &mut main.worktrees {
                        panel.pending = None;
                        match result {
                            Ok(creation) => {
                                panel.screen = Screen::Review(creation);
                                panel.focus.focus(window, cx);
                            }
                            Err(message) => panel.error = Some(message),
                        }
                        cx.notify();
                    }
                });
            }),
        });
        cx.notify();
    }

    fn open_worktree_entry(
        &mut self,
        entry: RepositoryWorktree,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(panel) = self
            .worktrees
            .as_mut()
            .filter(|panel| panel.pending.is_none() && entry.is_available())
        else {
            return;
        };
        panel.error = None;
        let services = panel.services.clone();
        panel.pending = Some(Pending {
            activity: Activity::Opening,
            _task: cx.spawn_in(window, async move |view, window| {
                let result = services.open(entry).await;
                _ = view.update_in(window, |main, window, cx| {
                    main.finish_open_worktree(result, window, cx);
                });
            }),
        });
        cx.notify();
    }

    fn create_reviewed_worktree(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self
            .worktrees
            .as_mut()
            .filter(|panel| panel.pending.is_none())
        else {
            return;
        };
        let Screen::Review(creation) = &panel.screen else {
            return;
        };
        let creation = creation.clone();
        let services = panel.services.clone();
        panel.error = None;
        panel.pending = Some(Pending {
            activity: Activity::Creating,
            _task: cx.spawn_in(window, async move |view, window| {
                let result = async {
                    services.check_source().await?;
                    services
                        .repository
                        .create_worktree(creation.clone())
                        .await
                        .map_err(|error| failure(Activity::Creating, error.kind))
                }
                .await;
                let mut created = None;
                let project = match result {
                    Ok(path) => {
                        created = Some(RepositoryWorktree {
                            path: path.clone(),
                            branch: Some(creation.branch),
                            head: Some(creation.head.oid),
                            availability: WorktreeAvailability::Available,
                            current: false,
                            locked: false,
                        });
                        services.register(path).await
                    }
                    Err(message) => Err(message),
                };
                _ = view.update_in(window, |main, window, cx| {
                    if let Some(panel) = &mut main.worktrees
                        && let Some(entry) = created
                    {
                        panel.screen = Screen::Created(entry);
                        panel.focus.focus(window, cx);
                    }
                    main.finish_open_worktree(project, window, cx);
                });
            }),
        });
        cx.notify();
    }

    fn finish_open_worktree(
        &mut self,
        result: Result<Project, &'static str>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(panel) = &mut self.worktrees {
            panel.pending = None;
            match result {
                Ok(project) => {
                    self.worktrees = None;
                    self.refresh_projects(cx);
                    self.open_project_chat(project, window, cx);
                    self.update_composer_availability(cx);
                }
                Err(message) => panel.error = Some(message),
            }
            cx.notify();
        }
    }
}

const fn failure(activity: Activity, kind: Kind) -> &'static str {
    match (kind, activity) {
        (Kind::GitUnavailable, _) => {
            "Git is unavailable. Install Git to read this project's worktrees."
        }
        (Kind::NotRepository | Kind::WorkspaceIsNotRepositoryRoot, _) => {
            "Open the Git repository root as a project to view its worktrees."
        }
        (Kind::InvalidBranch, _) => "Enter a valid Git branch name, such as feature/release-notes.",
        (Kind::BranchExists, _) => "This branch name is already in use. Choose a new branch name.",
        (Kind::DestinationExists, _) => {
            "A file or directory already uses that path. Choose a new folder."
        }
        (Kind::HeadUnavailable, _) => {
            "The current worktree needs a commit before it can be used to create a worktree."
        }
        (Kind::HeadChanged, _) => "HEAD changed. Go back and review the current commit.",
        (Kind::InvalidPath | Kind::Conflict, Activity::Opening) => {
            "This worktree changed or is unavailable. Refresh Worktrees to check its status."
        }
        (Kind::InvalidPath, Activity::Preparing | Activity::Creating) => {
            "Choose an absolute path with an existing parent outside other Git worktrees."
        }
        (_, Activity::Loading) => {
            "Could not read this project's Git worktrees. Check the folder and try again."
        }
        (_, Activity::Preparing) => {
            "Could not verify the new branch and folder. Check the inputs and try again."
        }
        (_, Activity::Opening) => {
            "Could not open this worktree. Refresh Worktrees to check its status."
        }
        (_, Activity::Creating) => {
            "Git could not finish creating the worktree. Return to the list to check its status."
        }
    }
}

fn suggested_destination(root: &Path, branch: &str) -> PathBuf {
    let slug = branch
        .chars()
        .take(56)
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '_' {
                character
            } else {
                '-'
            }
        })
        .collect::<String>();
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "new" } else { slug };
    let folder = root
        .file_name()
        .unwrap_or(root.as_os_str())
        .to_string_lossy();
    let folder = &folder[..folder.floor_char_boundary(folder.len().min(140))];
    root.with_file_name(format!("{folder}-worktree-{slug}"))
}

fn display_path(path: &Path) -> String {
    let mut display = String::new();
    for character in path.to_string_lossy().chars() {
        if character.is_control() {
            display.extend(character.escape_default());
        } else {
            display.push(character);
        }
    }
    display
}
