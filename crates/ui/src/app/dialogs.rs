use super::MainView;

impl MainView {
    /// The finder can switch scopes in place. Other dialogs need exclusive focus.
    pub(super) const fn has_dialog(&self) -> bool {
        self.review_inbox.is_some()
            || self.session_board_is_open()
            || self.coding_agents.visible()
            || self.visible_task_board().is_some()
            || self.notes.is_some()
            || self.activity.is_some()
            || self.library.is_some()
            || self.worktrees.is_some()
            || self.commits.is_some()
            || self.comparison.is_some()
            || self.temporary.is_some()
            || self.export.is_some()
            || self.pending_deletion.is_some()
    }

    pub(super) fn can_open_dialog(&self, cx: &gpui_kit::App) -> bool {
        !self.has_dialog()
            && !self.finder_open.is_open()
            && !self.close_requested.is_requested()
            && !self.sidebar.read(cx).rename_is_open()
            && !self.tab.conversation.read(cx).attachment_preview_is_open()
    }
}
