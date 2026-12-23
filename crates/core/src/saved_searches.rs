//! Only searches explicitly saved by a user belong in this collection.
pub const MAX_SAVED_SEARCHES: usize = 24;
pub const MAX_SEARCH_CHARS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SavedSearchError {
    #[error("Couldn’t read saved searches. Reopen search to try again.")]
    Read,
    #[error("Couldn’t update saved searches. Your previous searches are unchanged.")]
    Write,
    #[error("This saved search file cannot be read. The file is unchanged.")]
    InvalidData,
    #[error("Save a single line of up to {MAX_SEARCH_CHARS} characters.")]
    InvalidQuery,
    #[error("Remove a saved search first. You can keep up to {MAX_SAVED_SEARCHES}.")]
    Full,
}

/// Local, explicit opt-in. Run both operations off the UI thread.
pub trait SavedSearchStore: Send + Sync {
    /// # Errors
    /// Returns an error for unreadable or unsupported search libraries.
    fn load(&self) -> Result<Vec<String>, SavedSearchError>;

    /// Set membership against the latest file and return the updated list.
    ///
    /// # Errors
    /// Returns an error if validation, loading or writing fails.
    fn set_saved(&self, query: &str, saved: bool) -> Result<Vec<String>, SavedSearchError>;
}
