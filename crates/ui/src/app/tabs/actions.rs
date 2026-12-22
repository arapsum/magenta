use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub(in crate::app) enum TabAction {
    New,
    Close,
    Reopen,
    Next,
    Previous,
}

pub(in crate::app) fn bind_keys(cx: &mut Context<'_, MainView>) {
    #[cfg(target_os = "macos")]
    let (new, close, reopen) = ("cmd-t", "cmd-w", "cmd-shift-t");
    #[cfg(not(target_os = "macos"))]
    let (new, close, reopen) = ("ctrl-t", "ctrl-w", "ctrl-shift-t");
    let outside_files = Some("!AgentWorkbench");
    cx.bind_keys([
        KeyBinding::new(new, TabAction::New, None),
        KeyBinding::new(close, TabAction::Close, outside_files),
        KeyBinding::new(reopen, TabAction::Reopen, None),
        KeyBinding::new("ctrl-tab", TabAction::Next, outside_files),
        KeyBinding::new("ctrl-shift-tab", TabAction::Previous, outside_files),
    ]);
}

impl MainView {
    pub(in crate::app) fn on_tab_action(
        &mut self,
        action: TabAction,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.library.is_some()
            || self.comparison.is_some()
            || self.has_review_or_notes()
            || self.finder_open.is_open()
            || self.pending_deletion.is_some()
            || self.export.is_some()
        {
            return;
        }
        let navigation = match action {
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
