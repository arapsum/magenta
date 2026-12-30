//! One local project task board. Every durable change goes through the store
//! before the next step may run.
mod background;
mod board;
mod controls;
mod handoff;
pub(super) use handoff::packet_contents;
mod inspector;
pub(super) use inspector::plan_markdown;
mod render;
mod run;

use std::path::PathBuf;

use super::*;
use crate::components::MessageMarkdown;
use board::{BoardView, Page};
use gpui_kit::{App, ScrollHandle, component::input::TextareaState};
use magenta_application::project_tasks::{assignment, handoff_markdown, implementation_draft};
use magenta_core::{
    GenerationConfig,
    project_tasks::{Change, ProjectTask, Stage, Step, TaskBoard},
};
use run::AgentRun;

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct DismissTasks;

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    cx.bind_keys([KeyBinding::new(
        "escape",
        DismissTasks,
        Some("ProjectTasks || (ProjectTasks > Input)"),
    )]);
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Intent {
    Close,
    Board,
    List,
    Delete,
    New,
    Select(u64),
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Placement {
    Docked,
    Parked,
    Background,
    ReturnPrompt(u64),
}

#[derive(Clone, Copy)]
pub(in crate::app) struct PlanLink {
    pub(in crate::app) id: u64,
    pub(in crate::app) version: magenta_core::project_tasks::TaskVersion,
}

pub(super) struct TaskPanel {
    requested: Option<PlanLink>,
    origin: (u64, PathBuf),
    placement: Placement,
    focus: FocusHandle,
    reading: FocusHandle,
    review_reading: FocusHandle,
    review_scroll: ScrollHandle,
    return_focus: Option<FocusHandle>,
    input: Entity<TextareaState>,
    _subscription: Subscription,
    board: Option<TaskBoard>,
    view: BoardView,
    selected: Option<u64>,
    revision: usize,
    plan: Option<MessageMarkdown>,
    review: Option<MessageMarkdown>,
    scroll: ScrollHandle,
    agents: Option<[GenerationConfig; 2]>,
    run: Option<AgentRun>,
    saving: Option<Task<()>>,
    editing_feedback: bool,
    confirmation: Option<Intent>,
    preview: Option<handoff::Preview>,
    error: Option<String>,
}

impl TaskPanel {
    pub(in crate::app) fn inbox_tasks(&self) -> Option<(&std::path::Path, &[ProjectTask])> {
        Some((&self.origin.1, self.board.as_ref()?.tasks()))
    }

    const fn minimized(&self) -> bool {
        !matches!(self.placement, Placement::Docked)
    }

    fn matches_link(&self, link: PlanLink) -> bool {
        self.board.iter().flat_map(TaskBoard::tasks).any(|t| {
            t.id() == link.id && t.version() == link.version && t.stage() == Stage::NeedsDecision
        })
    }

    fn contains_task(&self, id: u64) -> bool {
        self.board
            .iter()
            .flat_map(TaskBoard::tasks)
            .any(|task| task.id() == id)
    }
    fn selected_task(&self) -> Option<&ProjectTask> {
        let id = self.selected?;
        self.board
            .as_ref()?
            .tasks()
            .iter()
            .find(|task| task.id() == id)
    }

    fn running_task(&self) -> Option<&ProjectTask> {
        let run = self.run.as_ref()?;
        self.board
            .as_ref()?
            .tasks()
            .iter()
            .find(|task| run.owns(task))
    }
    fn run_selected(&self) -> bool {
        self.running_task()
            .is_some_and(|t| Some(t.id()) == self.selected)
    }
    fn latest(&self) -> usize {
        self.selected_task().map_or(0, |task| {
            task.steps().len() / 3 - usize::from(task.stage() == Stage::Approved)
        })
    }

    fn current_steps(&self) -> &[Step] {
        self.selected_task().map_or(&[], |task| {
            let start = self.revision * 3;
            &task.steps()[start..(start + 3).min(task.steps().len())]
        })
    }

    fn set_revision(&mut self, revision: usize, cx: &mut Context<'_, MainView>) {
        self.revision = revision.min(self.latest());
        let steps = self.current_steps();
        let plan = match steps.first() {
            Some(Step::Plan(item)) => Some(MessageMarkdown::new(&plan_markdown(&item.text), cx)),
            _ => None,
        };
        self.review = match steps.get(1) {
            Some(Step::Review(item)) => Some(MessageMarkdown::new(&item.text, cx)),
            _ => None,
        };
        self.plan = plan;
        self.scroll = ScrollHandle::new();
        self.review_scroll = ScrollHandle::new();
        cx.notify();
    }

    fn select(&mut self, id: Option<u64>, window: &mut Window, cx: &mut Context<'_, MainView>) {
        self.preview = None;
        self.editing_feedback = false;
        self.selected = id;
        self.error = None;
        if !self.run.as_ref().is_some_and(AgentRun::active) {
            self.run = None;
        }
        self.confirmation = None;
        self.set_revision(self.latest(), cx);
        self.input
            .update(cx, |input, cx| input.set_value("", window, cx));
        if self.minimized() || !self.focus.contains_focused(window, cx) {
            return;
        }
        if self.view.page == Page::Board {
            self.focus_board(window, cx);
        } else if id.is_none() {
            self.input.focus_handle(cx).focus(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
    }

    // A reviewer may finish while the user reads or edits another plan.
    // Preserve its position, focus and draft only against the same version.
    fn finish_background_review(&mut self, board: TaskBoard, cx: &mut Context<'_, MainView>) {
        let version = self.selected_task().map(ProjectTask::version);
        if board
            .tasks()
            .iter()
            .any(|task| Some(task.version()) == version)
        {
            self.board = Some(board);
        } else {
            let message = if self.editing_feedback {
                "The plan changed. Copy your feedback before reloading the task."
            } else {
                "The plan changed. Reload the task to read the latest version."
            };
            self.error = Some(message.into());
        }
        self.run = None;
        cx.notify();
    }

    fn busy(&self) -> bool {
        self.saving.is_some() || self.run.as_ref().is_some_and(AgentRun::active)
    }

    fn selection_after_save(
        &self,
        board: &TaskBoard,
        imported: Option<&str>,
        latest: bool,
    ) -> Option<u64> {
        imported.map_or_else(
            || {
                if latest {
                    board.tasks().last().map(ProjectTask::id)
                } else {
                    self.selected
                }
            },
            |id| {
                board
                    .tasks()
                    .iter()
                    .find(|task| task.portable_id() == id)
                    .map(ProjectTask::id)
            },
        )
    }
    fn accepts_feedback(&self) -> bool {
        self.saving.is_none()
            && !self.run_selected()
            && self
                .run
                .as_ref()
                .is_none_or(|r| r.reviewing() || (!r.active() && !r.unsaved()))
            && self
                .selected_task()
                .is_some_and(|task| task.stage() == Stage::NeedsDecision)
            && self.revision == self.latest()
    }

    fn dismiss_preview(&mut self, window: &mut Window, cx: &mut Context<'_, MainView>) -> bool {
        if self.preview.take().is_none() {
            return false;
        }
        self.error = None;
        self.focus_page(window, cx);
        cx.notify();
        true
    }

    fn cancel_confirmation(&mut self, window: &mut Window, cx: &mut Context<'_, MainView>) {
        self.confirmation = None;
        if self.editing_feedback || self.selected.is_none() {
            self.input.focus_handle(cx).focus(window, cx);
        } else {
            self.focus_page(window, cx);
        }
        cx.notify();
    }

    fn dirty(&self, cx: &App) -> bool {
        !self.input.read(cx).value().trim().is_empty()
            || self.run.as_ref().is_some_and(AgentRun::unsaved)
    }

    pub(super) fn blocks_close(&self, cx: &App) -> bool {
        self.busy() || self.dirty(cx)
    }
}

impl MainView {
    pub(in crate::app) fn open_inbox_plan(
        &mut self,
        root: &std::path::Path,
        link: PlanLink,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.project_tasks.as_ref().is_some_and(|p| {
            p.blocks_close(cx) && (p.origin.1 != root || !p.allows(Intent::Select(link.id)))
        }) {
            Self::plan_unavailable(
                "Finish the current task or save your changes first.",
                window,
                cx,
            );
            return;
        }
        if self
            .finder_project(cx)
            .is_none_or(|(_, current)| current != root)
        {
            if let Some(project) = self.sidebar.read(cx).project_for_root(root) {
                self.open_plan_project(project, link, window, cx);
            } else {
                Self::plan_unavailable("Open this project before reviewing its plan.", window, cx);
            }
            return;
        }
        self.open_project_tasks(window, cx);
        let Some(panel) = self
            .project_tasks
            .as_mut()
            .filter(|p| p.origin.1 == root && !p.minimized())
        else {
            return;
        };
        if panel.board.is_none() && panel.saving.is_some() {
            panel.requested = Some(link);
            return;
        }
        if panel.matches_link(link) {
            self.task_intent(Intent::Select(link.id), false, window, cx);
        } else {
            Self::plan_unavailable(
                "This task has changed. Review the latest saved plan.",
                window,
                cx,
            );
        }
    }

    fn plan_unavailable(message: &'static str, window: &mut Window, cx: &mut Context<'_, Self>) {
        use gpui_kit::component::{WindowExt as _, notification::Notification};
        window.push_notification(
            Notification::new()
                .title("Plan unavailable")
                .message(message)
                .autohide(true),
            cx,
        );
    }
    pub(super) fn open_project_tasks(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.coding_agents.visible() && !self.agent_project_available(cx) {
            self.fold_agents(window, cx);
        }
        if !self.can_open_dialog(cx) || !self.leave_configuration(cx) {
            return;
        }
        let current = self.finder_project(cx);
        if self.project_tasks.as_ref().is_some_and(|panel| {
            panel.placement == Placement::Parked
                && !panel.blocks_close(cx)
                && current
                    .as_ref()
                    .is_some_and(|(_, root)| root != &panel.origin.1)
        }) {
            self.project_tasks = None;
        }
        self.hide_notes();

        if let Some(panel) = &mut self.project_tasks {
            if panel.placement == Placement::Parked
                && let Some((tab, _)) = &current
            {
                panel.origin.0 = *tab;
            }
            if panel.minimized()
                && let Some((tab, root)) = current
                && root != panel.origin.1
            {
                // Keep the way back visible and clickable in the background
                // strip. A notification would cover its View task button.
                panel.placement = Placement::ReturnPrompt(tab);
                cx.notify();
                return;
            }
            self.restore_task(window, cx);
            return;
        }
        let Some(origin) = current else {
            return;
        };
        self.close_thread_find(false, window, cx);
        self.dock.expanded = false;
        let input = cx.new(|cx| TextareaState::new(window, cx).rows(4));
        let subscription = cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        let return_focus = window.focused(cx);
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        let agents = self.available_generation(cx).map(|planner| {
            let reviewer = self
                .models
                .iter()
                .filter(|model| model.provider == planner.provider)
                .find(|model| model.id != planner.model)
                .map_or_else(
                    || planner.clone(),
                    |model| run::configuration(model, &planner.effort),
                );
            [planner, reviewer]
        });
        self.project_tasks = Some(TaskPanel {
            requested: None,
            view: BoardView::new(self.board_projects.contains(&origin.1), cx),
            origin,
            placement: Placement::Docked,
            focus,
            reading: cx.focus_handle().tab_stop(true),
            review_reading: cx.focus_handle().tab_stop(true),
            review_scroll: ScrollHandle::new(),
            return_focus,
            input,
            _subscription: subscription,
            board: None,
            selected: None,
            revision: 0,
            plan: None,
            review: None,
            scroll: ScrollHandle::new(),
            agents,
            run: None,
            saving: None,
            editing_feedback: false,
            confirmation: None,
            preview: None,
            error: None,
        });
        self.update_composer_availability(cx);
        self.persist_tasks(None, window, cx);
    }

    fn open_project_room(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self
            .project_tasks
            .as_ref()
            .filter(|panel| panel.can_share(cx))
        else {
            return;
        };
        match self.launch_room(panel.origin.1.clone(), cx) {
            Ok(()) => self.task_intent(Intent::Close, false, window, cx),
            Err(error) => {
                if let Some(panel) = &mut self.project_tasks {
                    panel.error = Some(error.into());
                    cx.notify();
                }
            }
        }
    }

    fn persist_tasks(
        &mut self,
        change: Option<Change>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let separate_decision = matches!(
            change,
            Some(Change::Append(_, Step::Approve | Step::RequestChanges(_)))
        );
        let Some(panel) = self
            .project_tasks
            .as_mut()
            .filter(|panel| !panel.busy() || (separate_decision && panel.accepts_feedback()))
        else {
            return;
        };
        let preserve_selection = panel.selected.is_some()
            && !panel.run_selected()
            && matches!(change, Some(Change::Append(_, Step::Review(_))));
        let imported = match &change {
            Some(Change::Import(_, packet)) => Some(packet.task_id().to_owned()),
            _ => None,
        };
        let select_latest = !matches!(change, Some(Change::Append(..)));
        let deleted = matches!(change, Some(Change::Delete(_)));
        let start_review = matches!(change, Some(Change::Append(_, Step::Plan(_))));
        let root = panel.origin.1.clone();
        let store = self.task_store.clone();
        // A read started before this write cannot supersede its result.
        panel.view.refresh = None;
        panel.error = None;
        panel.saving = Some(cx.spawn_in(window, async move |view, window| {
            let result = window
                .background_executor()
                .spawn(async move {
                    change.map_or_else(|| store.load(&root), |change| store.update(&root, change))
                })
                .await;
            _ = view.update_in(window, |main, window, cx| {
                let Some(panel) = &mut main.project_tasks else {
                    return;
                };
                panel.saving = None;
                match result {
                    Ok(board) => {
                        if preserve_selection {
                            panel.finish_background_review(board, cx);
                            return;
                        }
                        let target = panel.selection_after_save(&board,imported.as_deref(),select_latest);
                    let handoff =
                            start_review && panel.run.as_ref().is_some_and(AgentRun::handoff);
                        if deleted && panel.view.page == Page::Detail {
                            panel.view.page = Page::Board;
                        } else if imported.is_some() && panel.view.page == Page::Board {
                            panel.view.page = Page::Detail;
                        }
                        panel.board = Some(board);
                        if let Some(link)=panel.requested.take(){
                            if panel.matches_link(link){
                                panel.view.page=Page::Detail;
                                panel.select(Some(link.id),window,cx);
                            }else{
                                panel.error=Some("The plan has changed. Select a task to review its latest revision.".into());
                            }
                            cx.notify();
                            return;
                        }
                        let pending_review =
                            separate_decision && panel.run.as_ref().is_some_and(AgentRun::unsaved);
                        let waiting = if pending_review {
                            panel.run.take()
                        } else {
                            None
                        };
                        panel.select(target, window, cx);
                        if let Some(run) = waiting {
                            panel.run = Some(run);
                            main.save_contribution(window, cx);
                        }
                        if handoff {
                            main.start_task_stage(true, window, cx);
                        }
                    }
                    Err(error) => {
                        if !separate_decision && !panel.editing_feedback && panel.run.is_some() && !panel.run_selected() {
                            panel.selected = panel.running_task().map(ProjectTask::id);
                            panel.set_revision(panel.latest(), cx);
                            panel.view.inspect = false;
                        }
                        panel.error = Some(error.to_string());
                        if let Some(run) = &mut panel.run {
                            run.cancel_handoff();
                        }
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn task_intent(
        &mut self,
        intent: Intent,
        confirmed: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(panel) = self.project_tasks.as_mut() else {
            return;
        };
        // Cancel returns to the draft. It must not depend on whether a
        // concurrent review allows closing the entire task panel.
        if !confirmed && panel.confirmation.is_some() {
            panel.cancel_confirmation(window, cx);
            return;
        }
        // Looking at a running task must never re-select it. select() clears
        // the pending answer and its handoff to the next agent.
        if panel.saving.is_some() || !panel.allows(intent) {
            return;
        }
        if let Intent::Select(id) = intent
            && !panel.contains_task(id)
        {
            return;
        }
        panel.confirmation = None;
        if panel.dismiss_preview(window, cx) {
            return;
        }
        let returning = intent == Intent::Board
            || (panel.view.page == Page::Board
                && panel
                    .selected
                    .is_some_and(|id| intent == Intent::Select(id)));
        if !confirmed
            && (intent == Intent::Delete
                || (panel.dirty(cx)
                    && !(returning && panel.run.is_some() && !panel.editing_feedback)))
        {
            panel.confirmation = Some(intent);
            panel.focus.focus(window, cx);
            cx.notify();
            return;
        }
        match intent {
            Intent::Close => {
                let focus = panel.return_focus.clone();
                self.project_tasks = None;
                self.update_composer_availability(cx);
                focus
                    .as_ref()
                    .unwrap_or(&self.focus_handle)
                    .focus(window, cx);
                cx.notify();
            }
            Intent::Board => {
                self.board_projects.insert(panel.origin.1.clone());
                panel.view.page = Page::Board;
                if confirmed || panel.editing_feedback {
                    panel.select(panel.selected, window, cx);
                } else {
                    panel.focus_board(window, cx);
                }
                self.refresh_task_board(window, cx);
                cx.notify();
            }
            Intent::List => {
                self.board_projects.remove(&panel.origin.1);
                panel.view.page = Page::List;
                panel.select(panel.view.cursor.or(panel.selected), window, cx);
            }
            Intent::Select(id) => {
                if panel.view.page == Page::Board {
                    let size = window.viewport_size();
                    if size.width >= px(1430.)
                        && size.height >= px(790.)
                        && panel
                            .board
                            .iter()
                            .flat_map(TaskBoard::tasks)
                            .any(|t| t.id() == id && t.stage() == Stage::NeedsDecision)
                    {
                        panel.view.inspect = true;
                        panel.select(Some(id), window, cx);
                        return;
                    }
                    panel.view.page = Page::Detail;
                    if panel.selected == Some(id) {
                        panel.focus.focus(window, cx);
                        cx.notify();
                        return;
                    }
                }
                panel.select(Some(id), window, cx);
            }
            Intent::New => {
                if panel.view.page == Page::Board {
                    panel.view.page = Page::Detail;
                }
                panel.select(None, window, cx);
            }
            Intent::Delete => {
                if let Some(task) = panel.selected_task() {
                    let change = Change::Delete(task.version());
                    self.persist_tasks(Some(change), window, cx);
                }
            }
        }
    }

    fn save_task_input(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = &self.project_tasks else {
            return;
        };
        let text = panel.input.read(cx).value().trim().to_owned();
        let change = match panel.selected_task() {
            None => Change::Create(text),
            Some(task) if panel.editing_feedback && panel.accepts_feedback() => {
                // The save replaces the editor and its buttons. Keep Escape
                // on the panel without reclaiming focus when the write ends.
                panel.focus.focus(window, cx);
                Change::Append(task.version(), Step::RequestChanges(text))
            }
            _ => return,
        };
        self.persist_tasks(Some(change), window, cx);
    }

    fn approve_task(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = &self.project_tasks else {
            return;
        };
        if let Some(task) = panel.selected_task()
            && task.stage() == Stage::NeedsDecision
            && panel.revision == panel.latest()
            && !panel.dirty(cx)
        {
            self.persist_tasks(
                Some(Change::Append(task.version(), Step::Approve)),
                window,
                cx,
            );
        }
    }

    fn delegate_task(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self.project_tasks.take() else {
            return;
        };
        if panel.can_share(cx)
            && panel.revision == panel.latest()
            && let Some(draft) = panel.selected_task().and_then(implementation_draft)
            && self.finder_project(cx).as_ref() == Some(&panel.origin)
            && self.can_open_dialog(cx)
        {
            let folder = panel.origin.1.clone();
            if let Some(focus) = &panel.return_focus {
                focus.focus(window, cx);
            }
            self.project_tasks = Some(panel);
            self.start_agent_setup(Some(folder), draft, window, cx);
        } else {
            self.project_tasks = Some(panel);
        }
    }

    fn draft_approved_task(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self.project_tasks.take() else {
            return;
        };
        if let Some(draft) = panel.selected_task().and_then(implementation_draft)
            && panel.revision == panel.latest()
            && self.finder_project(cx).as_ref() == Some(&panel.origin)
            && self.can_open_dialog(cx)
            && self.can_write(cx)
            && !self.tab.composer.read(cx).is_model_retry()
        {
            self.update_composer_availability(cx);
            self.reveal_chat(window, cx);
            self.tab.composer.update(cx, |composer, cx| {
                composer.append_follow_up(&draft, window, cx);
            });
        } else {
            self.project_tasks = Some(TaskPanel {
                error: Some("Return to an editable draft in this project to add the plan.".into()),
                ..panel
            });
        }
        cx.notify();
    }
}
