//! The Build queue and Project room can write while this window is in the
//! background. Reconcile a clean board by ID without reopening the dialog.
use super::*;

impl TaskPanel {
    fn can_refresh(&self, cx: &App) -> bool {
        self.on_board() && !self.minimized() && self.run.is_none() && self.can_share(cx)
    }

    pub(in crate::app::project_tasks) fn reconcile(
        &mut self,
        board: TaskBoard,
        cx: &mut Context<'_, MainView>,
    ) {
        if self.board.as_ref() == Some(&board) {
            return;
        }
        let previous = self.selected_task().map(ProjectTask::version);
        let exists = |id: &u64| board.tasks().iter().any(|task| task.id() == *id);
        self.selected = self.selected.filter(exists);
        let cursor = self
            .view
            .cursor
            .filter(exists)
            .or(self.selected)
            .or_else(|| board.tasks().last().map(ProjectTask::id));
        self.board = Some(board);
        if self.selected_task().map(ProjectTask::version) != previous {
            self.decision_error = None;
            self.set_revision(self.latest(), cx);
        }
        self.reveal_card(cursor);
        cx.notify();
    }
}

impl MainView {
    pub(in crate::app) fn refresh_task_board(&mut self, window: &Window, cx: &Context<'_, Self>) {
        let Some(panel) = self
            .project_tasks
            .as_mut()
            .filter(|panel| panel.can_refresh(cx))
        else {
            return;
        };
        let store = self.task_store.clone();
        let root = panel.origin.1.clone();
        // Replacing the handle cancels any earlier read. Closing the panel or
        // starting a save also drops it, even if this project reopens at once.
        panel.view.refresh = Some(cx.spawn_in(window, async move |view, window| {
            let result = window
                .background_executor()
                .spawn(async move { store.load(&root) })
                .await;
            _ = view.update_in(window, |main, _, cx| {
                let Some(panel) = main.project_tasks.as_mut().filter(|p| p.can_refresh(cx)) else {
                    return;
                };
                match result {
                    Ok(board) => {
                        if panel.view.refresh_error.take().is_some() {
                            cx.notify();
                        }
                        panel.reconcile(board, cx);
                    }
                    Err(error) => {
                        panel.view.refresh_error = Some(format!("Couldn’t refresh tasks. {error}"));
                        cx.notify();
                    }
                }
            });
        }));
    }
}
