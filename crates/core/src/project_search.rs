//! Values for local project content search.

use std::{
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

pub const MAX_PROJECT_SEARCH_QUERY_BYTES: usize = 4 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectSearchQuery {
    pub text: String,
    pub include: String,
    pub exclude: String,
    pub match_case: bool,
    pub whole_word: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProjectSearchFilter {
    Include,
    Exclude,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectSearchResult {
    pub path: String,
    /// Zero-based line and Unicode character column of the match start.
    pub line: u32,
    pub column: u32,
    pub snippet: String,
    /// UTF-8 byte range relative to `snippet`.
    pub highlight: Range<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProjectSearchResults {
    pub matches: Vec<ProjectSearchResult>,
    pub incomplete: bool,
    pub invalid_filter: Option<ProjectSearchFilter>,
}

/// Lets a caller stop a background scan when its query or project changes.
#[derive(Clone, Debug, Default)]
pub struct ProjectSearchCancellation(Arc<AtomicBool>);

impl ProjectSearchCancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}
