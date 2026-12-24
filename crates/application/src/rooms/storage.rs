//! Files opened only below the application's local profile.

use std::fs::{self, File};
#[cfg(not(unix))]
use std::io::ErrorKind;
use std::io::{Read as _, Write as _};
use std::path::{Component, Path};

use super::RoomError;

pub(super) struct RoomLock(File);

impl Drop for RoomLock {
    fn drop(&mut self) {
        // A concurrent child process can briefly inherit the open file
        // description. Release ownership before the next host binds.
        let _ = self.0.unlock();
    }
}

pub(super) struct PrivateDirectory {
    #[cfg(unix)]
    directory: File,
    #[cfg(not(unix))]
    path: std::path::PathBuf,
}

impl PrivateDirectory {
    pub(super) fn open(
        profile: &Path,
        child: &str,
        create: bool,
    ) -> Result<Option<Self>, RoomError> {
        Self::validate_profile(profile)?;
        if create {
            fs::create_dir_all(profile).map_err(|_| RoomError::Storage)?;
        }
        Self::open_child(profile, child, create)
    }

    pub(super) fn validate_profile(profile: &Path) -> Result<(), RoomError> {
        if !profile.is_absolute()
            || profile
                .components()
                .any(|part| part == Component::ParentDir)
        {
            return Err(RoomError::Invalid);
        }
        Ok(())
    }

    pub(super) fn lock(&self, name: &str) -> Result<RoomLock, RoomError> {
        let lock = self.open_file(name, true)?.ok_or(RoomError::Storage)?;
        lock.try_lock().map_err(|error| match error {
            std::fs::TryLockError::WouldBlock => RoomError::Conflict,
            std::fs::TryLockError::Error(_) => RoomError::Storage,
        })?;
        Ok(RoomLock(lock))
    }

    pub(super) fn read(&self, name: &str, max_bytes: usize) -> Result<Option<Vec<u8>>, RoomError> {
        let Some(file) = self.open_file(name, false)? else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        file.take((max_bytes + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| RoomError::Storage)?;
        if bytes.len() > max_bytes {
            return Err(RoomError::Storage);
        }
        Ok(Some(bytes))
    }

    pub(super) fn remove(&self, name: &str) -> Result<(), RoomError> {
        if self.open_file(name, false)?.is_some() {
            self.unlink(name)?;
        }
        Ok(())
    }
}

#[cfg(unix)]
impl PrivateDirectory {
    fn open_child(profile: &Path, child: &str, create: bool) -> Result<Option<Self>, RoomError> {
        use rustix::fs::{Mode, OFlags, mkdirat, open, openat};
        use rustix::io::Errno;
        use std::os::unix::fs::MetadataExt as _;

        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let profile = match open(profile, flags, Mode::empty()) {
            Ok(directory) => directory,
            Err(Errno::NOENT) if !create => return Ok(None),
            Err(_) => return Err(RoomError::Storage),
        };
        if create {
            match mkdirat(&profile, child, Mode::RWXU) {
                Ok(()) | Err(Errno::EXIST) => {}
                Err(_) => return Err(RoomError::Storage),
            }
        }
        let directory = match openat(&profile, child, flags, Mode::empty()) {
            Ok(directory) => File::from(directory),
            Err(Errno::NOENT) if !create => return Ok(None),
            Err(_) => return Err(RoomError::Storage),
        };
        let metadata = directory.metadata().map_err(|_| RoomError::Storage)?;
        if metadata.mode() & 0o077 != 0 {
            return Err(RoomError::Storage);
        }
        Ok(Some(Self { directory }))
    }

    fn open_file(&self, name: &str, lock: bool) -> Result<Option<File>, RoomError> {
        use rustix::fs::{Mode, OFlags, openat};
        use rustix::io::Errno;
        use std::os::unix::fs::MetadataExt as _;

        let flags = OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
        let access = if lock {
            OFlags::RDWR | OFlags::CREATE
        } else {
            OFlags::RDONLY
        };
        let file = match openat(
            &self.directory,
            name,
            flags | access,
            Mode::RUSR | Mode::WUSR,
        ) {
            Ok(file) => File::from(file),
            Err(Errno::NOENT) if !lock => return Ok(None),
            Err(_) => return Err(RoomError::Storage),
        };
        let metadata = file.metadata().map_err(|_| RoomError::Storage)?;
        if !metadata.is_file() || metadata.mode() & 0o077 != 0 || metadata.nlink() != 1 {
            return Err(RoomError::Storage);
        }
        Ok(Some(file))
    }

    pub(super) fn write(&self, name: &str, bytes: &[u8]) -> Result<(), RoomError> {
        use rustix::fs::{Mode, OFlags, openat, renameat};

        let temp = format!("{}.tmp", super::random_hex::<16>()?);
        let flags =
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        let mut file = File::from(
            openat(
                &self.directory,
                temp.as_str(),
                flags,
                Mode::RUSR | Mode::WUSR,
            )
            .map_err(|_| RoomError::Storage)?,
        );
        let saved = file
            .write_all(bytes)
            .and_then(|()| file.sync_all())
            .map_err(|_| RoomError::Storage)
            .and_then(|()| {
                renameat(&self.directory, temp.as_str(), &self.directory, name)
                    .map_err(|_| RoomError::Storage)
            });
        if saved.is_err() {
            let _ = self.unlink(&temp);
        }
        let _ = self.directory.sync_all();
        saved
    }

    fn unlink(&self, name: &str) -> Result<(), RoomError> {
        rustix::fs::unlinkat(&self.directory, name, rustix::fs::AtFlags::empty())
            .map_err(|_| RoomError::Storage)?;
        let _ = self.directory.sync_all();
        Ok(())
    }
}

#[cfg(not(unix))]
impl PrivateDirectory {
    fn open_child(profile: &Path, child: &str, create: bool) -> Result<Option<Self>, RoomError> {
        let path = profile.join(child);
        if create {
            match fs::create_dir(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
                Err(_) => return Err(RoomError::Storage),
            }
        }
        let Some(metadata) = Self::metadata(&path)? else {
            return Ok(None);
        };
        if !metadata.is_dir() {
            return Err(RoomError::Storage);
        }
        Ok(Some(Self { path }))
    }

    fn metadata(path: &Path) -> Result<Option<fs::Metadata>, RoomError> {
        match fs::symlink_metadata(path) {
            Ok(metadata) if !is_link(&metadata) => Ok(Some(metadata)),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
            _ => Err(RoomError::Storage),
        }
    }

    fn open_file(&self, name: &str, lock: bool) -> Result<Option<File>, RoomError> {
        let path = self.path.join(name);
        match Self::metadata(&path)? {
            Some(metadata) if !metadata.is_file() => return Err(RoomError::Storage),
            None if !lock => return Ok(None),
            _ => {}
        }
        let mut options = fs::OpenOptions::new();
        options.read(true).write(lock).create(lock);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt as _;
            const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
            options.custom_flags(OPEN_REPARSE_POINT);
        }
        let file = options.open(path).map_err(|_| RoomError::Storage)?;
        let metadata = file.metadata().map_err(|_| RoomError::Storage)?;
        if !metadata.is_file() || is_link(&metadata) {
            return Err(RoomError::Storage);
        }
        Ok(Some(file))
    }

    pub(super) fn write(&self, name: &str, bytes: &[u8]) -> Result<(), RoomError> {
        let mut temp =
            tempfile::NamedTempFile::new_in(&self.path).map_err(|_| RoomError::Storage)?;
        temp.write_all(bytes).map_err(|_| RoomError::Storage)?;
        temp.as_file().sync_all().map_err(|_| RoomError::Storage)?;
        temp.persist(self.path.join(name))
            .map_err(|_| RoomError::Storage)?;
        Ok(())
    }

    fn unlink(&self, name: &str) -> Result<(), RoomError> {
        fs::remove_file(self.path.join(name)).map_err(|_| RoomError::Storage)
    }
}

#[cfg(windows)]
fn is_link(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt as _;
    const REPARSE_POINT: u32 = 0x0400;
    metadata.file_attributes() & REPARSE_POINT != 0
}

#[cfg(not(any(unix, windows)))]
fn is_link(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}
