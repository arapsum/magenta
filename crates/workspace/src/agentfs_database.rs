use std::{
    fs::{self, File, Metadata, OpenOptions},
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

use agentfs_sdk::{
    AgentFS, AgentFSOptions,
    filesystem::{HostFS, OverlayFS},
};
use parking_lot::Mutex;

use super::{AgentFsWorkspace, EntryIdentity, Session, io_other};

impl AgentFsWorkspace {
    pub(super) fn open_session(
        &self,
        requested_root: PathBuf,
        root: PathBuf,
        session_id: String,
        database_path: &Path,
        create: bool,
    ) -> io::Result<Session> {
        let root_identity = EntryIdentity::directory(&root)?;
        let database_lock = open_database(database_path, create)?;
        let database_identity = EntryIdentity::of(&database_lock.metadata()?);
        let database = database_path
            .to_str()
            .ok_or_else(|| io::Error::other("the AgentFS data path is not valid UTF-8"))?;
        let options = AgentFSOptions::with_path(database.to_owned());
        let options = if create {
            options.with_base(root.clone())
        } else {
            options
        };
        let filesystem = self
            .runtime
            .block_on(AgentFS::open(options))
            .map_err(io_other)?;
        let base = self
            .runtime
            .block_on(filesystem.is_overlay_enabled())
            .map_err(io_other)?;
        if base.as_deref() != Some(root.to_string_lossy().as_ref())
            || EntryIdentity::of(&fs::symlink_metadata(database_path)?) != database_identity
            || EntryIdentity::directory(&root)? != root_identity
        {
            return Err(io::Error::other(
                "the AgentFS database does not match this project",
            ));
        }
        let host = Arc::new(HostFS::new(root.clone()).map_err(io_other)?);
        let overlay = Arc::new(OverlayFS::new(host, filesystem.fs.clone()));
        self.runtime.block_on(overlay.load()).map_err(io_other)?;

        Ok(Session {
            root,
            requested_root,
            root_identity,
            id: session_id,
            database_identity,
            filesystem: Arc::new(filesystem),
            overlay,
            state: Mutex::default(),
            _database_lock: database_lock,
        })
    }

    pub(super) fn database_path(&self, session_id: &str) -> io::Result<PathBuf> {
        if session_id.len() > 200 || !AgentFSOptions::validate_agent_id(session_id) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid AgentFS session ID",
            ));
        }
        Ok(self.sessions_directory.join(format!("{session_id}.db")))
    }
}

fn open_database(path: &Path, create: bool) -> io::Result<File> {
    let check = |metadata: &Metadata| {
        if !metadata.is_file() {
            return Err(io::Error::other(
                "an AgentFS database artifact is not a regular file",
            ));
        }
        #[cfg(unix)]
        if metadata.nlink() != 1 {
            return Err(io::Error::other(
                "an AgentFS database artifact has multiple links",
            ));
        }
        Ok(())
    };
    for suffix in ["info", "wal", "shm", "journal"] {
        let mut artifact = path.as_os_str().to_owned();
        artifact.push("-");
        artifact.push(suffix);
        match fs::symlink_metadata(artifact) {
            Ok(_) if create || suffix == "info" => {
                return Err(io::Error::other(
                    "an unexpected AgentFS database artifact exists",
                ));
            }
            Ok(metadata) => check(&metadata)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    if !create {
        check(&fs::symlink_metadata(path)?)?;
    }
    let mut options = OpenOptions::new();
    options.read(true).write(true).create_new(create);
    #[cfg(unix)]
    options
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let database = options.open(path)?;
    let metadata = database.metadata()?;
    check(&metadata)?;
    if !create && metadata.len() == 0 {
        return Err(io::Error::other(
            "the AgentFS database is empty or incomplete",
        ));
    }
    database.try_lock().map_err(|error| match error {
        fs::TryLockError::WouldBlock => {
            io::Error::other("another instance owns this AgentFS session")
        }
        fs::TryLockError::Error(error) => error,
    })?;
    Ok(database)
}
