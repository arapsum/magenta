//! Git repository values and the asynchronous repository access port.

use std::{error::Error, future::Future, path::PathBuf, pin::Pin};

pub mod branches;
pub mod history;
mod worktrees;

use branches::{
    RepositoryBranchChanges, RepositoryBranchComparison, RepositoryBranchDiff, RepositoryBranchFile,
};
use history::{RepositoryCommitChanges, RepositoryCommitHistory};
pub use worktrees::{
    RepositoryWorktree, WorktreeAvailability, WorktreeChange, WorktreeCreateRequest,
    WorktreeCreation, WorktreeHead,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RepositoryChangeKind {
    Added,
    Modified,
    Deleted,
    Renamed,
    Untracked,
    Conflicted,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryChange {
    pub path: String,
    pub original_path: Option<String>,
    pub staged: Option<RepositoryChangeKind>,
    pub unstaged: Option<RepositoryChangeKind>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryStatus {
    pub branch: Option<String>,
    pub detached: bool,
    pub unborn: bool,
    pub changes: Vec<RepositoryChange>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum RepositoryDiffArea {
    Staged,
    Unstaged,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryDiff {
    pub path: String,
    pub area: RepositoryDiffArea,
    pub unified_diff: String,
    pub binary: bool,
    /// Whether an individual text hunk may be transferred to or from the index.
    pub hunk_staging: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryCommit {
    pub oid: String,
    pub summary: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RepositoryErrorKind {
    GitUnavailable,
    NotRepository,
    WorkspaceIsNotRepositoryRoot,
    InvalidPath,
    Conflict,
    InvalidBranch,
    BranchExists,
    DestinationExists,
    HeadUnavailable,
    HeadChanged,
    Unsupported,
    Other,
}

#[derive(Debug, thiserror::Error)]
#[error("repository operation failed ({kind:?})")]
pub struct RepositoryError {
    pub kind: RepositoryErrorKind,
    #[source]
    pub source: Box<dyn Error + Send + Sync>,
}

impl RepositoryError {
    #[must_use]
    pub fn new(kind: RepositoryErrorKind, source: impl Error + Send + Sync + 'static) -> Self {
        Self {
            kind,
            source: Box::new(source),
        }
    }
}

pub type RepositoryFuture<T> =
    Pin<Box<dyn Future<Output = Result<T, RepositoryError>> + Send + 'static>>;

pub trait RepositoryAccess: Send + Sync {
    fn status(&self, root: PathBuf) -> RepositoryFuture<RepositoryStatus>;
    fn diff(
        &self,
        root: PathBuf,
        path: String,
        area: RepositoryDiffArea,
    ) -> RepositoryFuture<RepositoryDiff>;
    fn stage(&self, root: PathBuf, paths: Vec<String>) -> RepositoryFuture<()>;
    fn unstage(&self, root: PathBuf, paths: Vec<String>) -> RepositoryFuture<()>;
    /// Stage an unstaged hunk or unstage a staged hunk by zero-based ordinal.
    /// Implementations must revalidate the complete displayed diff and apply
    /// only a locally generated patch to the index.
    fn apply_hunk(
        &self,
        _root: PathBuf,
        _reviewed: RepositoryDiff,
        _hunk: usize,
    ) -> RepositoryFuture<()> {
        unsupported()
    }
    fn commit(&self, root: PathBuf, message: String) -> RepositoryFuture<RepositoryCommit>;

    fn local_branches(&self, _root: PathBuf) -> RepositoryFuture<Vec<String>> {
        unsupported()
    }

    fn branch_changes(
        &self,
        _root: PathBuf,
        _base: String,
    ) -> RepositoryFuture<RepositoryBranchChanges> {
        unsupported()
    }

    fn branch_diff(
        &self,
        _root: PathBuf,
        _comparison: RepositoryBranchComparison,
        _file: RepositoryBranchFile,
    ) -> RepositoryFuture<RepositoryBranchDiff> {
        unsupported()
    }

    /// Read recent commit subjects from the pinned merge-base-to-HEAD range.
    fn branch_commit_summaries(
        &self,
        _root: PathBuf,
        _comparison: RepositoryBranchComparison,
    ) -> RepositoryFuture<Vec<RepositoryCommit>> {
        unsupported()
    }

    /// Read recent commits on the checkout, optionally following a literal file path.
    fn commit_history(
        &self,
        _root: PathBuf,
        _path: Option<PathBuf>,
    ) -> RepositoryFuture<RepositoryCommitHistory> {
        unsupported()
    }

    /// List the changes introduced by the selected full commit ID.
    fn commit_changes(
        &self,
        _root: PathBuf,
        _oid: String,
    ) -> RepositoryFuture<RepositoryCommitChanges> {
        unsupported()
    }

    /// Review a file against the same commit's first parent.
    fn commit_diff(
        &self,
        _root: PathBuf,
        _oid: String,
        _file: RepositoryBranchFile,
    ) -> RepositoryFuture<RepositoryBranchDiff> {
        unsupported()
    }

    /// Discover the working trees returned by Git without modifying the repository.
    fn worktrees(&self, _root: PathBuf) -> RepositoryFuture<Vec<RepositoryWorktree>> {
        unsupported()
    }

    /// Revalidate a selected worktree before it becomes a project workspace.
    fn resolve_worktree(
        &self,
        _root: PathBuf,
        _worktree: RepositoryWorktree,
    ) -> RepositoryFuture<PathBuf> {
        unsupported()
    }

    /// Validate the new branch and destination and pin the current commit for review.
    fn prepare_worktree(
        &self,
        _root: PathBuf,
        _request: WorktreeCreateRequest,
    ) -> RepositoryFuture<WorktreeCreation> {
        unsupported()
    }

    /// Create the reviewed local worktree and revalidate the resulting checkout.
    fn create_worktree(&self, _creation: WorktreeCreation) -> RepositoryFuture<PathBuf> {
        unsupported()
    }

    /// Inspect a clean worktree whose HEAD descends from the reviewed start.
    fn worktree_change(&self, _creation: WorktreeCreation) -> RepositoryFuture<WorktreeChange> {
        unsupported()
    }

    /// Recheck the tip and preview one file from the committed worktree range.
    fn worktree_change_diff(
        &self,
        _creation: WorktreeCreation,
        _tip: String,
        _file: RepositoryBranchFile,
    ) -> RepositoryFuture<RepositoryBranchDiff> {
        unsupported()
    }

    /// Read the original checkout's current branch and commit for integration.
    fn integration_target(&self, _root: PathBuf) -> RepositoryFuture<WorktreeHead> {
        unsupported()
    }

    /// Apply the reviewed patch against the exact target shown at approval.
    fn apply_worktree_change(
        &self,
        _creation: WorktreeCreation,
        _tip: String,
        _target: WorktreeHead,
    ) -> RepositoryFuture<()> {
        unsupported()
    }

    /// Verify that the approved patch is present in the target's committed tree.
    fn verify_worktree_integration(
        &self,
        _creation: WorktreeCreation,
        _tip: String,
        _target: WorktreeHead,
    ) -> RepositoryFuture<String> {
        unsupported()
    }
}

fn unsupported<T>() -> RepositoryFuture<T> {
    Box::pin(async {
        Err(RepositoryError::new(
            RepositoryErrorKind::Unsupported,
            std::io::Error::new(
                std::io::ErrorKind::Unsupported,
                "this Git operation is unavailable",
            ),
        ))
    })
}
