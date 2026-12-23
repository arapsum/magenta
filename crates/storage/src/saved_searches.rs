use std::{fs, io::ErrorKind, path::PathBuf};

use magenta_core::{MAX_SAVED_SEARCHES, MAX_SEARCH_CHARS, SavedSearchError, SavedSearchStore};
use serde::{Deserialize, Serialize};

use crate::library::LibraryWriter;

const VERSION: u64 = 1;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Searches {
    version: u64,
    queries: Vec<String>,
}

fn valid(query: &str) -> bool {
    !query.is_empty()
        && query.trim() == query
        && !query.contains(char::is_control)
        && query.chars().count() <= MAX_SEARCH_CHARS
}

/// A local library of explicitly saved search strings. Results are never stored.
pub struct JsonSavedSearchStore {
    path: PathBuf,
}

impl JsonSavedSearchStore {
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl SavedSearchStore for JsonSavedSearchStore {
    fn load(&self) -> Result<Vec<String>, SavedSearchError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(SavedSearchError::Read),
        };
        let file: Searches =
            serde_json::from_slice(&bytes).map_err(|_| SavedSearchError::InvalidData)?;
        if file.version != VERSION
            || file.queries.len() > MAX_SAVED_SEARCHES
            || file
                .queries
                .iter()
                .enumerate()
                .any(|(i, query)| !valid(query) || file.queries[..i].contains(query))
        {
            return Err(SavedSearchError::InvalidData);
        }
        Ok(file.queries)
    }

    fn set_saved(&self, query: &str, saved: bool) -> Result<Vec<String>, SavedSearchError> {
        let query = query.trim();
        if !valid(query) {
            return Err(SavedSearchError::InvalidQuery);
        }
        let writer = LibraryWriter::lock(&self.path).map_err(|_| SavedSearchError::Write)?;
        let mut queries = self.load()?;
        if queries.iter().any(|item| item == query) == saved {
            return Ok(queries);
        }
        if saved {
            if queries.len() >= MAX_SAVED_SEARCHES {
                return Err(SavedSearchError::Full);
            }
            queries.insert(0, query.to_owned());
        } else {
            queries.retain(|item| item != query);
        }
        let file = Searches {
            version: VERSION,
            queries,
        };
        writer
            .write(&file, true)
            .map_err(|_| SavedSearchError::Write)?;
        Ok(file.queries)
    }
}

#[cfg(test)]
#[path = "../test/saved_searches.rs"]
mod tests;
