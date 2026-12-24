use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::storage::PrivateDirectory;
use super::{RoomCredentials, RoomError, digest};

const MAX_BINDING_BYTES: usize = 4096;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomBinding {
    pub credentials: RoomCredentials,
    pub host: bool,
}

impl RoomBinding {
    /// Check that the profile is outside the project before opening a room.
    ///
    /// # Errors
    /// Returns an error if a path is invalid or the profile is inside the checkout.
    pub fn check_location(profile: &Path, project: &Path) -> Result<(), RoomError> {
        check_profile(profile, &checked_project(project)?)
    }

    /// Load the room connected to a local project.
    ///
    /// # Errors
    /// Returns an error if the project or profile path is invalid or if a stored
    /// binding cannot be opened safely.
    pub fn load(profile: &Path, project: &Path) -> Result<Option<Self>, RoomError> {
        let project = checked_project(project)?;
        let Some(directory) = PrivateDirectory::open(profile, "room-access", false)? else {
            return Ok(None);
        };
        read(&directory, &binding_name(&project))
    }

    /// Bind a local project to a room. The profile must be outside the project.
    ///
    /// # Errors
    /// Returns an error when the directory or credentials are invalid or the
    /// project is already connected as a different participant.
    pub fn save(&self, profile: &Path, project: &Path) -> Result<(), RoomError> {
        self.credentials.validate()?;
        let project = checked_project(project)?;
        check_profile(profile, &project)?;
        let directory =
            PrivateDirectory::open(profile, "room-access", true)?.ok_or(RoomError::Storage)?;
        let name = binding_name(&project);
        let _lock = directory.lock(&format!("{name}.lock"))?;
        if let Some(existing) = read(&directory, &name)?
            && (existing.host != self.host || !existing.credentials.same_member(&self.credentials))
        {
            return Err(RoomError::Conflict);
        }
        let bytes = serde_json::to_vec(self).map_err(|_| RoomError::Storage)?;
        directory.write(&name, &bytes)
    }

    /// Remove the local connection to this project.
    ///
    /// # Errors
    /// Returns an error if the profile or binding cannot be accessed safely.
    pub fn forget(profile: &Path, project: &Path) -> Result<(), RoomError> {
        let project = checked_project(project)?;
        let Some(directory) = PrivateDirectory::open(profile, "room-access", false)? else {
            return Ok(());
        };
        let name = binding_name(&project);
        let _lock = directory.lock(&format!("{name}.lock"))?;
        directory.remove(&name)
    }
}

fn check_profile(profile: &Path, project: &Path) -> Result<(), RoomError> {
    PrivateDirectory::validate_profile(profile)?;
    if profile.starts_with(project) {
        return Err(RoomError::Invalid);
    }
    // Resolve the nearest existing ancestor before creating folders.
    if let Some(ancestor) = profile.ancestors().find(|ancestor| ancestor.exists())
        && ancestor
            .canonicalize()
            .map_err(|_| RoomError::Storage)?
            .starts_with(project)
    {
        return Err(RoomError::Invalid);
    }
    Ok(())
}

fn read(directory: &PrivateDirectory, name: &str) -> Result<Option<RoomBinding>, RoomError> {
    let Some(bytes) = directory.read(name, MAX_BINDING_BYTES)? else {
        return Ok(None);
    };
    let binding: RoomBinding = serde_json::from_slice(&bytes).map_err(|_| RoomError::Storage)?;
    binding
        .credentials
        .validate()
        .map_err(|_| RoomError::Storage)?;
    Ok(Some(binding))
}

fn checked_project(project: &Path) -> Result<PathBuf, RoomError> {
    if !project.is_absolute()
        || project
            .components()
            .any(|part| part == Component::ParentDir)
    {
        return Err(RoomError::Invalid);
    }
    let project = project.canonicalize().map_err(|_| RoomError::Invalid)?;
    if !project.is_dir() {
        return Err(RoomError::Invalid);
    }
    Ok(project)
}

fn binding_name(project: &Path) -> String {
    format!("{}.json", digest(project.as_os_str().as_encoded_bytes()))
}
