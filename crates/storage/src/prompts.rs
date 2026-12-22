use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{BufWriter, ErrorKind, Write as _},
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};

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

    fn lock_writer(&self, parent: &Path) -> Result<File, PromptStoreError> {
        let mut directories = DirBuilder::new();
        directories.recursive(true);
        #[cfg(unix)]
        directories.mode(0o700);
        directories
            .create(parent)
            .map_err(|_| PromptStoreError::Write)?;

        // Keep the lock on a separate file so replacing the library never
        // changes the file other writers lock.
        let mut path = self.path.clone();
        path.as_mut_os_string().push(".lock");
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        options.mode(0o600);
        let lock = options.open(path).map_err(|_| PromptStoreError::Write)?;
        lock.lock().map_err(|_| PromptStoreError::Write)?;
        Ok(lock)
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
        let parent = self
            .path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let _lock = self.lock_writer(parent)?;
        if self.load()? != expected {
            return Err(PromptStoreError::Conflict);
        }

        let mut temporary =
            tempfile::NamedTempFile::new_in(parent).map_err(|_| PromptStoreError::Write)?;
        {
            let mut writer = BufWriter::new(temporary.as_file_mut());
            serde_json::to_writer_pretty(
                &mut writer,
                &PromptLibrary {
                    version: VERSION,
                    templates,
                },
            )
            .map_err(|_| PromptStoreError::Write)?;
            writer
                .write_all(b"\n")
                .map_err(|_| PromptStoreError::Write)?;
            writer.flush().map_err(|_| PromptStoreError::Write)?;
        }
        temporary
            .as_file()
            .sync_all()
            .map_err(|_| PromptStoreError::Write)?;
        temporary
            .persist(&self.path)
            .map_err(|_| PromptStoreError::Write)?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../test/prompts.rs"]
mod tests;
