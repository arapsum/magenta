//! Application workflows that coordinate Magenta's domain values and ports.
//!
//! [`SendMessage`], [`RegenerateMessage`], and [`RunWorkspaceAgent`] prepare
//! durable turns before returning provider streams. Callers own consumption,
//! cancellation, and terminal-message saving through [`ConversationHistory`].
//! [`ProjectCatalog`] registers workspaces and exposes read-only browsing.
//! Runtime dependencies use core ports rather than concrete adapters or GPUI.

mod agent;
mod commands;
mod error;
mod export;
mod generation_defaults;
mod history;
mod notes;
pub mod project_tasks;
mod projects;
mod prompts;
mod regenerate_message;
pub mod rooms;
mod send_message;
pub mod session_reader;
pub mod task_queue;
mod text_files;
pub mod trace;

pub use agent::{
    AgentApprovalController, PendingAgentGeneration, ProjectTurnContext, RecoveredWorkspaceReview,
    RetryWorkspaceAgentInput, RunWorkspaceAgent, WorkspaceReviewRecovery,
};
pub use commands::{
    CommandResolution, CommandResolutionError, apply_provider_prompt, resolve_normal,
    resolve_persisted, resolve_submission,
};
pub use error::{
    RegenerateMessageError, RetryMessageError, SendMessageError, TitleConversationError,
};
pub use export::{ExportError, TranscriptFormat, write_new as write_transcript};
pub use generation_defaults::{
    GenerationFallbackReason, GenerationResolution, resolve_generation_defaults,
};
pub use history::ConversationHistory;
pub use notes::{NoteDraft, NoteSourceError, note_source, save_note_as, verify_note_source};
pub use projects::{
    MAX_PROJECT_EXCERPTS, ProjectCatalog, ProjectCatalogError, ProjectExcerpt, ProjectExcerptError,
};
pub use prompts::{
    PromptExpansionError, PromptImportStatus, PromptLibraryFileError, PromptPattern,
    prompt_import_statuses, read_prompt_library, save_prompt_library, search_prompts,
    validate_prompt,
};
pub use regenerate_message::{
    PendingRegeneration, PendingRetry, RegenerateMessage, RegenerateMessageInput, RetryMessageInput,
};
pub use send_message::{PendingGeneration, SendMessage, SendMessageInput, SendTarget};
pub use text_files::{
    MAX_TEXT_FILE_BYTES, TextFile, TextFileError, protected_text_path, read_text_file,
};
