use std::{fs, io::ErrorKind, path::PathBuf};

use crate::library::LibraryWriter;
use magenta_core::{PromptStore, PromptStoreError, PromptTemplate};
use serde::{Deserialize, Serialize};

const VERSION: u64 = 1;

#[derive(Deserialize)]
struct LibraryVersion {
    version: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PromptLibrary<Templates> {
    version: u64,
    templates: Templates,
}

/// Versioned JSON prompt library using atomic replacement and a writer lock.
#[derive(Clone)]
pub struct JsonPromptStore {
    path: PathBuf,
}

impl JsonPromptStore {
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl PromptStore for JsonPromptStore {
    fn load(&self) -> Result<Vec<PromptTemplate>, PromptStoreError> {
        let contents = match fs::read(&self.path) {
            Ok(contents) => contents,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(_) => return Err(PromptStoreError::Read),
        };
        let version: LibraryVersion =
            serde_json::from_slice(&contents).map_err(|_| PromptStoreError::InvalidData)?;
        if version.version != VERSION {
            return Err(PromptStoreError::UnsupportedVersion);
        }
        let library: PromptLibrary<Vec<PromptTemplate>> =
            serde_json::from_slice(&contents).map_err(|_| PromptStoreError::InvalidData)?;
        PromptTemplate::validate_all(&library.templates)
            .map_err(|_| PromptStoreError::InvalidData)?;
        Ok(library.templates)
    }

    fn save(
        &self,
        expected: &[PromptTemplate],
        templates: &[PromptTemplate],
    ) -> Result<(), PromptStoreError> {
        PromptTemplate::validate_all(templates)?;
        let writer = LibraryWriter::lock(&self.path).map_err(|_| PromptStoreError::Write)?;
        if self.load()? != expected {
            return Err(PromptStoreError::Conflict);
        }

        writer
            .write(
                &PromptLibrary {
                    version: VERSION,
                    templates,
                },
                true,
            )
            .map_err(|_| PromptStoreError::Write)
    }
}

#[cfg(test)]
#[path = "../test/prompts.rs"]
mod tests;
