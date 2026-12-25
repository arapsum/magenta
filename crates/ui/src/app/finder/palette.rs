//! The palette only opens local UI or changes the current view. All sends,
//! file writes and project permissions stay behind their usual review flows.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Command {
    NewTab,
    Library,
    Notes,
    Insights,
    ToolHistory,
    ReferenceChat,
    OpenSession,
    Inbox,
    SessionBoard,
    CodingAgents,
    Configuration,
    JumpAttention,
    MultiChatDrafts,
    Compare,
    Temporary,
    ChatSearch,
    TabSearch,
    ProjectSearch,
    ProjectTasks,
    IdleTabs,
    QuickOpen,
    CodeSearch,
    ReopenFile,
    CommitHistory,
    Bookmarks,
    Find,
    PreviousQuestion,
    NextQuestion,
    Export,
    Quiet,
    Standard,
    Expanded,
    TogglePin,
    Split,
    StackPanes,
    SwapPanes,
    ZoomPane,
    FocusOther,
    LatestUnread,
    Sidebar,
    Settings,
    Setup,
}

impl Command {
    const ALL: [Self; 42] = [
        Self::NewTab,
        Self::Library,
        Self::Notes,
        Self::Insights,
        Self::ToolHistory,
        Self::ReferenceChat,
        Self::OpenSession,
        Self::Inbox,
        Self::SessionBoard,
        Self::CodingAgents,
        Self::Configuration,
        Self::JumpAttention,
        Self::MultiChatDrafts,
        Self::Compare,
        Self::Temporary,
        Self::ChatSearch,
        Self::TabSearch,
        Self::ProjectSearch,
        Self::ProjectTasks,
        Self::IdleTabs,
        Self::QuickOpen,
        Self::CodeSearch,
        Self::ReopenFile,
        Self::CommitHistory,
        Self::Bookmarks,
        Self::Find,
        Self::PreviousQuestion,
        Self::NextQuestion,
        Self::Export,
        Self::Quiet,
        Self::Standard,
        Self::Expanded,
        Self::TogglePin,
        Self::Split,
        Self::StackPanes,
        Self::SwapPanes,
        Self::ZoomPane,
        Self::FocusOther,
        Self::LatestUnread,
        Self::Sidebar,
        Self::Settings,
        Self::Setup,
    ];

    const fn title(self, pinned: bool) -> &'static str {
        match self {
            Self::NewTab => "New chat tab",
            Self::Library => "Prompt library",
            Self::Notes => "Working notes",
            Self::Insights => "Activity insights",
            Self::ToolHistory => "Tool activity history",
            Self::ReferenceChat => "Reference another chat",
            Self::OpenSession => "Open external session",
            Self::Inbox => "Review inbox",
            Self::SessionBoard => "Session board",
            Self::CodingAgents => "Coding agents",
            Self::Configuration => "Configuration",
            Self::JumpAttention => "Jump to attention",
            Self::MultiChatDrafts => "Multi-chat drafts",
            Self::Compare => "Compare models",
            Self::Temporary => "Temporary chat",
            Self::ChatSearch => "Search chats",
            Self::TabSearch => "Search open tabs",
            Self::ProjectTasks => "Project tasks",
            Self::ProjectSearch => "Switch projects",
            Self::IdleTabs => "Review idle tabs",
            Self::QuickOpen => "Quick open project file",
            Self::CodeSearch => "Search in project",
            Self::ReopenFile => "Reopen closed file",
            Self::CommitHistory => "View commit history",
            Self::Bookmarks => "Message bookmarks",
            Self::Find => "Find in conversation",
            Self::PreviousQuestion => "Previous question",
            Self::NextQuestion => "Next question",
            Self::Export => "Export conversation…",
            Self::Split => "Toggle split view",
            Self::StackPanes => "Toggle stacked panes",
            Self::SwapPanes => "Swap conversation panes",
            Self::ZoomPane => "Toggle pane zoom",
            Self::LatestUnread => "Go to latest unread reply",
            Self::FocusOther => "Focus the other pane",
            Self::Quiet => ActivityView::Quiet.label(),
            Self::Standard => ActivityView::Standard.label(),
            Self::Expanded => ActivityView::Expanded.label(),
            Self::TogglePin if pinned => "Unpin tab",
            Self::TogglePin => "Pin tab",
            Self::Sidebar => "Toggle sidebar",
            Self::Settings => "Settings",
            Self::Setup => "Setup and readiness",
        }
    }

    const fn icon(self) -> gpui_kit::assets::IconName {
        use gpui_kit::assets::IconName as Glyph;
        match self {
            Self::NewTab | Self::MultiChatDrafts => Glyph::MessageSquarePlus,
            Self::Library => Glyph::BookOpen,
            Self::Notes => Glyph::NotebookPen,
            Self::Insights => Glyph::ChartColumn,
            Self::ToolHistory => Glyph::Wrench,
            Self::ReferenceChat => Glyph::MessageSquareQuote,
            Self::OpenSession => Glyph::FileText,
            Self::Inbox => Glyph::Inbox,
            Self::CodingAgents => Glyph::Bot,
            Self::SessionBoard | Self::IdleTabs => Glyph::Layers,
            Self::JumpAttention | Self::NextQuestion => Glyph::ArrowDown,
            Self::Compare => Glyph::GitCompare,
            Self::Temporary => Glyph::Clock,
            Self::ChatSearch | Self::CodeSearch | Self::Find => Glyph::Search,
            Self::TabSearch => Glyph::AppWindow,
            Self::ProjectSearch => Glyph::Folder,
            Self::QuickOpen => Glyph::Files,
            Self::ReopenFile => Glyph::FolderOpen,
            Self::CommitHistory => Glyph::GitCommitHorizontal,
            Self::Bookmarks => Glyph::Star,
            Self::PreviousQuestion => Glyph::ArrowUp,
            Self::Export => Glyph::Download,
            Self::ProjectTasks | Self::Quiet | Self::Standard | Self::Expanded => Glyph::ListTodo,
            Self::TogglePin => Glyph::Pin,
            Self::Split
            | Self::StackPanes
            | Self::SwapPanes
            | Self::ZoomPane
            | Self::FocusOther => Glyph::Columns2,
            Self::LatestUnread => Glyph::MessageSquare,
            Self::Sidebar => Glyph::PanelLeft,
            Self::Settings | Self::Configuration => Glyph::Settings,
            Self::Setup => Glyph::ListChecks,
        }
    }

    const fn terms(self) -> &'static str {
        match self {
            Self::NewTab => "create conversation draft",
            Self::Library => "template saved tasks run variables",
            Self::Notes => "markdown revision document",
            Self::Insights => "usage daily models tokens projects statistics history",
            Self::ToolHistory => "search runs calls errors failed stopped rejected",
            Self::ReferenceChat => "quote saved digest conversation excerpt history context",
            Self::OpenSession => "claude code codex jsonl history reader local log",
            Self::Inbox => "approvals running responses changes",
            Self::CodingAgents => {
                "cli terminal acp codex omp oh my pi opencode claude gemini start resume"
            }
            Self::SessionBoard => "open chats background work running idle agent status",
            Self::JumpAttention => "next pending decision approval question workspace review",
            Self::MultiChatDrafts => "delegate prepare prompt instruction recipients open tabs",
            Self::Compare => "answers side by side",
            Self::Temporary => "private session unsaved discard",
            Self::ChatSearch => "history conversations",
            Self::TabSearch => "drafts open projects switch running",
            Self::ProjectTasks => {
                "kanban board team agent collaboration delegate planner reviewer handoff brief"
            }
            Self::ProjectSearch => "search folders group paths workspace",
            Self::IdleTabs => "clean up close inactive tabs",
            Self::QuickOpen => "search paths files workbench",
            Self::CodeSearch => "find in files contents code text grep workbench",
            Self::ReopenFile => "last restore editor project workbench",
            Self::CommitHistory => "git log commits repository changes project",
            Self::Bookmarks => "star saved search",
            Self::Find => "thread search text",
            Self::PreviousQuestion => "jump earlier prompt turn",
            Self::NextQuestion => "jump later prompt turn",
            Self::Export => "save copy transcript markdown json",
            Self::Quiet => "hide completed steps summary tools",
            Self::Standard => "fold finished steps default tools",
            Self::Expanded => "show all completed steps detailed tools",
            Self::TogglePin => "window keep",
            Self::Split => "two conversations side by side panels",
            Self::StackPanes => "vertical horizontal orientation above below side by side",
            Self::SwapPanes => "exchange order positions",
            Self::ZoomPane => "maximize restore expand focused pane",
            Self::LatestUnread => "new finished failed background response",
            Self::FocusOther => "switch split pane",
            Self::Sidebar => "show hide panel",
            Self::Settings => "appearance theme preferences",
            Self::Configuration => "agent profiles providers prompts defaults",
            Self::Setup => "provider account connect project status",
        }
    }

    const fn shortcut(self) -> &'static str {
        if matches!(self, Self::CodeSearch) {
            return super::code::CODE_SEARCH_SHORTCUT;
        }
        let mac = cfg!(target_os = "macos");
        let (linux_key, mac_key) = match self {
            Self::Split => ("Ctrl+Alt+S", "⌥⌘S"),
            Self::LatestUnread => ("Ctrl+Shift+U", "⇧⌘U"),
            Self::FocusOther => ("F6", "F6"),
            Self::SessionBoard => ("Ctrl+Alt+B", "⌥⌘B"),
            Self::JumpAttention => ("F8", "F8"),
            Self::NewTab => ("Ctrl+T", "⌘T"),
            Self::Temporary => ("Ctrl+Shift+M", "⇧⌘M"),
            Self::Library => ("Ctrl+Shift+P", "⇧⌘P"),
            Self::Notes => ("Ctrl+Shift+N", "⇧⌘N"),
            Self::Inbox => ("Ctrl+Shift+I", "⇧⌘I"),
            Self::ChatSearch => ("Ctrl+K", "⌘K"),
            Self::QuickOpen => ("Ctrl+P", "⌘P"),
            Self::TabSearch => ("Ctrl+Shift+A", "⇧⌘A"),
            Self::ProjectSearch => ("Ctrl+Shift+O", "⇧⌘O"),
            Self::Bookmarks => ("Ctrl+Shift+B", "⇧⌘B"),
            Self::PreviousQuestion => ("Alt+Page Up", "⌥Page Up"),
            Self::NextQuestion => ("Alt+Page Down", "⌥Page Down"),
            Self::Find => ("Ctrl+F", "⌘F"),
            Self::Export => ("Ctrl+Shift+S", "⇧⌘S"),
            _ => ("", ""),
        };
        if mac { mac_key } else { linux_key }
    }

    fn available(self, main: &MainView, cx: &gpui_kit::App) -> bool {
        match self {
            Self::ReopenFile => {
                main.tab
                    .workbench
                    .as_ref()
                    .is_some_and(|bench| bench.read(cx).last_closed_file().is_some())
                    && main.finder_project(cx).is_some()
            }
            Self::ProjectSearch => main.projects.is_some(),
            Self::CodeSearch | Self::CommitHistory | Self::ProjectTasks => {
                main.finder_project(cx).is_some()
            }
            Self::LatestUnread => main.response_runs.latest_unread().is_some(),
            Self::JumpAttention => main.has_attention(),
            Self::MultiChatDrafts => main.can_prepare_multi_chat_drafts(cx),
            Self::Split => main.can_split_tabs(cx),
            Self::StackPanes | Self::SwapPanes | Self::ZoomPane | Self::FocusOther => {
                main.other_pane_key().is_some()
            }
            Self::PreviousQuestion | Self::NextQuestion | Self::Find | Self::Export => {
                main.tab.id.is_some() && main.can_edit_history()
            }
            _ => true,
        }
    }
}

impl MainView {
    pub(super) fn palette_results(&self, query: &str, cx: &gpui_kit::App) -> Vec<Command> {
        let query = query.to_lowercase();
        let mut matches: Vec<_> = Command::ALL
            .into_iter()
            .filter(|command| {
                if !command.available(self, cx) {
                    return false;
                }
                let title = command.title(self.tab.pinned).to_lowercase();
                let shortcut = command.shortcut().to_lowercase();
                query.split_whitespace().all(|word| {
                    title.contains(word)
                        || command.terms().contains(word)
                        || shortcut.contains(word)
                })
            })
            .collect();
        if let Some(index) = matches
            .iter()
            .position(|command| command.title(self.tab.pinned).eq_ignore_ascii_case(&query))
        {
            matches[..=index].rotate_right(1);
        }
        matches
    }

    pub(super) fn run_palette_command(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.finder_open.is_open()
            || self.finder_scope != FinderScope::Actions
            || self.close_requested.is_requested()
            || !command.available(self, cx)
        {
            return;
        }
        self.close_finder(window, cx);
        if !matches!(command, Command::Configuration | Command::Library)
            && !self.leave_configuration(cx)
        {
            return;
        }
        match command {
            Command::NewTab => self.on_tab_action(tabs::TabAction::New, window, cx),
            Command::Library => self.open_prompt_library(None, window, cx),
            Command::Notes => self.open_notes(None, window, cx),
            Command::Insights => self.open_activity(activity::Scope::Insights, window, cx),
            Command::ToolHistory => self.open_activity(activity::Scope::Tools, window, cx),
            Command::ReferenceChat => self.open_activity(activity::Scope::Chats, window, cx),
            Command::OpenSession => self.open_activity(activity::Scope::Session, window, cx),
            Command::Inbox => self.open_review_inbox(window, cx),
            Command::CodingAgents => self.open_coding_agents(window, cx),
            Command::Configuration => self.open_configuration(window, cx),
            Command::SessionBoard => self.on_tab_action(tabs::TabAction::SessionBoard, window, cx),
            Command::JumpAttention => {
                self.on_tab_action(tabs::TabAction::JumpAttention, window, cx);
            }
            Command::MultiChatDrafts => {
                self.on_tab_action(tabs::TabAction::MultiChatDrafts, window, cx);
            }
            Command::Compare => {
                let text = self.tab.composer.read(cx).prompt_text(cx);
                self.open_comparison(text, window, cx);
            }
            Command::Temporary => self.open_temporary(window, cx),
            Command::ChatSearch => self.open_finder(window, cx),
            Command::ReopenFile => {
                if let Some(workbench) = self.tab.workbench.clone() {
                    self.close_thread_find(false, window, cx);
                    self.park_tools(cx);
                    self.tab.workbench_open = true;
                    workbench.update(cx, |bench, cx| bench.reopen_file(window, cx));
                    cx.notify();
                }
            }
            Command::QuickOpen => self.on_finder_action(&FinderAction::Files, window, cx),
            Command::CodeSearch => self.open_project_search(None, window, cx),
            Command::ProjectTasks => self.open_project_tasks(window, cx),
            Command::CommitHistory => self.open_project_commits(None, window, cx),
            Command::IdleTabs => {
                self.on_finder_action(&FinderAction::Tabs, window, cx);
                self.finder_input.update(cx, |input, cx| {
                    input.set_value("is:idle ", window, cx);
                });
            }
            Command::TabSearch => self.on_finder_action(&FinderAction::Tabs, window, cx),
            Command::ProjectSearch => self.on_finder_action(&FinderAction::Projects, window, cx),
            Command::Bookmarks => self.on_finder_action(&FinderAction::Bookmarks, window, cx),
            Command::PreviousQuestion | Command::NextQuestion => {
                self.jump_question(command == Command::NextQuestion, window, cx);
            }
            Command::Find => {
                self.on_thread_find_action(thread_find::FindInThread::Open, window, cx);
            }
            Command::Export => {
                if let Some(id) = self.tab.id {
                    self.open_export(id, window, cx);
                }
            }
            Command::Split => self.on_tab_action(tabs::TabAction::Split, window, cx),
            Command::StackPanes => self.on_tab_action(tabs::TabAction::StackPanes, window, cx),
            Command::SwapPanes => self.on_tab_action(tabs::TabAction::SwapPanes, window, cx),
            Command::ZoomPane => self.on_tab_action(tabs::TabAction::ZoomPane, window, cx),
            Command::LatestUnread => self.on_tab_action(tabs::TabAction::LatestUnread, window, cx),
            Command::FocusOther => self.on_tab_action(tabs::TabAction::FocusOther, window, cx),
            Command::Quiet => self.set_activity_view(ActivityView::Quiet, cx),
            Command::Standard => self.set_activity_view(ActivityView::Standard, cx),
            Command::Expanded => self.set_activity_view(ActivityView::Expanded, cx),
            Command::TogglePin => self.on_tab_action(tabs::TabAction::TogglePin, window, cx),
            Command::Sidebar => self.sidebar.update(cx, SidebarView::toggle_collapsed),
            Command::Settings => self.open_settings(window, cx),
            Command::Setup => self.open_setup(window, cx),
        }
    }

    pub(super) fn palette_rows(
        &self,
        commands: Vec<Command>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        self.finder_list()
            .when(commands.is_empty(), |list| {
                list.child(crate::components::visual::empty_state(
                    gpui_kit::assets::IconName::Command,
                    "No matching actions",
                    "Try a command name or a keyboard shortcut.",
                    cx,
                ))
            })
            .children(commands.into_iter().enumerate().map(|(index, command)| {
                let selected = self.finder_selected == index;
                let label = command.title(self.tab.pinned);
                Button::new(("palette-action", command as usize))
                    .debug_selector(move || format!("palette-{command:?}"))
                    .ghost()
                    .small()
                    .selected(selected)
                    .role(Role::ListBoxOption)
                    .accessibility_label(label)
                    .w_full()
                    .flex_none()
                    .h(px(38.))
                    .px(px(10.))
                    .rounded(px(8.))
                    .when(selected, |row| {
                        row.bg(cx.theme().accent)
                            .text_color(cx.theme().accent_foreground)
                    })
                    .focus_visible(|row| row.border_1().border_color(cx.theme().ring))
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(11.))
                            .child(Icon::new(command.icon()).size(px(16.)).text_color(
                                if selected {
                                    cx.theme().magenta
                                } else {
                                    cx.theme().muted_foreground
                                },
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .font_medium()
                                    .text_size(px(13.))
                                    .truncate()
                                    .child(label),
                            )
                            .when(!command.shortcut().is_empty(), |row| {
                                row.child(super::shell::keycap(command.shortcut(), cx))
                            }),
                    )
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.run_palette_command(command, window, cx);
                    }))
            }))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::Command;
    use gpui_kit::{
        AssetSource as _,
        assets::{Assets, IconName},
    };

    #[test]
    fn finder_glyphs_are_in_the_desktop_bundle() {
        let scopes = [
            IconName::MessageSquare,
            IconName::AppWindow,
            IconName::Files,
            IconName::Star,
            IconName::Command,
        ];
        for icon in Command::ALL.map(Command::icon).into_iter().chain(scopes) {
            let path = icon.path();
            assert!(
                crate::UiIcons.load(&path).unwrap().is_some()
                    || Assets.load(&path).is_ok_and(|icon| icon.is_some()),
                "missing {path}"
            );
        }
    }
}
