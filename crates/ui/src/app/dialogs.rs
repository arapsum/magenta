use super::MainView;

impl MainView {
    pub(super) fn navigation_page(&self, width: gpui_kit::Pixels) -> bool {
        (self.review_inbox.is_some() && width >= gpui_kit::px(1150.))
            || (self.session_board_is_open() && width >= gpui_kit::px(1160.))
            || (self.finder_open.is_open()
                && self.finder_scope == super::finder::FinderScope::Chats
                && width >= gpui_kit::px(1050.))
    }

    pub(super) fn close_navigation_page(
        &mut self,
        w: &mut gpui_kit::Window,
        cx: &mut gpui_kit::Context<'_, Self>,
    ) {
        if !self.navigation_page(Self::content_size(w).width) {
            return;
        }
        if self.review_inbox.is_some() {
            self.close_review_inbox(w, cx);
        } else if self.session_board_is_open() {
            self.close_session_board(w, cx);
        } else if self.finder_open.is_open() {
            self.close_finder(w, cx);
        }
    }

    /// The finder can switch scopes in place. Other dialogs need exclusive focus.
    pub(super) const fn has_dialog(&self) -> bool {
        self.review_inbox.is_some()
            || self.session_board_is_open()
            || self.activity.is_some()
            || (self.library.is_some() && self.configuration.is_none())
            || self.worktrees.is_some()
            || self.commits.is_some()
            || self.comparison.is_some()
            || self.temporary.is_some()
            || self.export.is_some()
            || self.pending_deletion.is_some()
    }

    pub(super) fn can_open_dialog(&self, cx: &gpui_kit::App) -> bool {
        !self.has_dialog()
            && self.library.is_none()
            && !self.finder_open.is_open()
            && !self.close_requested.is_requested()
            && !self.sidebar.read(cx).rename_is_open()
            && !self.tab.conversation.read(cx).attachment_preview_is_open()
    }
}
