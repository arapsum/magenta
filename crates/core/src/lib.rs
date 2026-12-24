//! Provider-independent domain values and ports for Magenta.
//!
//! Conversation, generation, agent, workspace, persistence, and settings
//! contracts are shared by the application workflows and concrete adapters.
//! This crate has no GPUI, HTTP, or SQLite dependency. [`select_context`] keeps
//! recent whole turns within a model budget; [`MessageFailure`] carries safe,
//! durable failure details independently of technical error sources.

pub mod activity;
mod agent;
mod auth;
mod command;
mod context;
mod conversation;
pub mod conversation_title;
mod error;
mod generation;
pub mod handoff;
mod identifiers;
mod instructions;
mod landmarks;
mod message;
mod models;
mod notes;
mod project;
mod project_search;
pub mod project_tasks;
mod prompts;
mod provider_commands;
mod repository;
mod saved_searches;
mod settings;
mod storage;
pub mod task_queue;
mod workspace;

pub use agent::{
    AgentApprovalDecision, AgentApprovalRequest, AgentApprovalSubject, AgentContentCache,
    AgentContinuation, AgentDataFuture, AgentMemory, AgentMemoryStore, AgentOwnerQuestion,
    AgentProvider, AgentProviderEvent, AgentProviderStream, AgentRequest, AgentResumeRequest,
    AgentRunEvent, AgentRunStream, AgentSession, AgentSessionState, AgentSessionStore,
    AgentToolCall, AgentToolDefinition, AgentToolOutput, AgentWorkspaceChange, AssistantTextPhase,
    AssistantTrace, AssistantTraceEntry, AssistantTraceEntryKind, AssistantTraceEntryStatus,
    AssistantTraceKind, AssistantTraceStatus, CachedContent, CodeChunk, CodeIndex,
    CodeIndexMaintainer, CodeIndexReport, CodeMatch, ConversationMode, EmbeddingProvider,
    IndexedFile, MAX_AGENT_OWNER_REPLY_BYTES, MemoryIndexState, MemoryKind, MemoryMatch,
    MemoryState, NewAgentMemory, RetrievedContextBlock, RetrievedContextKind, WorkspaceChangeKind,
    WorkspaceChangeState,
};
pub use auth::{
    AuthenticationFuture, AuthorizationSession, ProviderAccount, ProviderAuthenticator,
};
pub use command::{
    WorkspaceCommand, WorkspaceCommandError, WorkspaceCommandEvent, WorkspaceCommandOutputStream,
    WorkspaceCommandResult, WorkspaceCommandRunner, WorkspaceCommandStatus, WorkspaceCommandStream,
};
pub use context::{
    ContextBudgetReport, ContextTooLarge, estimate_agent_overhead, estimate_text_tokens,
    select_context,
};
pub use conversation::Conversation;
pub use error::{ProviderError, ProviderErrorDiagnostic, ProviderErrorKind};
pub use generation::{
    ChatProvider, EffortLevel, FinishReason, GenerationConfig, GenerationEvent, GenerationLimits,
    GenerationOutcome, GenerationRequest, GenerationStream, TokenUsage,
};
pub use identifiers::{AgentRunId, ConversationId, MessageId, ModelId, ProviderId};
pub use instructions::{MAX_PROJECT_INSTRUCTION_BYTES, ProjectInstructionStore};
pub use landmarks::{
    MAX_LANDMARK_NAME_CHARS, MAX_PROJECT_LANDMARKS, ProjectLandmark, ProjectLandmarkChange,
    ProjectLandmarkStore,
};
pub use message::{
    Attachment, AttachmentDraft, Message, MessageFailure, MessageFailureCategory,
    MessageFailureDetail, MessageRole, MessageStatus,
};
pub use models::{ModelCatalog, ModelCatalogFuture, ModelDescriptor};
pub use notes::{NoteRevision, NoteSource, NoteStore, NoteStoreError, WorkingNote};
pub use project::{
    Project, ProjectColor, ProjectGroup, ProjectOrganization, ProjectOrganizationChange,
    ProjectOrganizationStore, ProjectPreferences, ProjectStore, WorkspaceBrowser,
    WorkspaceDocument, WorkspaceEntry, WorkspaceEntryKind, WorkspaceFiles,
};
pub use project_search::{
    MAX_PROJECT_SEARCH_QUERY_BYTES, ProjectSearchCancellation, ProjectSearchFilter,
    ProjectSearchQuery, ProjectSearchResult, ProjectSearchResults,
};
pub use prompts::{PromptStore, PromptStoreError, PromptTemplate};
pub use provider_commands::{
    AgentToolPolicy, CommandCatalog, CommandDescriptor, CommandId, CommandPromptRequirement,
    StaticCommandCatalog,
};
pub use repository::branches::{
    RepositoryBranchChanges, RepositoryBranchComparison, RepositoryBranchDiff, RepositoryBranchFile,
};
pub use repository::history::{
    RepositoryCommitChanges, RepositoryCommitHistory, RepositoryCommitSummary,
};
pub use repository::{
    RepositoryAccess, RepositoryChange, RepositoryChangeKind, RepositoryCommit, RepositoryDiff,
    RepositoryDiffArea, RepositoryError, RepositoryErrorKind, RepositoryFuture, RepositoryStatus,
    RepositoryWorktree, WorktreeAvailability, WorktreeChange, WorktreeCreateRequest,
    WorktreeCreation, WorktreeHead,
};
pub use saved_searches::{
    MAX_SAVED_SEARCHES, MAX_SEARCH_CHARS, SavedSearchError, SavedSearchStore,
};
pub use settings::{
    AppSettings, AppearanceMode, ChatBackend, FontChoice, GenerationPreference, GenerationSettings,
    MathFontStyle, OnboardingSettings, SETTINGS_VERSION, SettingsError, SettingsFuture,
    SettingsStore, TypographySettings,
};
pub use storage::{
    BeginTurn, BranchOrigin, ConversationMatch, ConversationPage, ConversationSearchResult,
    ConversationStore, ConversationSummary, ConversationTranscript, HistoryFilter, MessagePage,
    MessageSequence, PendingTitle, PreparedTurn, StorageError, StorageErrorKind, StorageFuture,
    StoredMessage, Timestamp, TranscriptMessage,
};
pub use workspace::{
    WorkspaceAccess, WorkspaceError, WorkspaceFuture, WorkspaceMutation, WorkspaceOperation,
    WorkspacePreview, WorkspaceSessionAccess,
};
