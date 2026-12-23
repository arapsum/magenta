//! Local, named locations in the files of a registered project.

use std::path::{Component, Path, PathBuf};

use crate::StorageFuture;

pub const MAX_PROJECT_LANDMARKS: usize = 256;
pub const MAX_LANDMARK_NAME_CHARS: usize = 80;

/// Zero-based coordinates in a project-relative file. No file text is stored.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectLandmark {
    pub path: String,
    pub line: u32,
    pub column: u32,
    pub name: String,
}

impl ProjectLandmark {
    #[must_use]
    pub fn is_valid(&self) -> bool {
        !self.name.trim().is_empty()
            && !self.name.contains(char::is_control)
            && self.name.chars().count() <= MAX_LANDMARK_NAME_CHARS
            && !self.path.is_empty()
            && self.path.len() <= 4096
            && !self.path.contains(char::is_control)
            && Path::new(&self.path)
                .components()
                .all(|component| matches!(component, Component::Normal(_)))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProjectLandmarkChange {
    /// A file and line identify a bookmark. Saving again updates its name and column.
    Save(ProjectLandmark),
    Remove {
        path: String,
        line: u32,
    },
}

pub trait ProjectLandmarkStore: Send + Sync {
    fn project_landmarks(&self, root: PathBuf) -> StorageFuture<Vec<ProjectLandmark>>;
    /// Apply one edit atomically, returning the project's current bookmarks.
    fn update_project_landmark(
        &self,
        root: PathBuf,
        change: ProjectLandmarkChange,
    ) -> StorageFuture<Vec<ProjectLandmark>>;
}
