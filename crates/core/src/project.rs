//! Registered projects and read-only workspace browsing ports.

use std::{collections::BTreeMap, path::PathBuf};

use crate::{StorageFuture, Timestamp, WorkspaceFuture};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    pub name: String,
    pub root: PathBuf,
    pub added_at: Timestamp,
    pub last_opened_at: Timestamp,
}

/// A local color marker for distinguishing project folders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectColor {
    Blue,
    Teal,
    Green,
    Amber,
    Rose,
    Violet,
}

/// Local presentation preferences for one registered project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectPreferences {
    pub pinned: bool,
    pub display_name: Option<String>,
    pub group: Option<String>,
    pub color: Option<ProjectColor>,
    pub hidden: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectGroup {
    pub name: String,
    pub collapsed: bool,
}

/// A snapshot of the local project list's presentation preferences.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectOrganization {
    pub preferences: BTreeMap<PathBuf, ProjectPreferences>,
    pub groups: Vec<ProjectGroup>,
}

/// A user-initiated change to the presentation of registered projects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProjectOrganizationChange {
    SetPinned {
        root: PathBuf,
        pinned: bool,
    },
    SetDisplayName {
        root: PathBuf,
        name: Option<String>,
    },
    SetColor {
        root: PathBuf,
        color: Option<ProjectColor>,
    },
    SetHidden {
        root: PathBuf,
        hidden: bool,
    },
    CreateGroup {
        name: String,
        project: Option<PathBuf>,
    },
    RenameGroup {
        name: String,
        new_name: String,
    },
    SetGroupCollapsed {
        name: String,
        collapsed: bool,
    },
    SetProjectGroup {
        root: PathBuf,
        group: Option<String>,
    },
    DeleteGroup {
        name: String,
    },
}

/// Presentation data shares the lifetime of the underlying registration.
pub trait ProjectOrganizationStore: Send + Sync {
    fn project_organization(&self) -> StorageFuture<ProjectOrganization>;

    /// Commits the change atomically and returns the resulting snapshot.
    fn update_project_organization(
        &self,
        change: ProjectOrganizationChange,
    ) -> StorageFuture<ProjectOrganization>;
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

    /// Search text within the registered project.
    fn search_project(
        &self,
        _root: PathBuf,
        _query: crate::ProjectSearchQuery,
        _cancellation: crate::ProjectSearchCancellation,
    ) -> WorkspaceFuture<crate::ProjectSearchResults> {
        Box::pin(async {
            Err(crate::WorkspaceError::new(std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "project text search is unavailable",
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
