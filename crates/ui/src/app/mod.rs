mod account;
mod activity;
mod coding_agents;
mod commits;
mod compare;
mod configuration;
mod deletion;
mod dialogs;
mod dock;
mod export;
mod feedback;
mod finder;
mod generation;
mod history;
mod notes;
mod project_tasks;
mod projects;
mod prompts;
mod render;
mod review;
mod review_inbox;
mod rooms;
mod runs;
mod settings_window;
pub mod setup;
mod shortcuts;
mod sidebar;
mod tabs;
mod task_queue;
mod temporary;
#[cfg(test)]
#[path = "../../test/app/mod.rs"]
mod tests;
mod thread_find;
mod transient;
mod worktrees;

use std::{collections::HashMap, sync::Arc, time::Duration};

use gpui_kit::component::{
    ActiveTheme as _, FocusTrapElement as _, Icon, IconName, Selectable as _, Sizable as _,
    StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    AnyElement, AppContext as _, Context, Entity, FocusHandle, Focusable as _, FontWeight,
    HighlightStyle, KeyBinding, MouseButton, Render, Role, SharedString,
    StatefulInteractiveElement as _, StyledText, Subscription, Task, Window, WindowHandle, div,
    prelude::*, px,
};
use magenta_application::{
    ConversationHistory, ProjectCatalog, RegenerateMessage, RunWorkspaceAgent, SendMessage,
};
use magenta_core::{
    CommandCatalog, ConversationId, ConversationSearchResult, ModelCatalog, ModelDescriptor,
    ProviderAuthenticator, RepositoryAccess, SettingsStore,
};

pub use self::account::{AccountAction, AccountState};
pub use self::coding_agents::set_coding_agent_profile;
pub use self::finder::FinderAction;
pub use self::rooms::set_project_room_profile;
pub use self::settings_window::set_diagnostic_locations;
use self::settings_window::{SettingsDestination, SettingsWindow, SettingsWindowEvent};
use self::tabs::ConversationTab;
use crate::components::{
    agent_workbench::{AgentWorkbench, AgentWorkbenchEvent, WorkbenchSection},
    conversation::{ActivityView, ConversationView, ConversationViewEvent},
    prompt_input::{AgentCapability, PromptComposer, PromptComposerEvent, PromptWorkspacePanel},
    sidebar::{SidebarEvent, SidebarView},
    titlebar, workspace,
};

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
pub struct OpenConversationFinder;

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct ConfirmConversationDeletion;

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct CancelConversationDeletion;

#[cfg(target_os = "macos")]
const OPEN_FINDER_KEY: &str = "cmd-k";
#[cfg(not(target_os = "macos"))]
const OPEN_FINDER_KEY: &str = "ctrl-k";

pub struct MainView {
    sidebar: Entity<SidebarView>,
    tab: ConversationTab,
    tabs: tabs::Tabs,
    tab_subscriptions: Vec<Subscription>,
    feedback: feedback::PromptFeedback,
    send_message: SendMessage,
    agent: Option<RunWorkspaceAgent>,
    regenerate_message: RegenerateMessage,
    authenticator: Arc<dyn ProviderAuthenticator>,
    model_catalog: Arc<dyn ModelCatalog>,
    models: Vec<ModelDescriptor>,
    model_catalog_state: ModelCatalogState,
    chat_fallback_key: Option<String>,
    work_fallback_key: Option<String>,
    response_runs: runs::ResponseRunCoordinator,
    history: ConversationHistory,
    projects: Option<ProjectCatalog>,
    sidebar_picker: Option<Task<()>>,
    work_runtime: WorkRuntimeReadiness,
    storage_ready: StorageState,
    history_error: Option<crate::ErrorPresentation>,
    operation: history::Operation,
    operation_task: Option<Task<()>>,
    history_task: Option<Task<()>>,
    load_task: Option<Task<()>>,
    page_task: Option<Task<()>>,
    title_tasks: HashMap<ConversationId, history::TitleTask>,
    load_generation: u64,
    loading_conversation: Option<ConversationId>,
    deferred_navigation: Option<history::Navigation>,
    close_requested: CloseState,
    pending_deletion: Option<PendingDeletion>,
    export: Option<export::ExportDialog>,
    prompt_store: Arc<dyn magenta_core::PromptStore>,
    library: Option<prompts::OpenLibrary>,
    commits: Option<commits::CommitPanel>,
    worktrees: Option<worktrees::WorktreePanel>,
    task_store: Arc<dyn magenta_core::project_tasks::TaskStore>,
    coding_agents: coding_agents::Desk,
    configuration: Option<configuration::Configuration>,
    dock: dock::Dock,
    project_tasks: Option<project_tasks::TaskPanel>,
    board_projects: std::collections::HashSet<std::path::PathBuf>,
    task_queue_windows: Vec<task_queue::OpenQueue>,
    note_store: Arc<dyn magenta_core::NoteStore>,
    notes: Option<notes::Notes>,
    activity: Option<activity::Activity>,
    comparison: Option<compare::Comparison>,
    temporary: Option<temporary::TemporaryChat>,
    review_inbox: Option<review_inbox::ReviewInbox>,
    recent_decisions: std::collections::VecDeque<(String, String)>,
    account_state: AccountState,
    finder_open: PanelState,
    finder_scope: finder::FinderScope,
    finder_filter: magenta_core::HistoryFilter,
    finder_saved: finder::SavedSearches,
    finder_code: Option<finder::CodeSearch>,
    finder_files: Option<finder::FileSearch>,
    finder_scroll: gpui_kit::ScrollHandle,
    finder_input: Entity<InputState>,
    finder_focus_handle: FocusHandle,
    finder_return_focus: Option<FocusHandle>,
    finder_matches: finder::Matches,
    finder_selected: usize,
    finder_results: Vec<ConversationSearchResult>,
    finder_search_status: FinderSearchStatus,
    finder_search_generation: u64,
    finder_search_task: Option<Task<()>>,
    thread_find: thread_find::ThreadFind,
    focus_handle: FocusHandle,
    account_task: Option<Task<()>>,
    model_task: Option<Task<()>>,
    settings_store: Arc<dyn SettingsStore>,
    settings_load_task: Option<Task<()>>,
    pub(crate) setup_checks_expanded: bool,
    setup_save_task: Option<Task<()>>,
    setup_error: Option<crate::ErrorPresentation>,
    settings_window: Option<WindowHandle<gpui_kit::component::Root>>,
    settings_view: Option<Entity<SettingsWindow>>,
    settings_subscription: Option<Subscription>,
    subscriptions: Vec<Subscription>,
}

struct PendingDeletion {
    id: ConversationId,
    title: String,
    focus_handle: FocusHandle,
}

pub struct MainServices {
    pub authenticator: Arc<dyn ProviderAuthenticator>,
    pub model_catalog: Arc<dyn ModelCatalog>,
    pub command_catalog: Arc<dyn CommandCatalog>,
    pub settings_store: Arc<dyn SettingsStore>,
    pub instruction_store: Option<Arc<dyn magenta_core::ProjectInstructionStore>>,
    pub saved_search_store: Arc<dyn magenta_core::SavedSearchStore>,
    pub prompt_store: Arc<dyn magenta_core::PromptStore>,
    pub task_store: Arc<dyn magenta_core::project_tasks::TaskStore>,
    pub note_store: Arc<dyn magenta_core::NoteStore>,
    pub agent: Option<RunWorkspaceAgent>,
    pub projects: Option<ProjectCatalog>,
    pub repository: Option<Arc<dyn RepositoryAccess>>,
    pub work_runtime: WorkRuntimeReadiness,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BubblewrapCapability {
    Available,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorkRuntimeReadiness {
    bubblewrap: BubblewrapCapability,
}

impl WorkRuntimeReadiness {
    #[must_use]
    pub const fn new(bubblewrap: BubblewrapCapability) -> Self {
        Self { bubblewrap }
    }

    #[must_use]
    pub const fn bubblewrap(self) -> BubblewrapCapability {
        self.bubblewrap
    }
}

fn configure_agent_composer(
    composer: &Entity<PromptComposer>,
    agent: Option<&RunWorkspaceAgent>,
    cx: &mut Context<'_, MainView>,
) {
    let capability = agent
        .filter(|_| crate::settings::active_backend(cx).supports_projects())
        .map_or(AgentCapability::Unavailable, |agent| {
            if agent.supports_commands() {
                AgentCapability::Commands
            } else {
                AgentCapability::Files
            }
        });
    composer.update(cx, |composer, cx| {
        composer.set_agent_capability(capability, cx);
    });
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum ModelCatalogState {
    #[default]
    NotLoaded,
    Loading,
    Loaded,
    Failed(crate::ErrorPresentation),
}

impl ModelCatalogState {
    const fn is_loaded(self) -> bool {
        matches!(self, Self::Loaded)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum StorageState {
    #[default]
    Loading,
    Ready,
    Failed,
}

impl StorageState {
    const fn is_ready(self) -> bool {
        matches!(self, Self::Ready)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum CloseState {
    #[default]
    Open,
    Requested,
}

impl CloseState {
    const fn is_requested(self) -> bool {
        matches!(self, Self::Requested)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum PanelState {
    #[default]
    Closed,
    Open,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum FinderSearchStatus {
    #[default]
    Idle,
    Searching,
    Invalid(&'static str),
    Ready,
    Failed,
}

impl PanelState {
    const fn is_open(self) -> bool {
        matches!(self, Self::Open)
    }
}

impl MainView {
    pub fn new(
        send_message: SendMessage,
        regenerate_message: RegenerateMessage,
        history: ConversationHistory,
        services: MainServices,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let sidebar = Self::new_sidebar(services.projects.clone(), window, cx);
        let tabs = tabs::Tabs::new(
            services.command_catalog,
            services.repository,
            services.instruction_store,
        );
        let tab = tabs.create(
            services.projects.clone(),
            services.agent.as_ref(),
            window,
            cx,
        );
        let finder_input = cx.new(|cx| InputState::new(window, cx).placeholder("Search…"));
        let focus_handle = cx.focus_handle();
        let subscriptions = Self::subscribe_to_window(&sidebar, &finder_input, window, cx);

        let mut main = Self {
            tab_subscriptions: Self::subscribe_to_tab(&tab, window, cx),
            sidebar,
            tab,
            tabs,
            feedback: feedback::PromptFeedback::default(),
            send_message,
            agent: services.agent,
            regenerate_message,
            authenticator: services.authenticator,
            model_catalog: services.model_catalog,
            models: Vec::new(),
            model_catalog_state: ModelCatalogState::NotLoaded,
            chat_fallback_key: None,
            work_fallback_key: None,
            history,
            response_runs: runs::ResponseRunCoordinator::default(),
            projects: services.projects,
            sidebar_picker: None,
            work_runtime: services.work_runtime,
            storage_ready: StorageState::Loading,
            history_error: None,
            operation: history::Operation::Idle,
            operation_task: None,
            history_task: None,
            load_task: None,
            page_task: None,
            title_tasks: HashMap::new(),
            load_generation: 0,
            loading_conversation: None,
            deferred_navigation: None,
            close_requested: CloseState::Open,
            pending_deletion: None,
            export: None,
            prompt_store: services.prompt_store,
            library: None,
            commits: None,
            worktrees: None,
            task_store: services.task_store,
            coding_agents: coding_agents::Desk::default(),
            configuration: None,
            dock: dock::Dock::new(cx),
            project_tasks: None,
            board_projects: std::collections::HashSet::new(),
            task_queue_windows: Vec::new(),
            note_store: services.note_store,
            notes: None,
            activity: None,
            comparison: None,
            temporary: None,
            review_inbox: None,
            recent_decisions: std::collections::VecDeque::new(),
            account_state: AccountState::Restoring,
            finder_open: PanelState::Closed,
            finder_scope: finder::FinderScope::Chats,
            finder_filter: magenta_core::HistoryFilter::default(),
            finder_saved: finder::SavedSearches::new(services.saved_search_store),
            finder_code: None,
            finder_files: None,
            finder_scroll: gpui_kit::ScrollHandle::new(),
            finder_input,
            finder_focus_handle: cx.focus_handle(),
            finder_return_focus: None,
            finder_matches: finder::Matches::default(),
            finder_selected: 0,
            finder_results: Vec::new(),
            finder_search_status: FinderSearchStatus::Idle,
            finder_search_generation: 0,
            finder_search_task: None,
            thread_find: thread_find::ThreadFind::new(window, cx),
            focus_handle,
            account_task: None,
            model_task: None,
            settings_store: services.settings_store,
            settings_load_task: None,
            setup_checks_expanded: false,
            setup_save_task: None,
            setup_error: None,
            settings_window: None,
            settings_view: None,
            settings_subscription: None,
            subscriptions,
        };
        main.initialize_window(window, cx);
        main
    }

    fn initialize_window(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.focus_conversation_input(window, cx);
        shortcuts::bind(cx);
        self.subscriptions
            .push(self.thread_find.subscribe(window, cx));
        self.load_history(window, cx);
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |main, cx| main.request_close(window, cx))
                .unwrap_or(true)
        });
        self.subscriptions
            .push(cx.on_app_quit(Self::prepare_shutdown));
        self.restore_account(window, cx);
        self.load_settings(window, cx);
    }

    fn subscribe_to_window(
        sidebar: &Entity<SidebarView>,
        finder_input: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.observe_window_activation(window, |main, window, cx| {
                if window.is_window_active() {
                    main.refresh_task_board(window, cx);
                    if let Some(bench) = &main.tab.workbench {
                        bench.update(cx, AgentWorkbench::resume_project_status);
                    }
                }
            }),
            cx.observe(sidebar, |main, _, cx| {
                main.sync_project_name(cx);
                cx.notify();
            }),
            cx.subscribe_in(sidebar, window, |main, _, event, window, cx| {
                main.on_sidebar_event(event, window, cx);
            }),
            cx.subscribe_in(
                finder_input,
                window,
                |main, _, event: &InputEvent, window, cx| {
                    if matches!(event, InputEvent::Change) {
                        main.finder_selected = 0;
                        main.schedule_finder_search(window, cx);
                    }
                },
            ),
        ]
    }

    fn subscribe_to_tab(
        tab: &ConversationTab,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Vec<Subscription> {
        let composer = &tab.composer;
        let mut draft_visible = composer.read(cx).has_draft(cx);
        let mut subscriptions = vec![
            cx.observe_in(composer, window, move |main, composer, window, cx| {
                main.sync_prompt_feedback(window, cx);
                if main.tab.composer == composer {
                    let open = composer.read(cx).model_menu_open();
                    if main.tab.conversation.read(cx).model_menu.is_open() != open {
                        main.tab.conversation.update(cx, |chat, cx| {
                            use crate::components::conversation::ModelMenu;
                            chat.model_menu = if open {
                                ModelMenu::Open
                            } else {
                                ModelMenu::Closed
                            };
                            cx.notify();
                        });
                    }
                    main.sync_project_picker(cx);
                }
                let has_draft = composer.read(cx).has_draft(cx);
                if main.tab.id.is_none() || has_draft != draft_visible {
                    cx.notify();
                }
                draft_visible = has_draft;
            }),
            cx.subscribe_in(
                composer,
                window,
                |main, _, event: &PromptComposerEvent, window, cx| match event {
                    PromptComposerEvent::ExplainError(error) => {
                        main.update_prompt_notice(Some(*error), window, cx);
                    }
                    PromptComposerEvent::Submit(request) => {
                        if main.has_dialog() || main.finder_open.is_open() {
                            return;
                        }
                        if let Some(target) = request.retry_target {
                            main.retry_response(
                                target,
                                Some(request.generation.clone()),
                                window,
                                cx,
                            );
                        } else {
                            main.submit(request, window, cx);
                        }
                    }
                    PromptComposerEvent::CompareModels => {
                        cx.defer_in(window, |main, window, cx| {
                            let text = main.tab.composer.read(cx).prompt_text(cx);
                            main.open_comparison(text, window, cx);
                        });
                    }
                    PromptComposerEvent::OpenPromptLibrary => {
                        cx.defer_in(window, |main, window, cx| {
                            main.open_prompt_library(None, window, cx);
                        });
                    }
                    PromptComposerEvent::Cancel => main.stop_active_run(window, cx),
                    PromptComposerEvent::WorkspaceChanged(root) => {
                        main.change_project(root.clone(), window, cx);
                    }
                    PromptComposerEvent::OpenWorkspacePanel(panel) => {
                        let section = match panel {
                            PromptWorkspacePanel::Files => WorkbenchSection::Files,
                            PromptWorkspacePanel::Changes => WorkbenchSection::Changes,
                        };

                        main.open_workspace_section(section, window, cx);
                    }
                },
            ),
            Self::subscribe_to_conversation(&tab.conversation, window, cx),
        ];
        if let Some(workbench) = &tab.workbench {
            subscriptions.push(Self::subscribe_to_workbench(workbench, window, cx));
            subscriptions.push(cx.observe(workbench, |main, bench, cx| {
                main.sync_project_git(&bench, cx);
            }));
        }
        subscriptions
    }

    fn subscribe_to_workbench(
        workbench: &Entity<AgentWorkbench>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> Subscription {
        cx.subscribe_in(
            workbench,
            window,
            |main, workbench, event: &AgentWorkbenchEvent, window, cx| match event {
                AgentWorkbenchEvent::LayoutChanged => cx.notify(),
                AgentWorkbenchEvent::Closed => {
                    main.tab.workbench_open = false;
                    if let Some(workbench) = &main.tab.workbench {
                        workbench.update(cx, |workbench, _| {
                            workbench.restore_split();
                            workbench.suspend();
                        });
                    }
                    main.focus_conversation_input(window, cx);
                    cx.notify();
                }
                AgentWorkbenchEvent::DiscussChange { root, passage } => {
                    if main.tab.workbench_open
                        && main.tab.composer.read(cx).workspace_root().as_ref() == Some(root)
                    {
                        main.ask_on_side(passage, window, cx);
                    }
                }
                AgentWorkbenchEvent::PrepareDraft { root, prompt } => {
                    main.prepare_workbench_draft(workbench, root, prompt, window, cx);
                }
                AgentWorkbenchEvent::ProjectTasks(root) => {
                    if main.tab.workbench_open
                        && main.tab.composer.read(cx).workspace_root().as_ref() == Some(root)
                    {
                        main.open_project_tasks(window, cx);
                    }
                }
                AgentWorkbenchEvent::ProjectCommits { root, path } => {
                    if main.tab.workbench_open
                        && main.tab.composer.read(cx).workspace_root().as_ref() == Some(root)
                    {
                        main.open_project_commits(path.clone(), window, cx);
                    }
                }
                AgentWorkbenchEvent::SearchProject { root, selection } => {
                    if main.tab.workbench_open
                        && main.tab.composer.read(cx).workspace_root().as_ref() == Some(root)
                    {
                        main.open_project_search(selection.clone(), window, cx);
                    }
                }
                AgentWorkbenchEvent::AttachExcerpt(excerpt) => {
                    if main.can_write(cx)
                        && !main.has_dialog()
                        && !main.finder_open.is_open()
                        && let Some(catalog) = main.projects.clone()
                    {
                        let added = main.tab.composer.update(cx, |composer, cx| {
                            composer.attach_project_excerpt(catalog, excerpt.clone(), cx)
                        });
                        if added && main.reveal_chat(window, cx) {
                            main.focus_conversation_input(window, cx);
                        }
                    }
                }
            },
        )
    }

    fn focus_conversation_input(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        // A history load can finish after Configuration has taken focus.
        if self.configuration.is_some() {
            return;
        }
        if self.coding_agents.visible() {
            self.coding_agents.focus(window, cx);
        } else if self.tab.conversation.read(cx).is_viewing_older_messages() {
            self.focus_handle.focus(window, cx);
        } else {
            self.tab
                .composer
                .update(cx, |composer, cx| composer.focus(window, cx));
        }
    }

    fn quote_reply(&self, text: &str, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.can_write(cx) && self.can_open_dialog(cx) {
            self.tab
                .composer
                .update(cx, |composer, cx| composer.append_quote(text, window, cx));
        }
    }

    fn subscribe_to_conversation(
        conversation: &Entity<ConversationView>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> Subscription {
        cx.subscribe_in(
            conversation,
            window,
            |main, source, event: &ConversationViewEvent, window, cx| match event {
                ConversationViewEvent::GenerationStarted => {
                    main.tab
                        .composer
                        .update(cx, |composer, cx| composer.set_generating(true, cx));
                }
                ConversationViewEvent::GenerationFinished(message) => {
                    main.save_response(message.clone(), window, cx);
                }
                ConversationViewEvent::StopGeneration(message_id) => {
                    main.stop_run(*message_id, window, cx);
                }
                ConversationViewEvent::AgentApproval(message_id, request_id, decision) => {
                    main.decide_agent_approval(*message_id, request_id, *decision, cx);
                }
                ConversationViewEvent::OpenAgentQuestion(message_id) => {
                    main.open_agent_question_from_conversation(*message_id, window, cx);
                }
                ConversationViewEvent::ResolveWorkspaceReview(message_id, action) => {
                    main.resolve_workspace_review(*message_id, *action, window, cx);
                }
                ConversationViewEvent::RevealChange(id, path, line) => {
                    main.reveal_change(*id, path, *line, window, cx);
                }
                ConversationViewEvent::PreviewWorkspaceChange(message_id, path) => {
                    main.preview_workspace_change(*message_id, path.clone(), window, cx);
                }
                ConversationViewEvent::AskOnSide(text) => main.ask_on_side(text, window, cx),
                ConversationViewEvent::QuoteReply(text) => main.quote_reply(text, window, cx),
                ConversationViewEvent::CompareModels(text) => {
                    main.open_comparison(text.clone(), window, cx);
                }
                ConversationViewEvent::SetBookmark(id, message, marked) => {
                    main.set_message_bookmark(*id, *message, *marked, window, cx);
                }
                ConversationViewEvent::Branch(id, through) => {
                    main.branch(*id, *through, window, cx);
                }
                ConversationViewEvent::EditBranch(id, question) => {
                    main.edit_branch(*id, *question, window, cx);
                }
                ConversationViewEvent::CreateNote(source) => {
                    main.open_notes(Some(source.clone()), window, cx);
                }
                ConversationViewEvent::SavePrompt(prompt) => {
                    main.open_prompt_library(Some(prompt.clone()), window, cx);
                }
                ConversationViewEvent::ReusePrompt(prompt) => {
                    let action = history::Navigation::ReusePrompt(prompt.clone());
                    main.start_navigation(action, window, cx);
                }
                ConversationViewEvent::JumpToPrompt(id) => {
                    main.jump_to_prompt(source, *id, window, cx);
                }
                ConversationViewEvent::JumpWithinPage => {
                    main.finish_find_for_jump(source, window, cx);
                }
                ConversationViewEvent::LoadEarlier => main.load_earlier(window, cx),
                ConversationViewEvent::LoadNewer => main.load_newer(window, cx),
                ConversationViewEvent::ReturnToLatest => {
                    if let Some(id) = main.tab.id {
                        main.start_navigation(history::Navigation::Latest(id), window, cx);
                    }
                }
                ConversationViewEvent::Regenerate(message_id) => {
                    main.regenerate(*message_id, window, cx);
                }
                ConversationViewEvent::Retry(message_id) => {
                    main.retry_response(*message_id, None, window, cx);
                }
                ConversationViewEvent::PrepareContinue(message_id) => {
                    main.prepare_continuation(*message_id, window, cx);
                }
                ConversationViewEvent::ChooseModelForRetry(message_id) => {
                    if !main.replay_project_matches(cx) {
                        return;
                    }
                    main.tab.composer.update(cx, |composer, cx| {
                        composer.prepare_model_retry(*message_id, window, cx);
                    });
                }
                ConversationViewEvent::FocusComposer => {
                    main.focus_conversation_input(window, cx);
                }
                ConversationViewEvent::OpenProviderSettings => main.open_settings(window, cx),
                ConversationViewEvent::WorkspaceChange(change) => {
                    if let Some(id) = main.tab.id {
                        main.show_workspace_change(id, change.clone(), window, cx);
                    }
                }
                ConversationViewEvent::WorkspaceInvalidated => {
                    if let Some(id) = main.tab.id {
                        main.invalidate_workspace(id, window, cx);
                    }
                }
            },
        )
    }
}
