use std::{error::Error, future::Future, path::PathBuf, pin::Pin};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkspaceOperation {
    ListFiles {
        path: String,
        depth: u8,
    },
    SearchText {
        query: String,
        path: String,
        glob: Option<String>,
    },
    ReadFile {
        path: String,
        start_line: Option<u32>,
        line_count: Option<u32>,
    },
    ApplyPatch {
        path: String,
        unified_diff: String,
    },
    CreateFile {
        path: String,
        content: String,
    },
    CreateDirectory {
        path: String,
    },
}

impl WorkspaceOperation {
    #[must_use]
    pub const fn is_mutating(&self) -> bool {
        matches!(
            self,
            Self::ApplyPatch { .. } | Self::CreateFile { .. } | Self::CreateDirectory { .. }
        )
    }

    #[must_use]
    pub fn path(&self) -> &str {
        match self {
            Self::ListFiles { path, .. }
            | Self::SearchText { path, .. }
            | Self::ReadFile { path, .. }
            | Self::ApplyPatch { path, .. }
            | Self::CreateFile { path, .. }
            | Self::CreateDirectory { path } => path,
        }
    }

    #[must_use]
    pub const fn tool_name(&self) -> &'static str {
        match self {
            Self::ListFiles { .. } => "list_files",
            Self::SearchText { .. } => "search_text",
            Self::ReadFile { .. } => "read_file",
            Self::ApplyPatch { .. } => "apply_patch",
            Self::CreateFile { .. } => "create_file",
            Self::CreateDirectory { .. } => "create_directory",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceMutation {
    pub path: String,
    pub expected_digest: Option<String>,
    pub replacement: Vec<u8>,
    pub creates_file: bool,
    pub creates_directory: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspacePreview {
    pub path: String,
    pub summary: String,
    pub output: String,
    pub diff: Option<String>,
    pub protected: bool,
    pub mutation: Option<WorkspaceMutation>,
}

#[derive(Debug, thiserror::Error)]
#[error("workspace operation failed")]
pub struct WorkspaceError {
    #[source]
    pub source: Box<dyn Error + Send + Sync>,
}

impl WorkspaceError {
    #[must_use]
    pub fn new(source: impl Error + Send + Sync + 'static) -> Self {
        Self {
            source: Box::new(source),
        }
    }
}

pub type WorkspaceFuture<T> =
    Pin<Box<dyn Future<Output = Result<T, WorkspaceError>> + Send + 'static>>;

pub trait WorkspaceAccess: Send + Sync {
    fn prepare(
        &self,
        root: PathBuf,
        operation: WorkspaceOperation,
        allow_protected: bool,
    ) -> WorkspaceFuture<WorkspacePreview>;

    fn commit(&self, root: PathBuf, mutation: WorkspaceMutation) -> WorkspaceFuture<String>;
}

/// A workspace whose writes remain isolated until an explicit final review.
pub trait WorkspaceSessionAccess: WorkspaceAccess {
    fn ensure_session_available(&self, root: PathBuf) -> WorkspaceFuture<()>;
    fn start_session(&self, root: PathBuf, session_id: String) -> WorkspaceFuture<PathBuf>;
    /// Reopens a previously staged review without granting any new approvals.
    /// Returns the verified changed paths, or an empty list for an empty session.
    /// A failed restore must leave the adapter free to retry the same session.
    fn restore_session(&self, root: PathBuf, session_id: String) -> WorkspaceFuture<Vec<String>> {
        let _ = (root, session_id);
        Box::pin(async {
            Err(WorkspaceError::new(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "workspace session recovery is unavailable",
            )))
        })
    }
    /// Inspect one verified edit on demand. New directories have no file preview.
    fn preview_session_change(
        &self,
        root: PathBuf,
        session_id: String,
        path: String,
    ) -> WorkspaceFuture<Option<crate::AgentWorkspaceChange>> {
        let _ = (root, session_id, path);
        Box::pin(async {
            Err(WorkspaceError::new(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "workspace review previews are unavailable",
            )))
        })
    }
    /// Seal a finished session for inspection. An adapter without a verified
    /// list can still use the standard whole-proposal decision workflow.
    fn review_session_paths(
        &self,
        _root: PathBuf,
        _session_id: String,
    ) -> WorkspaceFuture<Option<Vec<String>>> {
        Box::pin(async { Ok(None) })
    }
    fn session_has_changes(&self, root: PathBuf, session_id: String) -> WorkspaceFuture<bool>;
    fn apply_session(&self, root: PathBuf, session_id: String) -> WorkspaceFuture<Vec<String>>;
    fn discard_session(&self, root: PathBuf, session_id: String) -> WorkspaceFuture<()>;
}
