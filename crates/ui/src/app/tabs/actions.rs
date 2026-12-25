use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub(in crate::app) enum TabAction {
    New,
    Close,
    Reopen,
    Next,
    Previous,
    TogglePin,
    Split,
    StackPanes,
    SwapPanes,
    ZoomPane,
    FocusOther,
    SessionBoard,
    CloseSessionBoard,
    JumpAttention,
    MultiChatDrafts,
    LatestUnread,
    MoveLeft,
    MoveRight,
}

pub(in crate::app) fn bind_keys(cx: &mut Context<'_, MainView>) {
    #[cfg(target_os = "macos")]
    let (new, close, reopen) = ("cmd-t", "cmd-w", "cmd-shift-t");
    #[cfg(not(target_os = "macos"))]
    let (new, close, reopen) = ("ctrl-t", "ctrl-w", "ctrl-shift-t");
    #[cfg(target_os = "macos")]
    let (move_left, move_right) = ("cmd-shift-pageup", "cmd-shift-pagedown");
    #[cfg(not(target_os = "macos"))]
    let (move_left, move_right) = ("ctrl-shift-pageup", "ctrl-shift-pagedown");
    let outside_files = Some("!AgentWorkbench");
    cx.bind_keys([
        KeyBinding::new(new, TabAction::New, None),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-alt-s"
            } else {
                "ctrl-alt-s"
            },
            TabAction::Split,
            None,
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-shift-u"
            } else {
                "ctrl-shift-u"
            },
            TabAction::LatestUnread,
            None,
        ),
        KeyBinding::new("f6", TabAction::FocusOther, None),
        KeyBinding::new("f8", TabAction::JumpAttention, None),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-alt-b"
            } else {
                "ctrl-alt-b"
            },
            TabAction::SessionBoard,
            None,
        ),
        KeyBinding::new("escape", TabAction::CloseSessionBoard, Some("SessionBoard")),
        KeyBinding::new(close, TabAction::Close, outside_files),
        KeyBinding::new(reopen, TabAction::Reopen, None),
        KeyBinding::new("ctrl-tab", TabAction::Next, outside_files),
        KeyBinding::new("ctrl-shift-tab", TabAction::Previous, outside_files),
        KeyBinding::new(move_left, TabAction::MoveLeft, outside_files),
        KeyBinding::new(move_right, TabAction::MoveRight, outside_files),
    ]);
}

impl MainView {
    pub(in crate::app) fn on_tab_action(
        &mut self,
        action: TabAction,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if action == TabAction::CloseSessionBoard {
            self.close_session_board(window, cx);
            return;
        }
        if action == TabAction::JumpAttention && self.session_board_is_open() {
            self.jump_from_session_board(window, cx);
            return;
        }
        if self.has_dialog() || self.finder_open.is_open() {
            return;
        }
        if action == TabAction::Close && self.configuration.is_some() {
            self.configuration_back(window, cx);
            return;
        }
        if action == TabAction::Close && self.coding_agents.visible() {
            self.fold_agents(window, cx);
            return;
        }
        let navigation = match action {
            TabAction::TogglePin => {
                self.toggle_active_tab_pin(cx);
                return;
            }
            TabAction::MoveLeft | TabAction::MoveRight => {
                let step = if action == TabAction::MoveLeft { -1 } else { 1 };
                self.move_active_tab(step, cx);
                return;
            }
            TabAction::Split => {
                if self.tabs.split.take().is_some() {
                    self.focus_conversation_input(window, cx);
                    cx.notify();
                    return;
                }
                Navigation::Split(None)
            }
            TabAction::StackPanes | TabAction::SwapPanes | TabAction::ZoomPane => {
                self.change_panes(action, cx);
                return;
            }
            TabAction::SessionBoard | TabAction::MultiChatDrafts => {
                self.open_session_board(action == TabAction::MultiChatDrafts, window, cx);
                return;
            }
            TabAction::JumpAttention => {
                self.jump_to_attention(window, cx);
                return;
            }
            TabAction::CloseSessionBoard => return,
            TabAction::LatestUnread => {
                let Some(id) = self.response_runs.latest_unread() else {
                    return;
                };
                if self
                    .tab_for_conversation(id)
                    .is_some_and(|tab| tab.conversation.read(cx).is_viewing_older_messages())
                {
                    Navigation::Latest(id)
                } else {
                    Navigation::Conversation(id)
                }
            }
            TabAction::FocusOther => {
                let Some(other) = self.other_pane_key() else {
                    return;
                };
                Navigation::SelectTab(other)
            }
            TabAction::New => Navigation::New,
            TabAction::Close => Navigation::CloseTab(self.tab.key()),
            TabAction::Reopen => {
                let Some(last) = self.tabs.closed.last() else {
                    return;
                };
                last.id
                    .map_or(Navigation::RestoreDraft, Navigation::Conversation)
            }
            TabAction::Next | TabAction::Previous => {
                let count = self.tabs.inactive.len() + 1;
                let offset = if action == TabAction::Next {
                    1
                } else {
                    count - 1
                };
                let index = (self.tabs.index + offset) % count;
                let Some(tab) = self.open_tabs().nth(index) else {
                    return;
                };
                Navigation::SelectTab(tab.key())
            }
        };
        self.start_navigation(navigation, window, cx);
    }
}
