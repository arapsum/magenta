//! Project registration and read-only workspace browsing workflows.

mod excerpts;
mod landmarks;
#[cfg(test)]
#[path = "../../test/project_catalog.rs"]
mod tests;

pub use excerpts::{MAX_PROJECT_EXCERPTS, ProjectExcerpt, ProjectExcerptError};

use std::{
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use magenta_core::{
    Project, ProjectOrganization, ProjectOrganizationChange, ProjectOrganizationStore,
    ProjectStore, StorageError, StorageErrorKind, WorkspaceBrowser, WorkspaceDocument,
    WorkspaceEntry, WorkspaceError,
};
use smol::lock::Mutex;

#[derive(Clone)]
pub struct ProjectCatalog {
    store: Arc<dyn ProjectStore>,
    browser: Arc<dyn WorkspaceBrowser>,
    organization: Option<Arc<dyn ProjectOrganizationStore>>,
    landmarks: Option<Arc<dyn magenta_core::ProjectLandmarkStore>>,
    registration: Arc<Mutex<()>>,
}

impl ProjectCatalog {
    #[must_use]
    pub fn new(store: Arc<dyn ProjectStore>, browser: Arc<dyn WorkspaceBrowser>) -> Self {
        Self {
            store,
            browser,
            organization: None,
            landmarks: None,
            registration: Arc::new(Mutex::new(())),
        }
    }

    #[must_use]
    pub fn with_organization(mut self, organization: Arc<dyn ProjectOrganizationStore>) -> Self {
        self.organization = Some(organization);
        self
    }

    #[must_use]
    pub const fn supports_organization(&self) -> bool {
        self.organization.is_some()
    }

    /// Reads the local project presentation preferences.
    ///
    /// # Errors
    ///
    /// Returns a storage error if organization is unavailable or unreadable.
    pub async fn project_organization(&self) -> Result<ProjectOrganization, StorageError> {
        self.organization_store()?.project_organization().await
    }

    /// Saves presentation preferences independently of workspace grants or files.
    ///
    /// # Errors
    ///
    /// Returns a storage error if the change is invalid or cannot be saved.
    pub async fn update_project_organization(
        &self,
        mut change: ProjectOrganizationChange,
    ) -> Result<ProjectOrganization, StorageError> {
        match &mut change {
            ProjectOrganizationChange::SetDisplayName {
                name: Some(name), ..
            }
            | ProjectOrganizationChange::CreateGroup { name, .. }
            | ProjectOrganizationChange::RenameGroup { new_name: name, .. } => {
                let trimmed = name.trim();
                if trimmed.is_empty()
                    || trimmed.chars().count() > 80
                    || trimmed.contains(char::is_control)
                {
                    return Err(invalid(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "project organization names must contain 1 to 80 printable characters",
                    )));
                }
                *name = trimmed.to_owned();
            }
            _ => {}
        }
        self.organization_store()?
            .update_project_organization(change)
            .await
    }

    fn organization_store(&self) -> Result<&dyn ProjectOrganizationStore, StorageError> {
        self.organization.as_deref().ok_or_else(|| {
            StorageError::new(
                StorageErrorKind::Unavailable,
                io::Error::new(
                    io::ErrorKind::Unsupported,
                    "project organization is unavailable",
                ),
            )
        })
    }

    /// Lists the projects registered for the current profile.
    ///
    /// # Errors
    ///
    /// Returns the storage error when the project registry cannot be read.
    pub async fn list(&self) -> Result<Vec<Project>, StorageError> {
        self.store.projects().await
    }

    /// A repeatable task can only read an existing grant. Do not register or
    /// touch the folder as part of checking access.
    pub(crate) async fn is_registered_root(&self, root: &Path) -> Result<bool, StorageError> {
        Ok(self
            .list()
            .await?
            .iter()
            .any(|project| project.root == root)
            && self
                .browser
                .canonicalize_root(root.to_path_buf())
                .await
                .is_ok_and(|canonical| canonical == root))
    }

    /// Canonicalizes and registers a workspace as a project.
    ///
    /// # Errors
    ///
    /// Returns an error when the workspace cannot be canonicalized or the
    /// project cannot be persisted.
    pub async fn add(&self, root: PathBuf) -> Result<Project, ProjectCatalogError> {
        let _registration = self.registration.lock().await;
        let root = self.browser.canonicalize_root(root).await?;
        self.register(root).await
    }

    /// Registers a canonical root already selected by the user.
    ///
    /// # Errors
    ///
    /// Returns an error if the root changed, is unavailable, or cannot be persisted.
    pub async fn add_canonical(&self, root: PathBuf) -> Result<Project, ProjectCatalogError> {
        let _registration = self.registration.lock().await;
        self.verify_root(&root).await?;
        self.register(root).await
    }

    async fn register(&self, root: PathBuf) -> Result<Project, ProjectCatalogError> {
        let name = project_name(&root);
        let timestamp = timestamp()?;
        let project = Project {
            name,
            root,
            added_at: timestamp,
            last_opened_at: timestamp,
        };
        self.store.upsert_project(project.clone()).await?;
        Ok(project)
    }

    /// Updates the last-opened timestamp for the selected registration.
    ///
    /// # Errors
    ///
    /// Returns an error if the registration changed or cannot be opened.
    pub async fn touch(&self, project: Project) -> Result<Project, ProjectCatalogError> {
        self.open(project.root, Some(project.added_at)).await
    }

    /// Checks that the registered folder is still canonical and records its use.
    ///
    /// # Errors
    ///
    /// Returns an error if the folder changed, has been forgotten, or cannot be opened.
    pub async fn open_registered(&self, root: PathBuf) -> Result<Project, ProjectCatalogError> {
        self.open(root, None).await
    }

    async fn open(
        &self,
        root: PathBuf,
        registration: Option<magenta_core::Timestamp>,
    ) -> Result<Project, ProjectCatalogError> {
        let _registration = self.registration.lock().await;
        let mut registered = self
            .list()
            .await?
            .into_iter()
            .find(|project| {
                project.root == root && registration.is_none_or(|stamp| stamp == project.added_at)
            })
            .ok_or_else(|| {
                StorageError::new(
                    StorageErrorKind::NotFound,
                    io::Error::new(io::ErrorKind::NotFound, "project is no longer registered"),
                )
            })?;
        self.verify_root(&registered.root).await?;
        registered.last_opened_at = timestamp()?;
        self.store.upsert_project(registered.clone()).await?;
        Ok(registered)
    }

    async fn verify_root(&self, root: &Path) -> Result<(), WorkspaceError> {
        if self.browser.canonicalize_root(root.to_path_buf()).await? == root {
            Ok(())
        } else {
            Err(WorkspaceError::new(io::Error::new(
                io::ErrorKind::InvalidInput,
                "project folder no longer resolves to its registered path",
            )))
        }
    }

    /// Removes a project registration without touching its conversations.
    ///
    /// # Errors
    ///
    /// Returns the storage error when the registry cannot be updated.
    pub async fn forget(&self, root: PathBuf) -> Result<(), StorageError> {
        let _registration = self.registration.lock().await;
        self.store.remove_project(root).await
    }

    /// Lists the direct children of a project directory.
    ///
    /// # Errors
    ///
    /// Returns the workspace error when the directory cannot be inspected.
    pub async fn entries(
        &self,
        root: PathBuf,
        path: String,
    ) -> Result<Vec<WorkspaceEntry>, WorkspaceError> {
        self.browser.list_directory(root, path).await
    }

    /// List project paths for a local quick-open picker.
    ///
    /// # Errors
    ///
    /// Returns a workspace error if the folder is unavailable.
    pub async fn file_paths(
        &self,
        root: PathBuf,
    ) -> Result<magenta_core::WorkspaceFiles, WorkspaceError> {
        self.browser.file_paths(root).await
    }

    /// Search local project documents without sending file contents to a provider.
    ///
    /// # Errors
    ///
    /// Returns a workspace error when the project cannot be searched.
    pub async fn search_project(
        &self,
        root: PathBuf,
        query: magenta_core::ProjectSearchQuery,
        cancellation: magenta_core::ProjectSearchCancellation,
    ) -> Result<magenta_core::ProjectSearchResults, WorkspaceError> {
        self.browser.search_project(root, query, cancellation).await
    }

    /// Reads one bounded, supported document from a project.
    ///
    /// # Errors
    ///
    /// Returns the workspace error when the path is unsafe, unsupported, or
    /// cannot be read.
    pub async fn document(
        &self,
        root: PathBuf,
        path: String,
    ) -> Result<WorkspaceDocument, WorkspaceError> {
        self.browser.read_document(root, path).await
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectCatalogError {
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Workspace(#[from] WorkspaceError),
}

fn project_name(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .map_or_else(|| root.display().to_string(), str::to_owned)
}

fn timestamp() -> Result<magenta_core::Timestamp, StorageError> {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(invalid)?
        .as_millis();
    let millis = i64::try_from(millis).map_err(invalid)?;
    Ok(magenta_core::Timestamp(millis))
}

fn invalid(error: impl std::error::Error + Send + Sync + 'static) -> StorageError {
    StorageError::new(StorageErrorKind::InvalidData, error)
}
