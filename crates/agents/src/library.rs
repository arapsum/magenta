//! Local recovery metadata. Never store the terminal, transcript, approval
//! decisions, environment or an instruction to automatically start a process.
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use tempfile::NamedTempFile;

use crate::{Profile, Transport};

const MAX_BYTES: usize = 512 * 1024;
const MAX_PROFILES: usize = 24;
const MAX_BOOKMARKS: usize = 32;

/// A remote history pointer bound to a specific agent installation and folder.
#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Bookmark {
    pub profile: Profile,
    pub folder: PathBuf,
    pub executable: PathBuf,
    pub session: String,
}

impl Bookmark {
    fn valid(&self) -> bool {
        self.profile.valid()
            && self.profile.transport != Transport::Terminal
            && self.executable.is_absolute()
            && self.folder.is_absolute()
            && !self.session.trim().is_empty()
            && self.session.len() <= 512
            && !self.session.chars().any(char::is_control)
    }
}

/// Optional user-defined profiles and most recently used resumable sessions.
#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Library {
    profiles: Vec<Profile>,
    recent: Vec<Bookmark>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    preferred: Option<Profile>,
}

impl Library {
    #[must_use]
    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    #[must_use]
    pub fn recent(&self) -> &[Bookmark] {
        &self.recent
    }

    /// The launch picker opens on this profile. It conveys no trust or consent.
    #[must_use]
    pub const fn preferred(&self) -> Option<&Profile> {
        self.preferred.as_ref()
    }

    /// Keep only a known profile. Updating a command requires a fresh choice.
    pub fn prefer(&mut self, profile: Option<&Profile>) {
        self.preferred = profile
            .filter(|p| self.profiles.contains(p) || crate::builtins().contains(p))
            .cloned();
    }

    /// Insert or replace a named user profile. Custom paths must be absolute.
    /// # Errors
    /// Rejects invalid or excess profiles.
    pub fn save_profile(&mut self, profile: Profile) -> io::Result<()> {
        if !profile.program.is_absolute() || !profile.valid() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        if let Some(old) = self
            .profiles
            .iter_mut()
            .find(|item| item.name == profile.name)
        {
            if self.preferred.as_ref() == Some(old) && *old != profile {
                self.preferred = None;
            }
            *old = profile;
        } else if self.profiles.len() < MAX_PROFILES {
            self.profiles.push(profile);
        } else {
            return Err(io::ErrorKind::StorageFull.into());
        }
        Ok(())
    }

    pub fn remove_profile(&mut self, name: &str) {
        if self
            .preferred()
            .is_some_and(|p| p.name == name && p.program.is_absolute())
        {
            self.preferred = None;
        }
        self.profiles.retain(|p| p.name != name);
        self.recent
            .retain(|b| b.profile.name != name || !b.profile.program.is_absolute());
    }

    pub fn forget(&mut self, bookmark: &Bookmark) {
        self.recent.retain(|b| b != bookmark);
    }

    pub fn remember(&mut self, bookmark: Bookmark) {
        if bookmark.valid() {
            self.forget(&bookmark);
            self.recent.insert(0, bookmark);
            self.recent.truncate(MAX_BOOKMARKS);
        }
    }

    /// Read metadata only. Missing data is a new library.
    /// # Errors
    /// Refuses oversized, unreadable or invalid data.
    pub fn read(path: &Path) -> io::Result<Self> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(e),
        };
        let mut data = vec![];
        file.take(MAX_BYTES as u64 + 1).read_to_end(&mut data)?;
        if data.len() > MAX_BYTES {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut library: Self = serde_json::from_slice(&data)?;
        if library.profiles.len() > MAX_PROFILES
            || library.recent.len() > MAX_BOOKMARKS
            || library
                .profiles
                .iter()
                .any(|p| !p.program.is_absolute() || !p.valid())
            || !library.recent.iter().all(Bookmark::valid)
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // A built-in may be renamed or removed in a later version.
        let preferred = library.preferred.take();
        library.prefer(preferred.as_ref());
        Ok(library)
    }

    /// Atomically replace only the revision originally read, in a private file.
    /// # Errors
    /// Reports concurrent writes, capacity or filesystem failures.
    pub fn write(&self, path: &Path, original: &Self) -> io::Result<()> {
        let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(dir)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path.with_extension("lock"))?;
        lock.try_lock().map_err(io::Error::other)?;
        if &Self::read(path)? != original {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let data = serde_json::to_vec(self)?;
        if data.len() > MAX_BYTES {
            return Err(io::ErrorKind::StorageFull.into());
        }
        let mut file = NamedTempFile::new_in(dir)?;
        file.write_all(&data)?;
        file.as_file().sync_all()?;
        file.persist(path)?;
        Ok(())
    }
}
