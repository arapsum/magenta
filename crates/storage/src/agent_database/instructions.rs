use std::{
    fs::{DirBuilder, File, OpenOptions},
    io::{self, Read as _, Write as _},
    path::Path,
};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};

use magenta_core::{
    MAX_PROJECT_INSTRUCTION_BYTES, ProjectInstructionStore, StorageError, StorageErrorKind,
};

use super::TursoAgentDatabase;

fn unavailable(error: io::Error) -> StorageError {
    StorageError::new(StorageErrorKind::Unavailable, error)
}

fn validate(text: &str) -> Result<(), StorageError> {
    if text.len() > MAX_PROJECT_INSTRUCTION_BYTES || text.contains('\0') {
        return Err(StorageError::new(
            StorageErrorKind::InvalidData,
            io::Error::other("Invalid project instructions"),
        ));
    }
    Ok(())
}

// Keep instructions in Magenta's private per-project directory. A project
// checkout can never supply instructions through a file with the same name.
impl ProjectInstructionStore for TursoAgentDatabase {
    fn load_instructions(&self, root: &Path) -> Result<String, StorageError> {
        let path = self.database_path(root).with_file_name("instructions.txt");
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(String::new()),
            Err(error) => return Err(unavailable(error)),
        };
        let mut text = String::new();
        file.take(MAX_PROJECT_INSTRUCTION_BYTES as u64 + 1)
            .read_to_string(&mut text)
            .map_err(unavailable)?;
        validate(&text)?;
        Ok(text)
    }

    fn save_instructions(
        &self,
        root: &Path,
        expected: &str,
        text: &str,
    ) -> Result<(), StorageError> {
        validate(text)?;
        let destination = self.database_path(root).with_file_name("instructions.txt");
        let parent = destination
            .parent()
            .ok_or_else(|| unavailable(io::Error::other("Missing project data directory")))?;
        let mut create = DirBuilder::new();
        create.recursive(true);
        #[cfg(unix)]
        create.mode(0o700);
        create.create(parent).map_err(unavailable)?;

        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        options.mode(0o600);
        let lock = options
            .open(parent.join("instructions.lock"))
            .map_err(unavailable)?;
        lock.lock().map_err(unavailable)?;
        if self.load_instructions(root)? != expected {
            return Err(StorageError::new(
                StorageErrorKind::Conflict,
                io::Error::other("Project instructions changed"),
            ));
        }
        let mut staged = tempfile::NamedTempFile::new_in(parent).map_err(unavailable)?;
        staged.write_all(text.as_bytes()).map_err(unavailable)?;
        staged.as_file().sync_all().map_err(unavailable)?;
        staged
            .persist(destination)
            .map_err(|error| unavailable(error.error))?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../test/instructions.rs"]
mod tests;
