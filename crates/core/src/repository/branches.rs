//! Values for comparing committed Git trees by immutable object ID.

use std::path::PathBuf;

use super::RepositoryChangeKind;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryBranchComparison {
    pub base: String,
    pub base_oid: String,
    pub head_oid: String,
    pub merge_base_oid: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryBranchFile {
    pub path: PathBuf,
    pub original_path: Option<PathBuf>,
    pub kind: RepositoryChangeKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryBranchChanges {
    pub comparison: RepositoryBranchComparison,
    pub files: Vec<RepositoryBranchFile>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RepositoryBranchDiff {
    Text(String),
    Binary,
    Oversized,
}
