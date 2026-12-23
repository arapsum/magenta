//! Read-only history and change sets for immutable Git commits.

use crate::Timestamp;

use super::branches::RepositoryBranchFile;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryCommitSummary {
    pub oid: String,
    pub author: String,
    pub author_email: String,
    pub authored_at: Timestamp,
    pub summary: String,
    pub message: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryCommitHistory {
    /// The commit at the start of this read, or none for an unborn checkout.
    pub head_oid: Option<String>,
    pub commits: Vec<RepositoryCommitSummary>,
    /// There are more commits outside this recent window.
    pub has_more: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryCommitChanges {
    pub commit: RepositoryCommitSummary,
    /// The first parent used for comparison, or none for a root commit.
    pub parent_oid: Option<String>,
    pub files: Vec<RepositoryBranchFile>,
}
