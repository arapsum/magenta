use super::*;

pub(super) fn bind(cx: &mut Context<'_, MainView>) {
    tabs::bind_keys(cx);
    worktrees::bind_keys(cx);
    commits::bind_keys(cx);
    project_tasks::bind_keys(cx);
    coding_agents::bind_keys(cx);
    let code_query = Some("ProjectCodeQuery > Input");
    let agent_query = Some("AgentSearch > Input");
    cx.bind_keys([
        KeyBinding::new("up", configuration::CatalogAction::Previous, agent_query),
        KeyBinding::new("down", configuration::CatalogAction::Next, agent_query),
        KeyBinding::new("enter", configuration::CatalogAction::Open, agent_query),
        KeyBinding::new(
            "escape",
            configuration::Back,
            Some("WorkspaceConfiguration || (WorkspaceConfiguration > Input)"),
        ),
        KeyBinding::new(OPEN_FINDER_KEY, OpenConversationFinder, None),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-shift-a"
            } else {
                "ctrl-shift-a"
            },
            finder::FinderAction::Tabs,
            None,
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-p"
            } else {
                "ctrl-p"
            },
            finder::FinderAction::Files,
            None,
        ),
        KeyBinding::new(finder::CODE_SEARCH_KEY, finder::FinderAction::Code, None),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-shift-o"
            } else {
                "ctrl-shift-o"
            },
            finder::FinderAction::Projects,
            None,
        ),
        KeyBinding::new("f1", finder::FinderAction::Actions, None),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-shift-b"
            } else {
                "ctrl-shift-b"
            },
            finder::FinderAction::Bookmarks,
            None,
        ),
        KeyBinding::new(
            "escape",
            finder::FinderAction::Close,
            Some("ConversationFinder"),
        ),
        KeyBinding::new(
            "down",
            finder::FinderAction::Next,
            Some("ConversationFinder"),
        ),
        KeyBinding::new(
            "up",
            finder::FinderAction::Previous,
            Some("ConversationFinder"),
        ),
        KeyBinding::new(
            "alt-enter",
            finder::FinderAction::OpenBeside,
            Some("ConversationFinder"),
        ),
        KeyBinding::new(
            "enter",
            finder::FinderAction::Confirm,
            Some("ConversationFinder"),
        ),
        KeyBinding::new("escape", finder::FinderAction::Close, code_query),
        KeyBinding::new("down", finder::FinderAction::Next, code_query),
        KeyBinding::new("up", finder::FinderAction::Previous, code_query),
        KeyBinding::new("enter", finder::FinderAction::Confirm, code_query),
        KeyBinding::new(
            "enter",
            ConfirmConversationDeletion,
            Some("DeleteConversationDialog"),
        ),
        KeyBinding::new(
            "escape",
            CancelConversationDeletion,
            Some("DeleteConversationDialog"),
        ),
    ]);
    export::bind_keys(cx);
    prompts::bind_keys(cx);
    notes::bind_keys(cx);
    activity::bind_keys(cx);
    review_inbox::bind_keys(cx);
    compare::bind_keys(cx);
    temporary::bind_keys(cx);
    thread_find::bind_keys(cx);
}
