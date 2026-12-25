mod actions;
mod forms;
mod render;

use std::{future::Future, path::PathBuf};

use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Context, FocusHandle, KeyBinding, Subscription, Task,
    WeakEntity, Window, WindowBounds, WindowHandle, WindowOptions,
    component::{
        Root, TitleBar, WindowExt as _,
        notification::{Notification, NotificationType},
    },
    px, size,
};
use magenta_application::task_queue::{Error, TaskQueue};
use magenta_core::{
    Project, RepositoryBranchFile, WorktreeChange, WorktreeHead,
    project_tasks::{ProjectTask, Stage, Step, TaskBoard},
    task_queue::{Claim, Item, ItemVersion, Queue},
};

use crate::components::{MessageMarkdown, agent_workbench::WorkbenchSection};

use super::{MainView, commits::patch::PatchPreview, history::Navigation};

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct QueueBack;

pub(super) struct OpenQueue {
    key: (PathBuf, u64),
    pub(super) window: WindowHandle<Root>,
}

#[derive(Clone)]
struct MainWindow {
    window: AnyWindowHandle,
    view: WeakEntity<MainView>,
}

struct QueueWindow {
    main: MainWindow,
    workflow: TaskQueue,
    brief: String,
    plan: MessageMarkdown,
    board: Option<TaskBoard>,
    selected: Option<u64>,
    review_files: Option<(ItemVersion, WorktreeChange)>,
    screen: Screen,
    focus: FocusHandle,
    pending: Option<(&'static str, Task<()>)>,
    notice: Option<&'static str>,
    error: Option<String>,
    _activation: Subscription,
}

enum Screen {
    Detail,
    Plan,
    CompareTests,
    Edit(forms::EditItem),
    ClaimName(forms::ClaimName),
    ConfirmClaim(ItemVersion, Claim),
    ConfirmReclaim(ItemVersion),
    ConfirmReturnToBuild(ItemVersion),
    ConfirmRemove(ItemVersion),
    Test(forms::TestForm),
    Preview(RepositoryBranchFile, PatchPreview),
    Approve(ItemVersion, WorktreeHead),
}

impl MainView {
    pub(super) fn open_task_queue(
        &mut self,
        root: PathBuf,
        task: ProjectTask,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if task.stage() != Stage::Approved {
            return;
        }
        self.task_queue_windows
            .retain(|open| open.window.read(cx).is_ok());
        let key = (root.clone(), task.id());
        if let Some(open) = self.task_queue_windows.iter().find(|open| open.key == key) {
            _ = open
                .window
                .update(cx, |_, window, _| window.activate_window());
            return;
        }
        let (Some(git), Some(catalog)) = (self.tabs.repository.clone(), self.projects.clone())
        else {
            window.push_notification(
                Notification::new()
                    .title("Build queue is unavailable")
                    .message("Open this task in a project with Git access.")
                    .with_type(NotificationType::Warning)
                    .autohide(true),
                cx,
            );
            return;
        };
        let workflow = TaskQueue::new(
            root,
            &task,
            self.task_store.clone(),
            git,
            catalog,
            self.agent.clone(),
        );
        let main = MainWindow {
            window: window.window_handle(),
            view: cx.weak_entity(),
        };
        let options = queue_window_options(cx);
        cx.bind_keys([KeyBinding::new("escape", QueueBack, Some("BuildQueue"))]);
        match cx.open_window(options, move |window, cx| {
            let view = cx.new(|cx| QueueWindow::new(main, workflow, &task, window, cx));
            let weak = view.downgrade();
            window.on_window_should_close(cx, move |_, cx| {
                weak.read_with(cx, |view, _| !view.busy()).unwrap_or(true)
            });
            cx.new(|cx| Root::new(view, window, cx))
        }) {
            Ok(handle) => self.task_queue_windows.push(OpenQueue {
                key,
                window: handle,
            }),
            Err(_) => {
                window.push_notification(
                    Notification::new()
                        .title("Couldn’t open the build queue")
                        .with_type(NotificationType::Warning)
                        .autohide(true),
                    cx,
                );
            }
        }
    }

    fn show_queue_project(
        &mut self,
        project: Project,
        draft: Option<&str>,
        changes: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if !self.can_edit_history()
            || !crate::settings::active_backend(cx).supports_projects()
            || self
                .project_tasks
                .as_ref()
                .is_some_and(|panel| panel.blocks_close(cx))
        {
            return false;
        }
        let panel = self.project_tasks.take();
        if !self.can_open_dialog(cx) {
            self.project_tasks = panel;
            return false;
        }
        self.refresh_projects(cx);
        let review = self
            .response_runs
            .inbox_items()
            .into_iter()
            .find(|review| review.project == Some(project.root.as_path()))
            .map(|review| review.target);
        if let Some(review) = review.filter(|_| !changes) {
            self.start_navigation(Navigation::Review(review), window, cx);
        } else {
            let existing = self
                .open_tabs()
                .find(|tab| tab.composer.read(cx).workspace_root().as_ref() == Some(&project.root))
                .map(super::ConversationTab::key);
            if let Some(key) = existing {
                self.select_tab(key, window, cx);
            } else {
                self.new_project_tab(project, window, cx);
            }
            if let Some(draft) = draft
                && self.tab.id.is_none()
                && self.can_write(cx)
                && !self.tab.composer.read(cx).has_draft(cx)
            {
                self.tab.composer.update(cx, |composer, cx| {
                    composer.append_follow_up(draft, window, cx);
                });
            }
            if changes {
                self.open_workspace_section(WorkbenchSection::Changes, window, cx);
            }
        }
        self.update_composer_availability(cx);
        window.activate_window();
        cx.notify();
        true
    }
}

impl MainWindow {
    fn delegate(
        &self,
        workflow: TaskQueue,
        version: ItemVersion,
        folder: PathBuf,
        draft: String,
        cx: &mut gpui_kit::App,
    ) -> bool {
        self.window
            .update(cx, |_, window, cx| {
                self.view
                    .update(cx, |main, cx| {
                        if main
                            .project_tasks
                            .as_ref()
                            .is_some_and(|panel| panel.blocks_close(cx))
                        {
                            return false;
                        }
                        let board = main.project_tasks.take();
                        if !main.can_open_dialog(cx) {
                            main.project_tasks = board;
                            return false;
                        }
                        main.refresh_projects(cx);
                        main.setup_build_agent(workflow, version, folder, draft, window, cx);
                        window.activate_window();
                        true
                    })
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    }

    fn show(
        &self,
        project: Project,
        draft: Option<&str>,
        changes: bool,
        cx: &mut gpui_kit::App,
    ) -> bool {
        self.window
            .update(cx, |_, window, cx| {
                self.view
                    .update(cx, |main, cx| {
                        main.show_queue_project(project, draft, changes, window, cx)
                    })
                    .unwrap_or(false)
            })
            .unwrap_or(false)
    }
}

impl QueueWindow {
    fn new(
        main: MainWindow,
        workflow: TaskQueue,
        task: &ProjectTask,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let plan = task
            .steps()
            .iter()
            .rev()
            .find_map(|step| match step {
                Step::Plan(plan) => Some(plan.text.as_str()),
                _ => None,
            })
            .unwrap_or_default();
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let activation = cx.observe_window_activation(window, |view, window, cx| {
            if window.is_window_active() && matches!(view.screen, Screen::Detail) {
                view.refresh(window, cx);
            }
        });
        let mut view = Self {
            main,
            workflow,
            plan: MessageMarkdown::new(plan, cx),
            brief: task.brief().lines().next().unwrap_or_default().to_owned(),
            board: None,
            selected: None,
            review_files: None,
            screen: Screen::Detail,
            focus,
            pending: None,
            notice: None,
            error: None,
            _activation: activation,
        };
        view.refresh(window, cx);
        view
    }

    fn queue(&self) -> Option<&Queue> {
        self.board
            .as_ref()?
            .tasks()
            .iter()
            .find(|task| task.id() == self.workflow.task_id())
            .map(ProjectTask::queue)
    }

    fn item(&self) -> Option<&Item> {
        self.queue()?.item(self.selected?)
    }

    const fn busy(&self) -> bool {
        self.pending.is_some()
    }

    fn snapshot(&mut self, board: TaskBoard) {
        self.board = Some(board);
        self.selected = self.queue().and_then(|queue| {
            self.selected
                .filter(|id| queue.item(*id).is_some())
                .or_else(|| queue.items().first().map(Item::id))
        });
        self.review_files = self.review_files.take().and_then(|(version, files)| {
            let item = self.item()?;
            let review = item.state().review()?;
            (item.id() == version.id && review.tip == files.tip).then_some((item.version(), files))
        });
    }

    fn refresh(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let workflow = self.workflow.clone();
        self.perform(
            "Reading queue…",
            async move { workflow.load().await },
            |view, board, _, _| {
                view.snapshot(board);
            },
            window,
            cx,
        );
    }

    fn perform<T: 'static>(
        &mut self,
        busy_label: &'static str,
        action: impl Future<Output = Result<T, Error>> + 'static,
        success: impl FnOnce(&mut Self, T, &mut Window, &mut Context<'_, Self>) + 'static,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.busy() {
            return;
        }
        self.error = None;
        let workflow = self.workflow.clone();
        self.pending = Some((
            busy_label,
            cx.spawn_in(window, async move |view, window| {
                let result = action.await;
                let board = if result.is_err() {
                    workflow.load().await.ok()
                } else {
                    None
                };
                _ = view.update_in(window, |view, window, cx| {
                    view.pending = None;
                    if let Some(board) = board {
                        view.snapshot(board);
                    }
                    match result {
                        Ok(value) => success(view, value, window, cx),
                        Err(error) => view.error = Some(error.to_string()),
                    }
                    cx.notify();
                });
            }),
        ));
        cx.notify();
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.busy() {
            return;
        }
        if matches!(self.screen, Screen::Detail) {
            window.remove_window();
        } else {
            self.detail(window, cx);
        }
    }

    fn detail(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.screen = Screen::Detail;
        self.error = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }
}

fn queue_window_options(cx: &gpui_kit::App) -> WindowOptions {
    let mut options = TitleBar::window_options();
    options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(
        None,
        size(px(980.), px(700.)),
        cx,
    )));
    options.window_min_size = Some(size(px(730.), px(505.)));
    if let Some(titlebar) = options.titlebar.as_mut() {
        titlebar.title = Some("Magenta Build Queue".into());
    }
    options
}
