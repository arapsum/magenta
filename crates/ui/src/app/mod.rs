mod account;
mod compare;
mod deletion;
mod export;
mod finder;
mod generation;
mod history;
mod notes;
mod projects;
mod prompts;
mod render;
mod review_inbox;
mod runs;
mod settings_window;
pub mod setup;
mod tabs;
#[cfg(test)]
#[path = "../../test/app/mod.rs"]
mod tests;
mod thread_find;
mod transient;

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
pub use self::settings_window::set_diagnostic_locations;
use self::settings_window::{SettingsDestination, SettingsWindow, SettingsWindowEvent};
use self::tabs::ConversationTab;
use crate::components::{
    agent_workbench::{AgentWorkbench, AgentWorkbenchEvent, WorkbenchSection},
    conversation::{ConversationView, ConversationViewEvent},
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
    work_runtime: WorkRuntimeReadiness,
    storage_ready: StorageState,
    history_error: Option<crate::ErrorPresentation>,
    operation: history::Operation,
    operation_task: Option<Task<()>>,
    history_task: Option<Task<()>>,
    load_task: Option<Task<()>>,
    page_task: Option<Task<()>>,
    title_tasks: HashMap<ConversationId, Task<()>>,
    load_generation: u64,
    loading_conversation: Option<ConversationId>,
    deferred_navigation: Option<history::Navigation>,
    close_requested: CloseState,
    pending_deletion: Option<PendingDeletion>,
    export: Option<export::ExportDialog>,
    prompt_store: Arc<dyn magenta_core::PromptStore>,
    library: Option<prompts::OpenLibrary>,
    note_store: Arc<dyn magenta_core::NoteStore>,
    notes: Option<notes::Notes>,
    comparison: Option<compare::Comparison>,
    review_inbox: Option<review_inbox::ReviewInbox>,
    account_state: AccountState,
    finder_open: PanelState,
    finder_scope: finder::FinderScope,
    finder_scroll: gpui_kit::ScrollHandle,
    finder_input: Entity<InputState>,
    finder_focus_handle: FocusHandle,
    finder_return_focus: Option<FocusHandle>,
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
    pub prompt_store: Arc<dyn magenta_core::PromptStore>,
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

fn bind_main_keys(cx: &mut Context<'_, MainView>) {
    tabs::bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new(OPEN_FINDER_KEY, OpenConversationFinder, None),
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
            "enter",
            finder::FinderAction::Confirm,
            Some("ConversationFinder"),
        ),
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
    review_inbox::bind_keys(cx);
    compare::bind_keys(cx);
    thread_find::bind_keys(cx);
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
    Ready,
    Failed,
}

impl PanelState {
    const fn is_open(self) -> bool {
        matches!(self, Self::Open)
    }
}

impl MainView {
    /// The finder can switch scopes in place. Other dialogs need exclusive focus.
    const fn has_dialog(&self) -> bool {
        self.review_inbox.is_some()
            || self.notes.is_some()
            || self.library.is_some()
            || self.comparison.is_some()
            || self.export.is_some()
            || self.pending_deletion.is_some()
    }

    fn can_open_dialog(&self, cx: &gpui_kit::App) -> bool {
        !self.has_dialog()
            && !self.finder_open.is_open()
            && !self.close_requested.is_requested()
            && !self.sidebar.read(cx).rename_is_open()
            && !self.tab.conversation.read(cx).attachment_preview_is_open()
    }

    pub fn new(
        send_message: SendMessage,
        regenerate_message: RegenerateMessage,
        history: ConversationHistory,
        services: MainServices,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let sidebar = cx.new(|cx| SidebarView::new(window, cx));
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
        let thread_find = thread_find::ThreadFind::new(window, cx);
        let finder_focus_handle = cx.focus_handle();
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        bind_main_keys(cx);
        let mut subscriptions = Self::subscribe_to_window(&sidebar, &finder_input, window, cx);
        subscriptions.push(thread_find.subscribe(window, cx));
        let tab_subscriptions = Self::subscribe_to_tab(&tab, window, cx);
        let mut main = Self {
            sidebar,
            tab,
            tabs,
            tab_subscriptions,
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
            note_store: services.note_store,
            notes: None,
            comparison: None,
            review_inbox: None,
            account_state: AccountState::Restoring,
            finder_open: PanelState::Closed,
            finder_scope: finder::FinderScope::Chats,
            finder_scroll: gpui_kit::ScrollHandle::new(),
            finder_input,
            finder_focus_handle,
            finder_return_focus: None,
            finder_selected: 0,
            finder_results: Vec::new(),
            finder_search_status: FinderSearchStatus::Idle,
            finder_search_generation: 0,
            finder_search_task: None,
            thread_find,
            focus_handle,
            account_task: None,
            model_task: None,
            settings_store: services.settings_store,
            settings_load_task: None,
            setup_save_task: None,
            setup_error: None,
            settings_window: None,
            settings_view: None,
            settings_subscription: None,
            subscriptions,
        };
        main.load_history(window, cx);
        let weak = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            weak.update(cx, |main, cx| main.request_close(window, cx))
                .unwrap_or(true)
        });
        main.subscriptions
            .push(cx.on_app_quit(Self::prepare_shutdown));
        main.restore_account(window, cx);
        main.load_settings(window, cx);
        main
    }

    fn subscribe_to_window(
        sidebar: &Entity<SidebarView>,
        finder_input: &Entity<InputState>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> Vec<Subscription> {
        vec![
            cx.observe(sidebar, |_, _, cx| cx.notify()),
            cx.subscribe_in(
                sidebar,
                window,
                |main, _, event: &SidebarEvent, window, cx| match event {
                    SidebarEvent::NewChat => {
                        tracing::info!(operation = "sidebar.new_chat", "started a new chat");
                        main.navigate(None, window, cx);
                        main.tab
                            .composer
                            .update(cx, |composer, cx| composer.focus(window, cx));
                    }
                    SidebarEvent::OpenConversation(id) => {
                        tracing::info!(
                            conversation_id = id.0,
                            operation = "sidebar.open_conversation",
                            "selected a conversation"
                        );
                        main.navigate(Some(*id), window, cx);
                    }
                    SidebarEvent::RenameConversation(id, title) => {
                        main.rename_conversation(*id, title.clone(), window, cx);
                    }
                    SidebarEvent::SetPinned(id, pinned) => {
                        main.set_pinned(*id, *pinned, window, cx);
                    }
                    SidebarEvent::SetArchived(id, archived) => {
                        main.set_conversation_archived(*id, *archived, window, cx);
                    }
                    SidebarEvent::ExportConversation(id) => {
                        let id = *id;
                        cx.defer_in(window, move |main, window, cx| {
                            main.open_export(id, window, cx);
                        });
                    }
                    SidebarEvent::DeleteConversation(id) => {
                        main.confirm_delete_conversation(*id, window, cx);
                    }
                    SidebarEvent::RetryHistory => main.load_history(window, cx),
                    SidebarEvent::OpenReviewInbox => main.open_review_inbox(window, cx),
                    SidebarEvent::AddProject => main.choose_project(window, cx),
                    SidebarEvent::ActivateProject(project) => {
                        main.activate_project(project.clone(), window, cx);
                    }
                    SidebarEvent::ForgetProject(root) => {
                        main.forget_project(root.clone(), window, cx);
                    }
                    SidebarEvent::OpenSettings => {
                        tracing::info!(operation = "sidebar.open_settings", "settings requested");
                        main.open_settings(window, cx);
                    }
                    SidebarEvent::OpenSetup => {
                        tracing::info!(operation = "sidebar.open_setup", "setup requested");
                        main.open_setup(window, cx);
                    }
                    SidebarEvent::Account(action) => main.run_account_action(*action, window, cx),
                    SidebarEvent::ToggleTheme => {
                        if let Err(error) = crate::theme::toggle(cx) {
                            tracing::error!(?error, "could not toggle the application theme");
                        }
                        cx.notify();
                    }
                },
            ),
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
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) -> Vec<Subscription> {
        let composer = &tab.composer;
        let mut subscriptions = vec![
            cx.observe(composer, |main, _, cx| {
                if main.tab.id.is_none() {
                    cx.notify();
                }
            }),
            cx.subscribe_in(
                composer,
                window,
                |main, _, event: &PromptComposerEvent, window, cx| match event {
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

                        if let Some(workbench) = &main.tab.workbench {
                            main.tab.workbench_open = true;
                            workbench.update(cx, |workbench, cx| {
                                workbench.show_section(section, window, cx);
                                workbench.prepare_to_show(window, cx);
                            });
                            cx.notify();
                        }
                    }
                },
            ),
            Self::subscribe_to_conversation(&tab.conversation, window, cx),
        ];
        if let Some(workbench) = &tab.workbench {
            subscriptions.push(cx.subscribe_in(
                workbench,
                window,
                |main, _, event: &AgentWorkbenchEvent, window, cx| match event {
                    AgentWorkbenchEvent::Closed => {
                        main.tab.workbench_open = false;
                        if let Some(workbench) = &main.tab.workbench {
                            workbench.update(cx, |workbench, _| workbench.suspend());
                        }
                        main.focus_conversation_input(window, cx);
                        cx.notify();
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
                            if added && window.viewport_size().width < px(920.) {
                                main.tab.workbench_open = false;
                                if let Some(workbench) = &main.tab.workbench {
                                    workbench.update(cx, |workbench, _| workbench.suspend());
                                }
                                main.focus_conversation_input(window, cx);
                                cx.notify();
                            }
                        }
                    }
                },
            ));
        }
        subscriptions
    }

    fn focus_conversation_input(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.tab.conversation.read(cx).is_viewing_older_messages() {
            self.focus_handle.focus(window, cx);
        } else {
            self.tab
                .composer
                .update(cx, |composer, cx| composer.focus(window, cx));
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
            |main, _, event: &ConversationViewEvent, window, cx| match event {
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
                ConversationViewEvent::ResolveWorkspaceReview(message_id, action) => {
                    main.resolve_workspace_review(*message_id, *action, window, cx);
                }
                ConversationViewEvent::PreviewWorkspaceChange(message_id, path) => {
                    main.preview_workspace_change(*message_id, path.clone(), window, cx);
                }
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
                    main.start_navigation(
                        history::Navigation::ReusePrompt(prompt.clone()),
                        window,
                        cx,
                    );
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
                    main.tab
                        .composer
                        .update(cx, |composer, cx| composer.focus(window, cx));
                }
                ConversationViewEvent::OpenProviderSettings => main.open_settings(window, cx),
                ConversationViewEvent::WorkspaceChange(change) => {
                    if let Some(workbench) = &main.tab.workbench {
                        main.tab.workbench_open = true;
                        workbench.update(cx, |workbench, cx| {
                            workbench.prepare_to_show(window, cx);
                            workbench.show_change(change.clone(), window, cx);
                        });
                        cx.notify();
                    }
                }
                ConversationViewEvent::WorkspaceInvalidated => {
                    if let Some(workbench) = &main.tab.workbench {
                        let visible = main.tab.workbench_open;
                        workbench.update(cx, |workbench, cx| {
                            workbench.mark_workspace_invalidated(visible, window, cx);
                        });
                    }
                }
            },
        )
    }
}
