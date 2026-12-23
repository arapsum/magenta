use parking_lot::Mutex;
use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
};

use gpui_kit::component::Root;
use gpui_kit::{AppContext as _, Entity, TestAppContext, WindowHandle, px, size};

mod account;
mod behavior;
mod bookmarks;
mod branch;
mod code_search;
mod commits;
mod compare;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod design_preview;
mod discuss_change;
mod export;
mod finder;
mod history_search;
mod notes;
mod polish;
mod projects;
mod prompts;
mod questions;
mod quick_open;
mod reuse_prompt;
mod review_inbox;
mod split;
mod tabs;
mod temporary;
mod thread_organization;
mod unread;
mod workspace_review;
mod worktrees;
use magenta_application::{ConversationHistory, ProjectCatalog, RegenerateMessage, SendMessage};
use magenta_core::*;

use super::{
    BubblewrapCapability, MainServices, MainView, OpenConversationFinder, PanelState, StorageState,
    WorkRuntimeReadiness, history::Operation,
};

type EditBranchResult = StorageFuture<(Option<ConversationPage>, String)>;

#[derive(Default)]
struct TestPorts {
    fail_initialize: AtomicBool,
    fail_save: AtomicBool,
    fail_models: AtomicBool,
    model_auth_expired: AtomicBool,
    keyring_locked: AtomicBool,
    login_requests: AtomicUsize,
    fail_settings_save: AtomicBool,
    prompts: Mutex<Vec<PromptTemplate>>,
    notes: Mutex<Vec<WorkingNote>>,
    fail_prompt_load: AtomicBool,
    fail_prompt_save: AtomicBool,
    summaries: Mutex<Vec<ConversationSummary>>,
    archived: Mutex<Vec<ConversationSummary>>,
    thread_searches: Mutex<Vec<(ConversationId, String)>>,
    thread_matches: Mutex<Vec<ConversationMatch>>,
    bookmarks: Mutex<Vec<(ConversationId, MessageId)>>,
    projects: Mutex<Vec<Project>>,
    checkout_branch: Mutex<Option<String>>,
    project_roots: Mutex<VecDeque<WorkspaceFuture<std::path::PathBuf>>>,
    project_paths: Mutex<VecDeque<WorkspaceFuture<WorkspaceFiles>>>,
    code_searches: Mutex<Vec<(std::path::PathBuf, ProjectSearchQuery)>>,
    code_results: Mutex<VecDeque<WorkspaceFuture<ProjectSearchResults>>>,
    opened_files: Mutex<Vec<String>>,
    file_content: Mutex<Option<String>>,
    saved_queries: Mutex<Vec<String>>,
    history_queries: Mutex<Vec<(String, HistoryFilter)>>,
    search_results: Mutex<Option<Vec<ConversationSearchResult>>>,
    loads: Mutex<VecDeque<StorageFuture<ConversationPage>>>,
    earlier_pages: Mutex<VecDeque<StorageFuture<MessagePage>>>,
    later_pages: Mutex<VecDeque<StorageFuture<MessagePage>>>,
    transcripts: Mutex<std::collections::HashMap<ConversationId, ConversationTranscript>>,
    prepared_turn: Mutex<Option<PreparedTurn>>,
    review_targets: Mutex<Vec<(Conversation, StoredMessage)>>,
    around_loads: Mutex<Vec<(ConversationId, MessageSequence)>>,
    branches: Mutex<Vec<(ConversationId, MessageId)>>,
    branch_result: Mutex<Option<ConversationPage>>,
    edit_branches: Mutex<Vec<(ConversationId, MessageId)>>,
    edit_branch_result: Mutex<Option<EditBranchResult>>,
    origins: Mutex<std::collections::HashMap<ConversationId, BranchOrigin>>,
    saves: Mutex<Vec<Message>>,
    deleted: Mutex<Vec<ConversationId>>,
    requests: AtomicUsize,
    captured: Mutex<Vec<GenerationRequest>>,
    streams: Mutex<VecDeque<GenerationStream>>,
    account: Mutex<Option<ProviderAccount>>,
    models: Mutex<Vec<ModelDescriptor>>,
    settings: Mutex<AppSettings>,
    saved_settings: Mutex<Vec<AppSettings>>,
}

fn failure<T: Send + 'static>() -> StorageFuture<T> {
    Box::pin(async {
        Err(StorageError::new(
            StorageErrorKind::Unavailable,
            std::io::Error::other("test failure"),
        ))
    })
}

impl PromptStore for TestPorts {
    fn load(&self) -> Result<Vec<PromptTemplate>, PromptStoreError> {
        if self.fail_prompt_load.load(Ordering::SeqCst) {
            return Err(PromptStoreError::Read);
        }
        Ok(self.prompts.lock().clone())
    }

    fn save(
        &self,
        expected: &[PromptTemplate],
        templates: &[PromptTemplate],
    ) -> Result<(), PromptStoreError> {
        if self.fail_prompt_save.load(Ordering::SeqCst) {
            return Err(PromptStoreError::Write);
        }
        let mut current = self.prompts.lock();
        if current.as_slice() != expected {
            return Err(PromptStoreError::Conflict);
        }
        *current = templates.to_vec();
        drop(current);
        Ok(())
    }
}

impl ConversationStore for TestPorts {
    fn initialize(&self) -> StorageFuture<()> {
        if self.fail_initialize.load(Ordering::SeqCst) {
            failure()
        } else {
            Box::pin(async { Ok(()) })
        }
    }
    fn summaries(&self) -> StorageFuture<Vec<ConversationSummary>> {
        let summaries = self.summaries.lock().clone();
        Box::pin(async move { Ok(summaries) })
    }
    fn archived_summaries(&self) -> StorageFuture<Vec<ConversationSummary>> {
        let summaries = self.archived.lock().clone();
        Box::pin(async move { Ok(summaries) })
    }
    fn set_archived(&self, id: ConversationId, archived: bool) -> StorageFuture<()> {
        let mut active = self.summaries.lock();
        let mut hidden = self.archived.lock();
        let (source, destination) = if archived {
            (&mut *active, &mut *hidden)
        } else {
            (&mut *hidden, &mut *active)
        };
        if let Some(index) = source.iter().position(|summary| summary.id == id) {
            destination.push(source.remove(index));
        }
        Box::pin(async { Ok(()) })
    }
    fn bookmarked_messages(&self, id: ConversationId) -> StorageFuture<Vec<MessageId>> {
        let messages = self
            .bookmarks
            .lock()
            .iter()
            .filter_map(|(owner, msg)| (*owner == id).then_some(*msg))
            .collect();
        Box::pin(async move { Ok(messages) })
    }

    fn set_bookmarked(
        &self,
        id: ConversationId,
        message: MessageId,
        marked: bool,
    ) -> StorageFuture<()> {
        if self.fail_save.load(Ordering::SeqCst) {
            return failure();
        }
        let mut bookmarks = self.bookmarks.lock();
        bookmarks.retain(|entry| *entry != (id, message));
        if marked {
            bookmarks.push((id, message));
        }
        drop(bookmarks);
        Box::pin(async { Ok(()) })
    }

    fn bookmarks(
        &self,
        query: String,
        limit: usize,
    ) -> StorageFuture<Vec<ConversationSearchResult>> {
        let hits = self
            .bookmarks
            .lock()
            .iter()
            .rev()
            .filter(|(_, msg)| msg.0.to_string().contains(&query))
            .take(limit)
            .map(|&(id, message)| ConversationSearchResult {
                conversation_id: id,
                message_id: Some(message),
                message_sequence: Some(MessageSequence(message.0.cast_signed())),
                title: "Bookmarked thread".into(),
                title_highlights: Vec::new(),
                snippet: format!("Question or answer {}", message.0),
                snippet_highlights: Vec::new(),
                updated_at: Timestamp(0),
            })
            .collect();
        Box::pin(async move { Ok(hits) })
    }

    fn find_in_conversation(
        &self,
        id: ConversationId,
        query: String,
    ) -> StorageFuture<Vec<ConversationMatch>> {
        self.thread_searches.lock().push((id, query));
        let hits = self.thread_matches.lock().clone();
        Box::pin(async move { Ok(hits) })
    }
    fn workspace_review_target(
        &self,
        conversation: ConversationId,
        message: MessageId,
    ) -> StorageFuture<Option<(Conversation, StoredMessage)>> {
        let target = self
            .review_targets
            .lock()
            .iter()
            .find(|(thread, assistant)| {
                thread.id == conversation && assistant.message.id == message
            })
            .cloned();
        Box::pin(async move { Ok(target) })
    }
    fn search_filtered(
        &self,
        query: String,
        filter: HistoryFilter,
        limit: usize,
    ) -> StorageFuture<Vec<ConversationSearchResult>> {
        self.history_queries.lock().push((query.clone(), filter));
        self.search(query, limit)
    }

    fn search(&self, query: String, limit: usize) -> StorageFuture<Vec<ConversationSearchResult>> {
        let cached_results = self.search_results.lock().clone();
        if let Some(results) = cached_results {
            return Box::pin(async move { Ok(results) });
        }
        let query = query.to_lowercase();
        let results = self
            .summaries
            .lock()
            .iter()
            .filter(|summary| {
                summary.title.to_lowercase().contains(&query)
                    || summary.preview.to_lowercase().contains(&query)
            })
            .take(limit)
            .map(|summary| ConversationSearchResult {
                conversation_id: summary.id,
                message_id: None,
                message_sequence: None,
                title: summary.title.clone(),
                title_highlights: Vec::new(),
                snippet: summary.preview.clone(),
                snippet_highlights: Vec::new(),
                updated_at: summary.updated_at,
            })
            .collect();
        Box::pin(async move { Ok(results) })
    }
    fn branch(&self, id: ConversationId, through: MessageId) -> StorageFuture<ConversationPage> {
        self.branches.lock().push((id, through));
        let Some(page) = self.branch_result.lock().take() else {
            return failure();
        };
        Box::pin(async move { Ok(page) })
    }
    fn edit_branch(&self, id: ConversationId, question: MessageId) -> EditBranchResult {
        self.edit_branches.lock().push((id, question));
        self.edit_branch_result
            .lock()
            .take()
            .unwrap_or_else(failure)
    }
    fn branch_origin(&self, id: ConversationId) -> StorageFuture<Option<BranchOrigin>> {
        let origin = self.origins.lock().get(&id).cloned();
        Box::pin(async move { Ok(origin) })
    }
    fn transcript(&self, id: ConversationId) -> StorageFuture<ConversationTranscript> {
        let Some(transcript) = self.transcripts.lock().get(&id).cloned() else {
            return failure();
        };
        Box::pin(async move { Ok(transcript) })
    }
    fn load(&self, _: ConversationId) -> StorageFuture<ConversationPage> {
        self.loads.lock().pop_front().unwrap_or_else(failure)
    }
    fn load_around(
        &self,
        id: ConversationId,
        sequence: MessageSequence,
    ) -> StorageFuture<ConversationPage> {
        self.around_loads.lock().push((id, sequence));
        self.loads.lock().pop_front().unwrap_or_else(failure)
    }
    fn earlier(&self, _: ConversationId, _: MessageSequence) -> StorageFuture<MessagePage> {
        self.earlier_pages
            .lock()
            .pop_front()
            .unwrap_or_else(failure)
    }
    fn later(&self, _: ConversationId, _: MessageSequence) -> StorageFuture<MessagePage> {
        self.later_pages.lock().pop_front().unwrap_or_else(failure)
    }
    fn begin_turn(&self, _: BeginTurn) -> StorageFuture<PreparedTurn> {
        let turn = self.prepared_turn.lock().take();
        match turn {
            Some(turn) => Box::pin(async { Ok(turn) }),
            None => failure(),
        }
    }
    fn begin_regeneration(
        &self,
        _: ConversationId,
        _: MessageId,
        _: u64,
    ) -> StorageFuture<PreparedTurn> {
        failure()
    }
    fn begin_retry(
        &self,
        _: ConversationId,
        _: MessageId,
        _: GenerationConfig,
        _: u64,
    ) -> StorageFuture<PreparedTurn> {
        failure()
    }
    fn finalize(&self, message: Message) -> StorageFuture<()> {
        self.saves.lock().push(message);
        if self.fail_save.load(Ordering::SeqCst) {
            failure()
        } else {
            Box::pin(async { Ok(()) })
        }
    }
    fn delete(&self, id: ConversationId) -> StorageFuture<()> {
        self.deleted.lock().push(id);
        self.summaries.lock().retain(|summary| summary.id != id);
        Box::pin(async { Ok(()) })
    }
    fn rename(&self, _: ConversationId, _: String) -> StorageFuture<()> {
        failure()
    }
    fn rename_if_current(&self, _: ConversationId, _: String, _: String) -> StorageFuture<bool> {
        Box::pin(async { Ok(true) })
    }
    fn set_pinned(&self, _: ConversationId, _: bool) -> StorageFuture<()> {
        failure()
    }
    fn upsert_assistant_trace(&self, _: MessageId, _: AssistantTrace) -> StorageFuture<()> {
        failure()
    }
}

impl ChatProvider for TestPorts {
    fn stream(&self, request: GenerationRequest) -> GenerationStream {
        self.requests.fetch_add(1, Ordering::SeqCst);
        self.captured.lock().push(request);
        self.streams
            .lock()
            .pop_front()
            .unwrap_or_else(|| Box::pin(futures_util::stream::empty()))
    }
}

impl ModelCatalog for TestPorts {
    fn models(&self) -> ModelCatalogFuture {
        if self.model_auth_expired.load(Ordering::SeqCst) {
            return Box::pin(async {
                Err(ProviderError::with_kind(
                    ProviderId::new("openai"),
                    ProviderErrorKind::AuthenticationRequired,
                    std::io::Error::other("expired sign-in"),
                ))
            });
        }
        if self.fail_models.load(Ordering::SeqCst) {
            return Box::pin(async {
                Err(ProviderError::with_kind(
                    ProviderId::new("openai"),
                    ProviderErrorKind::ServiceUnavailable,
                    std::io::Error::other("model catalog test failure"),
                ))
            });
        }
        let models = self.models.lock().clone();
        Box::pin(async move { Ok(models) })
    }
}

fn keyring_failure<T: Send + 'static>() -> AuthenticationFuture<T> {
    Box::pin(async {
        Err(ProviderError::with_kind(
            ProviderId::new("openai"),
            ProviderErrorKind::CredentialStore,
            std::io::Error::other("private diagnostic"),
        ))
    })
}

impl ProviderAuthenticator for TestPorts {
    fn restore(&self) -> AuthenticationFuture<Option<ProviderAccount>> {
        if self.keyring_locked.load(Ordering::SeqCst) {
            return keyring_failure();
        }
        let account = self.account.lock().clone();
        Box::pin(async move { Ok(account) })
    }
    fn begin_login(&self) -> AuthenticationFuture<AuthorizationSession> {
        self.login_requests.fetch_add(1, Ordering::SeqCst);
        Box::pin(std::future::pending())
    }
    fn sign_out(&self) -> AuthenticationFuture<()> {
        if self.keyring_locked.load(Ordering::SeqCst) {
            return keyring_failure();
        }
        self.account.lock().take();
        Box::pin(async { Ok(()) })
    }
}

impl SettingsStore for TestPorts {
    fn load(&self) -> SettingsFuture<AppSettings> {
        let settings = self.settings.lock().clone();
        Box::pin(async move { Ok(settings) })
    }

    fn save(&self, settings: AppSettings) -> SettingsFuture<()> {
        if self.fail_settings_save.load(Ordering::SeqCst) {
            return Box::pin(async {
                Err(SettingsError::new(std::io::Error::other(
                    "settings test failure",
                )))
            });
        }
        *self.settings.lock() = settings.clone();
        self.saved_settings.lock().push(settings);
        Box::pin(async { Ok(()) })
    }

    fn reset(&self) -> SettingsFuture<AppSettings> {
        Box::pin(async { Ok(AppSettings::default()) })
    }

    fn path(&self) -> std::path::PathBuf {
        std::path::PathBuf::from("settings.toml")
    }
}

impl ProjectStore for TestPorts {
    fn projects(&self) -> StorageFuture<Vec<Project>> {
        let projects = self.projects.lock().clone();
        Box::pin(async move { Ok(projects) })
    }

    fn upsert_project(&self, project: Project) -> StorageFuture<()> {
        let mut projects = self.projects.lock();
        projects.retain(|saved| saved.root != project.root);
        projects.push(project);
        drop(projects);
        Box::pin(async { Ok(()) })
    }

    fn remove_project(&self, root: std::path::PathBuf) -> StorageFuture<()> {
        self.projects.lock().retain(|project| project.root != root);
        Box::pin(async { Ok(()) })
    }
}

impl WorkspaceBrowser for TestPorts {
    fn canonicalize_root(&self, root: std::path::PathBuf) -> WorkspaceFuture<std::path::PathBuf> {
        self.project_roots
            .lock()
            .pop_front()
            .unwrap_or_else(|| Box::pin(async move { Ok(root) }))
    }

    fn list_directory(
        &self,
        _: std::path::PathBuf,
        _: String,
    ) -> WorkspaceFuture<Vec<WorkspaceEntry>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn search_project(
        &self,
        root: std::path::PathBuf,
        query: ProjectSearchQuery,
        _: ProjectSearchCancellation,
    ) -> WorkspaceFuture<ProjectSearchResults> {
        self.code_searches.lock().push((root, query));
        self.code_results
            .lock()
            .pop_front()
            .unwrap_or_else(|| Box::pin(async { Ok(ProjectSearchResults::default()) }))
    }

    fn file_paths(&self, _: std::path::PathBuf) -> WorkspaceFuture<WorkspaceFiles> {
        self.project_paths
            .lock()
            .pop_front()
            .unwrap_or_else(|| Box::pin(async { Ok(WorkspaceFiles::default()) }))
    }
    fn read_document(
        &self,
        _: std::path::PathBuf,
        path: String,
    ) -> WorkspaceFuture<WorkspaceDocument> {
        self.opened_files.lock().push(path.clone());
        let content = self.file_content.lock().clone();
        if let Some(content) = content {
            return Box::pin(async move {
                Ok(WorkspaceDocument {
                    path,
                    content,
                    language: "rust".into(),
                })
            });
        }
        Box::pin(async {
            Err(WorkspaceError::new(std::io::Error::other(
                "test document unavailable",
            )))
        })
    }
}

impl RepositoryAccess for TestPorts {
    fn status(&self, _: std::path::PathBuf) -> RepositoryFuture<RepositoryStatus> {
        let branch = self
            .checkout_branch
            .lock()
            .clone()
            .unwrap_or_else(|| "main".to_owned());
        Box::pin(async move {
            Ok(RepositoryStatus {
                branch: Some(branch),
                detached: false,
                unborn: false,
                changes: Vec::new(),
            })
        })
    }

    fn diff(
        &self,
        _: std::path::PathBuf,
        path: String,
        area: RepositoryDiffArea,
    ) -> RepositoryFuture<RepositoryDiff> {
        Box::pin(async move {
            Ok(RepositoryDiff {
                path,
                area,
                unified_diff: String::new(),
                binary: false,
            })
        })
    }

    fn stage(&self, _: std::path::PathBuf, _: Vec<String>) -> RepositoryFuture<()> {
        Box::pin(async { Ok(()) })
    }

    fn unstage(&self, _: std::path::PathBuf, _: Vec<String>) -> RepositoryFuture<()> {
        Box::pin(async { Ok(()) })
    }

    fn commit(&self, _: std::path::PathBuf, summary: String) -> RepositoryFuture<RepositoryCommit> {
        Box::pin(async move {
            Ok(RepositoryCommit {
                oid: "0123456".to_owned(),
                summary,
            })
        })
    }
}

fn page(id: u64) -> ConversationPage {
    ConversationPage {
        conversation: Conversation {
            id: ConversationId(id),
            title: format!("Thread {id}"),
            generation: GenerationConfig::new(
                ProviderId::new("openai"),
                ModelId::new("model"),
                EffortLevel::Medium,
            ),
            mode: ConversationMode::Chat,
            workspace_root: None,
        },
        page: MessagePage {
            messages: Vec::new(),
            older_cursor: None,
            has_older: false,
            newer_cursor: None,
            has_newer: false,
        },
    }
}

fn summary(id: u64, title: &str) -> ConversationSummary {
    ConversationSummary {
        id: ConversationId(id),
        title: title.to_owned(),
        preview: format!("Preview for {title}"),
        pinned: false,
        mode: ConversationMode::Chat,
        workspace_root: None,
        provider: ProviderId::new("openai"),
        created_at: Timestamp(0),
        updated_at: Timestamp(id.cast_signed()),
    }
}

fn model(id: &str) -> ModelDescriptor {
    ModelDescriptor {
        provider: ProviderId::new("openai"),
        id: ModelId::new(id),
        display_name: id.to_owned(),
        description: None,
        priority: 1,
        default_effort: EffortLevel::Medium,
        supported_efforts: vec![EffortLevel::Medium, EffortLevel::High],
        limits: GenerationLimits::default(),
    }
}

type TestWindow = (WindowHandle<Root>, Entity<MainView>);

fn setup(cx: &mut TestAppContext, ports: Arc<TestPorts>) -> TestWindow {
    setup_at(cx, ports, size(px(1000.), px(700.)))
}

fn setup_with_projects(cx: &mut TestAppContext, ports: Arc<TestPorts>) -> TestWindow {
    setup_with_projects_at(cx, ports, size(px(1000.), px(700.)))
}

fn setup_with_projects_at(
    cx: &mut TestAppContext,
    ports: Arc<TestPorts>,
    window_size: gpui_kit::Size<gpui_kit::Pixels>,
) -> TestWindow {
    setup_with_project_agent(cx, ports, window_size, None)
}

fn setup_with_project_agent(
    cx: &mut TestAppContext,
    ports: Arc<TestPorts>,
    window_size: gpui_kit::Size<gpui_kit::Pixels>,
    agent: Option<magenta_application::RunWorkspaceAgent>,
) -> TestWindow {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::settings::init(cx);
    });
    let slot = Rc::new(RefCell::new(None));
    let view_slot = Rc::clone(&slot);
    let window = cx.open_window(window_size, move |window, cx| {
        let project_catalog = ProjectCatalog::new(ports.clone(), ports.clone());
        let view = cx.new(|cx| {
            MainView::new(
                SendMessage::new(ports.clone(), ports.clone()),
                RegenerateMessage::new(ports.clone(), ports.clone()),
                ConversationHistory::new(ports.clone()),
                MainServices {
                    authenticator: ports.clone(),
                    model_catalog: ports.clone(),
                    command_catalog: Arc::new(StaticCommandCatalog::default()),
                    settings_store: ports.clone(),
                    instruction_store: None,
                    saved_search_store: ports.clone(),
                    prompt_store: ports.clone(),
                    note_store: ports.clone(),
                    agent,
                    projects: Some(project_catalog),
                    repository: Some(ports.clone()),
                    work_runtime: WorkRuntimeReadiness::new(BubblewrapCapability::Unavailable),
                },
                window,
                cx,
            )
        });
        view_slot.replace(Some(view.clone()));
        Root::new(view, window, cx)
    });
    let view = slot.borrow().clone().unwrap();
    (window, view)
}

fn setup_at(
    cx: &mut TestAppContext,
    ports: Arc<TestPorts>,
    window_size: gpui_kit::Size<gpui_kit::Pixels>,
) -> TestWindow {
    cx.update(|cx| {
        gpui_kit::init(cx);
        crate::settings::init(cx);
    });
    let slot = Rc::new(RefCell::new(None));
    let view_slot = Rc::clone(&slot);
    let window = cx.open_window(window_size, move |window, cx| {
        let view = cx.new(|cx| {
            MainView::new(
                SendMessage::new(ports.clone(), ports.clone()),
                RegenerateMessage::new(ports.clone(), ports.clone()),
                ConversationHistory::new(ports.clone()),
                MainServices {
                    authenticator: ports.clone(),
                    model_catalog: ports.clone(),
                    command_catalog: Arc::new(StaticCommandCatalog::default()),
                    settings_store: ports.clone(),
                    instruction_store: None,
                    saved_search_store: ports.clone(),
                    prompt_store: ports.clone(),
                    note_store: ports.clone(),
                    agent: None,
                    projects: None,
                    repository: None,
                    work_runtime: WorkRuntimeReadiness::new(BubblewrapCapability::Unavailable),
                },
                window,
                cx,
            )
        });
        view_slot.replace(Some(view.clone()));
        Root::new(view, window, cx)
    });
    let view = slot.borrow().clone().unwrap();
    (window, view)
}
