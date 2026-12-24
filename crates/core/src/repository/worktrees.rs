use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::RepositoryBranchFile;

/// One entry in the repository's local Git worktree list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryWorktree {
    pub path: PathBuf,
    pub branch: Option<String>,
    pub head: Option<String>,
    pub current: bool,
    pub locked: bool,
    pub availability: WorktreeAvailability,
}

impl RepositoryWorktree {
    #[must_use]
    pub const fn is_available(&self) -> bool {
        matches!(self.availability, WorktreeAvailability::Available)
    }
}

/// Whether a worktree has an accessible checkout for a project chat.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorktreeAvailability {
    Available,
    Unavailable,
    Bare,
}

/// The desired new branch and location for a worktree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorktreeCreateRequest {
    pub branch: String,
    pub destination: PathBuf,
}

/// The source commit and its checkout's branch, if HEAD is attached.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorktreeHead {
    pub branch: Option<String>,
    pub oid: String,
}

/// The values shown for confirmation before making any Git changes.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WorktreeCreation {
    pub root: PathBuf,
    pub branch: String,
    pub destination: PathBuf,
    pub head: WorktreeHead,
}

/// The committed change since the worktree was created.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorktreeChange {
    pub tip: String,
    pub files: Vec<RepositoryBranchFile>,
}
