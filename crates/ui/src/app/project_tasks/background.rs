//! Keep an explicitly started pair working while the owner uses other tabs.
use super::*;
use gpui_kit::component::tooltip::Tooltip;
use std::collections::HashMap;

impl MainView {
    pub(in crate::app) const fn visible_task_board(&self) -> Option<&TaskPanel> {
        match &self.project_tasks {
            Some(panel) if !panel.minimized() => Some(panel),
            _ => None,
        }
    }

    pub(in crate::app) fn park_task(&mut self, cx: &App) {
        if let Some(panel) = self
            .project_tasks
            .as_mut()
            .filter(|panel| !panel.minimized())
        {
            panel.placement = if panel.blocks_close(cx) {
                Placement::Background
            } else {
                Placement::Parked
            };
        }
    }

    pub(in crate::app) fn open_kanban(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some((_, root)) = self.finder_project(cx) {
            self.board_projects.insert(root);
            self.open_project_tasks(window, cx);
            if self.visible_task_board().is_some_and(|p| {
                p.view.page == Page::List && p.board.is_some() && !p.blocks_close(cx)
            }) {
                self.task_intent(Intent::Board, false, window, cx);
            }
        }
    }

    pub(super) fn minimize_task(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self
            .project_tasks
            .as_mut()
            .filter(|panel| panel.run.as_ref().is_some_and(AgentRun::active))
        else {
            return;
        };
        panel.placement = Placement::Background;
        let focus = panel.return_focus.take();
        self.update_composer_availability(cx);
        focus
            .as_ref()
            .unwrap_or(&self.focus_handle)
            .focus(window, cx);
        cx.notify();
    }

    pub(super) fn restore_task(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_open_dialog(cx) || !self.leave_configuration(cx) {
            return;
        }
        // Only an explicit return to the board can change tabs. A provider
        // response must never move focus away from work in another tab.
        if let Some(panel) = self
            .project_tasks
            .as_ref()
            .filter(|panel| panel.minimized())
            && self.tab.key() != panel.origin.0
            && self.operation == history::Operation::Idle
            && self.loading_conversation.is_none()
            && self.open_tabs().any(|tab| {
                tab.key() == panel.origin.0
                    && tab.composer.read(cx).workspace_root().as_ref() == Some(&panel.origin.1)
            })
        {
            self.start_navigation(history::Navigation::SelectTab(panel.origin.0), window, cx);
        }
        self.close_thread_find(false, window, cx);
        let Some(panel) = self
            .project_tasks
            .as_mut()
            .filter(|panel| panel.minimized())
        else {
            return;
        };
        let resume_run = panel.placement != Placement::Parked;
        panel.placement = Placement::Docked;
        if resume_run && panel.view.page == Page::Board && panel.selected.is_some() {
            panel.view.page = Page::Detail;
        }
        panel.return_focus = window.focused(cx);
        panel.focus_page(window, cx);
        self.hide_notes();
        self.refresh_task_board(window, cx);
        self.update_composer_availability(cx);
        cx.notify();
    }

    pub(in crate::app) fn background_task_bar(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        let panel = self
            .project_tasks
            .as_ref()
            .filter(|panel| panel.minimized() && panel.placement != Placement::Parked)?;
        let task = if panel.run.is_some() {
            panel.running_task()
        } else {
            panel.selected_task()
        };
        let name = &panel.project_label;
        let label = if panel.run.is_some() && task.is_none() {
            "Task changed"
        } else if task.is_none() {
            "Task draft"
        } else if panel.visible_error().is_some() {
            "Needs attention"
        } else if panel.saving.is_some() {
            "Saving…"
        } else if panel.run.as_ref().is_some_and(AgentRun::active) {
            if task.is_some_and(|t| t.stage() == Stage::NeedsPlan) {
                "Planning…"
            } else {
                "Reviewing…"
            }
        } else if task.is_some_and(|t| t.stage() == Stage::NeedsDecision) {
            "Ready for your decision"
        } else {
            "Task paused"
        };
        let prompt = panel.placement == Placement::ReturnPrompt(self.tab.key());
        let summary = if prompt {
            format!(
                "Close the task in {} to open this project’s tasks.",
                panel.origin.1.display()
            )
        } else if let Some(id) = panel.running_id().filter(|_| task.is_none()) {
            format!("{name}  /  Task #{id}")
        } else {
            format!(
                "{name}  /  {}",
                task.and_then(|t| t.brief().lines().next())
                    .unwrap_or("New task")
            )
        };
        Some(
            h_flex()
                .id("background-project-task")
                .role(Role::Status)
                .h(px(38.))
                .px(px(12.))
                .gap(px(10.))
                .items_center()
                .flex_none()
                .border_b_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().magenta.opacity(0.045))
                .child(
                    Icon::new(gpui_kit::assets::IconName::ListTodo)
                        .size(px(15.))
                        .text_color(cx.theme().magenta),
                )
                .child(div().font_medium().text_size(px(13.)).child(label))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .when(prompt, |text| text.text_color(cx.theme().foreground))
                        .child(summary.clone())
                        .id("background-task-summary")
                        .tooltip(move |window, cx| Tooltip::new(summary.clone()).build(window, cx)),
                )
                .child(controls::button(
                    "task-restore",
                    "View task",
                    false,
                    self.can_open_dialog(cx),
                    cx,
                    Self::restore_task,
                ))
                .into_any_element(),
        )
    }
}

pub(super) struct PendingSave {
    _write: Task<()>,
    other_review: Option<u64>,
}

impl TaskPanel {
    pub(super) fn track_save(&mut self, write: Task<()>, preserve_selection: bool) {
        self.saving = Some(PendingSave {
            _write: write,
            other_review: self.running_id().filter(|_| preserve_selection),
        });
    }

    pub(super) fn saving_review(&self) -> Option<u64> {
        self.saving.as_ref()?.other_review
    }

    // A reviewer may finish while the user reads or edits another plan.
    // Preserve its position, focus and draft only against the same version.
    pub(super) fn finish_background_review(
        &mut self,
        board: TaskBoard,
        cx: &mut Context<'_, MainView>,
    ) {
        // A board can take the new card immediately. Preserve the old
        // revision only while someone is reading or editing its details.
        if self.on_board() && !self.editing_feedback {
            self.run = None;
            self.reconcile(board, cx);
            return;
        }
        let version = self.selected_task().map(ProjectTask::version);
        if !board
            .tasks()
            .iter()
            .any(|task| Some(task.version()) == version)
        {
            self.stale_plan = self.selected_task().cloned();
            self.mark_outdated(version);
        }
        self.board = Some(board);
        self.run = None;
        cx.notify();
    }
}

impl TaskPanel {
    pub(super) fn visible_error(&self) -> Option<&str> {
        // A discovery notice belongs to a displayed version, unlike a
        // failed write which must stay visible until resolved.
        self.error
            .as_deref()
            .or(self.decision_error.as_deref())
            .or_else(|| {
                if self.conflicts.is_empty()
                    || !self.selected_task().is_some_and(|task| self.outdated(task))
                {
                    return None;
                }
                if self.editing_feedback {
                    Some(Self::STALE_FEEDBACK)
                } else if self.busy() {
                    Some("Plan changed. Waiting for the current review.")
                } else if self.view.page == Page::Detail {
                    Some("Plan changed. Return to the board to reload.")
                } else if self.on_board() {
                    None
                } else {
                    Some("Plan changed. Reopen project tasks to reload.")
                }
            })
    }

    // A failed reload must never make a rejected revision actionable again.
    fn mark_outdated(&mut self, version: Option<TaskVersion>) {
        if let Some(version) = version
            && !self.conflicts.contains(&version)
        {
            self.conflicts.push(version);
        }
    }

    pub(in crate::app) fn inbox_tasks(&self) -> Option<(&std::path::Path, &[ProjectTask])> {
        Some((&self.origin.1, self.board.as_ref()?.tasks()))
    }

    pub(in crate::app) fn inbox_versions(&self) -> Option<(PathBuf, HashMap<u64, TaskVersion>)> {
        let (path, tasks) = self.inbox_tasks()?;
        let versions = tasks
            .iter()
            .filter(|task| task.stage() == Stage::NeedsDecision)
            .map(|task| (task.id(), task.version()))
            .collect();
        Some((path.to_owned(), versions))
    }

    pub(in crate::app) fn retire_inbox_versions(
        &mut self,
        path: &std::path::Path,
        versions: HashMap<u64, TaskVersion>,
    ) {
        if self.origin.1 != path || versions.is_empty() {
            return;
        }
        for version in versions.into_values() {
            self.mark_outdated(Some(version));
        }
    }

    const STALE_FEEDBACK: &'static str =
        "Plan changed. Copy your feedback before returning to the board.";

    pub(super) fn plan_blocker(
        &self,
        root: &std::path::Path,
        id: u64,
        cx: &App,
    ) -> Option<&'static str> {
        if self.editing_feedback && self.selected_task().is_some_and(|task| self.outdated(task)) {
            return Some(Self::STALE_FEEDBACK);
        }
        (self.blocks_close(cx) && (self.origin.1 != root || !self.allows(Intent::Select(id))))
            .then_some("Finish the current task or save your changes first.")
    }

    pub(in crate::app) fn show_saved_plan(
        &self,
        root: &std::path::Path,
        saved: &ProjectTask,
    ) -> bool {
        let Some((path, tasks)) = self.inbox_tasks() else {
            return true;
        };
        // A conflict keeps the draft on its original revision. Only a newer
        // decision from disk may stand in for that stale board entry.
        path != root
            || (!self.conflicts.is_empty()
                && !self.outdated(saved)
                && tasks.iter().any(|old| {
                    old.id() == saved.id()
                        && self.outdated(old)
                        && old.steps().len() < saved.steps().len()
                }))
    }

    pub(super) fn save_error(
        &mut self,
        error: BoardError,
        revision: Option<TaskVersion>,
        decision: bool,
    ) {
        // A completed review may be queued behind a decision about a
        // different task. Only the attempted write owns this failure.
        if error == BoardError::Conflict {
            self.mark_outdated(revision);
        }
        if decision && let Some(id) = self.selected {
            self.decision_error = Some(match error {
                BoardError::Conflict => format!("Task #{id} changed. Your decision wasn’t saved."),
                BoardError::Write => {
                    format!("Decision #{id} wasn’t saved. Check local storage and retry.")
                }
                _ => format!("Decision on #{id} wasn’t saved. {error}"),
            });
            return;
        }
        if let Some(run) = &mut self.run {
            run.cancel_handoff();
            run.write_error = Some(error);
        }
        self.error = Some(match self.pending_result() {
            Some(id) if self.run.as_ref().is_some_and(AgentRun::plan_conflict) => {
                format!("Task #{id} changed. Its plan couldn’t be saved.")
            }
            Some(id) if error == BoardError::Conflict => {
                format!("Task #{id} changed. Its review couldn’t be saved.")
            }
            Some(id) => format!("Review #{id} wasn’t saved. Check local storage."),
            None => error.to_string(),
        });
    }

    pub(super) fn pending_result(&self) -> Option<u64> {
        self.run
            .as_ref()
            .filter(|r| r.pending_review() || r.plan_conflict())
            .map(|r| r.id)
    }

    // A confirmation opened before the background write failed cannot
    // authorise throwing away both the review and an unrelated draft.
    pub(super) fn resolve_result(
        &mut self,
        intent: Intent,
        confirmed: bool,
        window: &mut Window,
        cx: &mut Context<'_, MainView>,
    ) -> bool {
        let Some(id) = self.pending_result() else {
            return false;
        };
        let discard = Intent::DiscardResult(id);
        // Back without a draft only changes the view. Reselecting a
        // card, closing or switching layout can drop the pending run.
        if !self.editing_feedback && !confirmed && intent == Intent::Board {
            return false;
        }
        if confirmed && intent == discard && self.confirmation == Some(discard) {
            if self.run.as_ref().is_some_and(|r| r.write_error.is_some()) {
                self.error = None;
            }
            // The discarded result may belong to a task removed on disk.
            // Reload it before offering to start new work on that task.
            let stale = self.run_selected()
                && self
                    .run
                    .as_ref()
                    .is_some_and(|run| run.write_error == Some(BoardError::Conflict));
            self.run = None;
            if stale {
                self.view.page = Page::Board;
                self.confirmation = None;
                self.focus_board(window, cx);
                cx.notify();
            } else {
                self.cancel_confirmation(window, cx);
            }
        } else {
            self.confirmation = Some(discard);
            self.focus.focus(window, cx);
            cx.notify();
        }
        true
    }
}
