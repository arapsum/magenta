use std::{io, path::PathBuf, sync::Arc};

use magenta_core::{
    ProjectLandmark, ProjectLandmarkChange, ProjectLandmarkStore, StorageError, StorageErrorKind,
};

use super::{ProjectCatalog, invalid};

impl ProjectCatalog {
    #[must_use]
    pub fn with_landmarks(mut self, store: Arc<dyn ProjectLandmarkStore>) -> Self {
        self.landmarks = Some(store);
        self
    }

    #[must_use]
    pub const fn supports_landmarks(&self) -> bool {
        self.landmarks.is_some()
    }

    fn landmark_store(&self) -> Result<&dyn ProjectLandmarkStore, StorageError> {
        self.landmarks.as_deref().ok_or_else(|| {
            StorageError::new(
                StorageErrorKind::Unavailable,
                io::Error::new(io::ErrorKind::Unsupported, "file bookmarks are unavailable"),
            )
        })
    }

    /// List named locations without opening files or changing the project's recency.
    ///
    /// # Errors
    ///
    /// Returns the storage error if bookmarks cannot be read.
    pub async fn project_landmarks(
        &self,
        root: PathBuf,
    ) -> Result<Vec<ProjectLandmark>, StorageError> {
        self.landmark_store()?.project_landmarks(root).await
    }

    /// Save or remove a local file bookmark.
    ///
    /// # Errors
    ///
    /// Returns an error for an invalid bookmark or if the change cannot be stored.
    pub async fn update_project_landmark(
        &self,
        root: PathBuf,
        mut change: ProjectLandmarkChange,
    ) -> Result<Vec<ProjectLandmark>, StorageError> {
        if let ProjectLandmarkChange::Save(mark) = &mut change {
            mark.name = mark.name.trim().to_owned();
            if !mark.is_valid() {
                return Err(invalid(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid project file bookmark",
                )));
            }
        }
        self.landmark_store()?
            .update_project_landmark(root, change)
            .await
    }
}
