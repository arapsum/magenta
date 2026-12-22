//! Registered projects and read-only workspace browsing ports.

use std::path::PathBuf;

use crate::{StorageFuture, Timestamp, WorkspaceFuture};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub name: String,
    pub root: PathBuf,
    pub added_at: Timestamp,
    pub last_opened_at: Timestamp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorkspaceEntryKind {
    Directory,
    File,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceEntry {
    pub path: String,
    pub name: String,
    pub kind: WorkspaceEntryKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceDocument {
    pub path: String,
    pub content: String,
    pub language: String,
}

/// Project-relative paths for quick navigation. The index lives only while
/// the picker is open. An incomplete scan must be identified in the UI.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorkspaceFiles {
    pub paths: Vec<String>,
    pub incomplete: bool,
}

pub trait ProjectStore: Send + Sync {
    fn projects(&self) -> StorageFuture<Vec<Project>>;
    fn upsert_project(&self, project: Project) -> StorageFuture<()>;
    fn remove_project(&self, root: PathBuf) -> StorageFuture<()>;
}

pub trait WorkspaceBrowser: Send + Sync {
    fn canonicalize_root(&self, root: PathBuf) -> WorkspaceFuture<PathBuf>;
    fn list_directory(&self, root: PathBuf, path: String) -> WorkspaceFuture<Vec<WorkspaceEntry>>;
    /// List file names without loading document contents.
    fn file_paths(&self, _root: PathBuf) -> WorkspaceFuture<WorkspaceFiles> {
        Box::pin(async {
            Err(crate::WorkspaceError::new(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "project file search is unavailable",
            )))
        })
    }

    fn read_document(&self, root: PathBuf, path: String) -> WorkspaceFuture<WorkspaceDocument>;

    /// Reads a document for disclosure to a provider. Implementations must
    /// reject protected paths and keep the read within the original project.
    fn read_context_document(&self, _root: PathBuf, _path: String) -> WorkspaceFuture<String> {
        Box::pin(async {
            Err(crate::WorkspaceError::new(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "project context attachment is unavailable",
            )))
        })
    }
}
