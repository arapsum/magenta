use std::{
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use magenta_core::project_tasks::{BoardError, Change, TaskBoard, TaskStore};
use serde::{Deserialize, Serialize};

use crate::library::LibraryWriter;

const VERSION: u64 = 1;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Library {
    version: u64,
    projects: BTreeMap<PathBuf, TaskBoard>,
}

/// Store project tasks under the app data directory, outside the checkout.
pub struct JsonTaskStore {
    path: PathBuf,
}

impl JsonTaskStore {
    #[must_use]
    pub const fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn read(&self) -> Result<Library, BoardError> {
        let bytes = match fs::read(&self.path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok(Library {
                    version: VERSION,
                    projects: BTreeMap::new(),
                });
            }
            Err(_) => return Err(BoardError::Read),
        };
        let file: Library = serde_json::from_slice(&bytes).map_err(|_| BoardError::InvalidData)?;
        if file.version != VERSION {
            return Err(BoardError::InvalidData);
        }
        for (path, board) in &file.projects {
            if !path.is_absolute() {
                return Err(BoardError::InvalidData);
            }
            board.validate()?;
        }
        Ok(file)
    }
}

impl TaskStore for JsonTaskStore {
    fn load(&self, project: &Path) -> Result<TaskBoard, BoardError> {
        let board = self.read()?.projects.remove(project).unwrap_or_default();
        if board
            .tasks()
            .iter()
            .all(|task| !task.portable_id().is_empty())
        {
            return Ok(board);
        }
        let writer = LibraryWriter::lock(&self.path).map_err(|_| BoardError::Write)?;
        let mut file = self.read()?;
        if file
            .projects
            .get_mut(project)
            .is_some_and(TaskBoard::upgrade_ids)
        {
            writer.write(&file, false).map_err(|_| BoardError::Write)?;
        }
        file.projects.remove(project).ok_or(BoardError::Conflict)
    }

    fn update(&self, project: &Path, change: Change) -> Result<TaskBoard, BoardError> {
        if !project.is_absolute() {
            return Err(BoardError::InvalidData);
        }
        let writer = LibraryWriter::lock(&self.path).map_err(|_| BoardError::Write)?;
        let mut file = self.read()?;
        let board = file.projects.entry(project.to_owned()).or_default();
        board.upgrade_ids();
        board.apply(change)?;
        writer.write(&file, false).map_err(|_| BoardError::Write)?;
        file.projects.remove(project).ok_or(BoardError::Write)
    }
}

#[cfg(test)]
#[path = "../test/project_tasks.rs"]
mod tests;
