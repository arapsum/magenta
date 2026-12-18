use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use agentfs_sdk::{
    AgentFS, AgentFSOptions,
    filesystem::{FileSystem, HostFS, OverlayFS},
};
use magenta_core::{
    WorkspaceAccess, WorkspaceError, WorkspaceFuture, WorkspaceMutation, WorkspaceOperation,
    WorkspacePreview, WorkspaceSessionAccess,
};
use parking_lot::{Mutex, RwLock};

use crate::{
    operations::{
        LocalWorkspace, digest, display_diff, patch_preview, protected_read, read_preview,
        validate_file_size, validate_patch_size,
    },
    path,
};

#[path = "agentfs_apply.rs"]
mod apply;

use apply::{EntryIdentity, StagedChanges, StagedEntry};

struct Session {
    root: PathBuf,
    requested_root: PathBuf,
    root_identity: EntryIdentity,
    id: String,
    database_path: PathBuf,
    filesystem: Arc<AgentFS>,
    overlay: Arc<OverlayFS>,
    state: Mutex<SessionState>,
}

#[derive(Default)]
struct SessionState {
    changes: StagedChanges,
    closed: bool,
}

impl SessionState {
    fn require_open(&self) -> io::Result<()> {
        if self.closed {
            return Err(io::Error::other("AgentFS session is closed"));
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct AgentFsWorkspace {
    sessions_directory: Arc<PathBuf>,
    sessions: Arc<RwLock<HashMap<PathBuf, Arc<Session>>>>,
    runtime: Arc<tokio::runtime::Runtime>,
    fallback: LocalWorkspace,
}

impl AgentFsWorkspace {
    /// Creates the local `AgentFS` adapter.
    ///
    /// Project files stay read-only if initialization fails.
    ///
    /// # Errors
    ///
    /// Returns an error when the local Tokio runtime cannot be created.
    pub fn new(sessions_directory: PathBuf) -> Result<Self, WorkspaceError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .build()
            .map_err(WorkspaceError::new)?;

        Ok(Self {
            sessions_directory: Arc::new(sessions_directory),
            sessions: Arc::new(RwLock::new(HashMap::new())),
            runtime: Arc::new(runtime),
            fallback: LocalWorkspace,
        })
    }

    fn session(&self, root: &Path) -> Option<Arc<Session>> {
        let root = path::canonical_root(root).ok()?;

        self.sessions.read().get(&root).cloned()
    }

    fn review_session(
        &self,
        root: &Path,
        session_id: &str,
    ) -> Result<Arc<Session>, WorkspaceError> {
        let canonical = root.canonicalize().ok();
        self.sessions
            .read()
            .values()
            .find(|session| {
                session.id == session_id
                    && (session.root == root
                        || session.requested_root == root
                        || canonical.as_ref() == Some(&session.root))
            })
            .cloned()
            .ok_or_else(|| WorkspaceError::new(io::Error::other("no matching AgentFS session")))
    }
}

impl WorkspaceSessionAccess for AgentFsWorkspace {
    fn ensure_session_available(&self, root: PathBuf) -> WorkspaceFuture<()> {
        let this = self.clone();
        Box::pin(smol::unblock(move || {
            let root = path::canonical_root(&root).map_err(WorkspaceError::new)?;
            let previous = this.sessions.read().get(&root).cloned();
            if let Some(previous) = previous {
                let has_changes = !this
                    .runtime
                    .block_on(previous.filesystem.get_delta_paths())
                    .map_err(WorkspaceError::new)?
                    .is_empty();
                let detail = if has_changes {
                    "workspace has staged changes awaiting review"
                } else {
                    "project already has an active response or pending review"
                };
                return Err(WorkspaceError::new(std::io::Error::other(detail)));
            }
            Ok(())
        }))
    }

    fn start_session(&self, root: PathBuf, session_id: String) -> WorkspaceFuture<PathBuf> {
        let this = self.clone();
        Box::pin(smol::unblock(move || {
            let requested_root = root;
            let root = path::canonical_root(&requested_root).map_err(WorkspaceError::new)?;

            let mut sessions = this.sessions.write();
            if let Some(previous) = sessions.get(&root) {
                let has_changes = !this
                    .runtime
                    .block_on(previous.filesystem.get_delta_paths())
                    .map_err(WorkspaceError::new)?
                    .is_empty();
                let detail = if has_changes {
                    "workspace has staged changes awaiting review"
                } else {
                    "project already has an active response or pending review"
                };
                return Err(WorkspaceError::new(std::io::Error::other(detail)));
            }

            std::fs::create_dir_all(this.sessions_directory.as_path())
                .map_err(WorkspaceError::new)?;

            let root_identity = EntryIdentity::directory(&root).map_err(WorkspaceError::new)?;
            let database_path = this.sessions_directory.join(format!("{session_id}.db"));
            let options = AgentFSOptions::with_path(database_path.to_string_lossy().into_owned())
                .with_base(root.clone());

            let filesystem = this
                .runtime
                .block_on(AgentFS::open(options))
                .map_err(WorkspaceError::new)?;

            let host = Arc::new(HostFS::new(root.clone()).map_err(WorkspaceError::new)?);
            let overlay = Arc::new(OverlayFS::new(host, filesystem.fs.clone()));
            this.runtime
                .block_on(overlay.load())
                .map_err(WorkspaceError::new)?;

            sessions.insert(
                root.clone(),
                Arc::new(Session {
                    root,
                    requested_root,
                    root_identity,
                    id: session_id,
                    database_path: database_path.clone(),
                    filesystem: Arc::new(filesystem),
                    overlay,
                    state: Mutex::default(),
                }),
            );
            drop(sessions);
            Ok(database_path)
        }))
    }

    fn session_has_changes(&self, root: PathBuf, session_id: String) -> WorkspaceFuture<bool> {
        let this = self.clone();
        Box::pin(smol::unblock(move || {
            let session = this.review_session(&root, &session_id)?;
            let state = session.state.lock();
            state.require_open().map_err(WorkspaceError::new)?;
            let paths = this.runtime.block_on(session.filesystem.get_delta_paths());
            drop(state);
            Ok(!paths.map_err(WorkspaceError::new)?.is_empty())
        }))
    }

    fn apply_session(&self, root: PathBuf, session_id: String) -> WorkspaceFuture<Vec<String>> {
        let this = self.clone();
        Box::pin(smol::unblock(move || {
            let root = path::canonical_root(&root).map_err(WorkspaceError::new)?;

            let session = this.sessions.read().get(&root).cloned().ok_or_else(|| {
                WorkspaceError::new(std::io::Error::other("no active AgentFS session"))
            })?;

            if session.id != session_id {
                return Err(WorkspaceError::new(std::io::Error::other(
                    "AgentFS session does not match",
                )));
            }

            let mut state = session.state.lock();
            state.require_open().map_err(WorkspaceError::new)?;
            let changes = apply::apply_changes(this.runtime.as_ref(), &session, &state.changes)
                .map_err(WorkspaceError::new)?;

            state.closed = true;
            drop(state);
            this.sessions.write().remove(&root);

            Ok(changes)
        }))
    }

    fn discard_session(&self, root: PathBuf, session_id: String) -> WorkspaceFuture<()> {
        let this = self.clone();
        Box::pin(smol::unblock(move || {
            let session = this.review_session(&root, &session_id)?;
            let mut state = session.state.lock();
            state.require_open().map_err(WorkspaceError::new)?;
            state.closed = true;
            drop(state);
            this.sessions.write().remove(&session.root);
            let _audit_path = &session.database_path;
            Ok(())
        }))
    }
}

impl WorkspaceAccess for AgentFsWorkspace {
    fn prepare(
        &self,
        root: PathBuf,
        operation: WorkspaceOperation,
        allow_protected: bool,
    ) -> WorkspaceFuture<WorkspacePreview> {
        let Some(session) = self.session(&root) else {
            if operation.is_mutating() {
                return Box::pin(async {
                    Err(WorkspaceError::new(std::io::Error::other(
                        "AgentFS is unavailable. Project files are read-only.",
                    )))
                });
            }
            return self.fallback.prepare(root, operation, allow_protected);
        };

        if !matches!(
            operation,
            WorkspaceOperation::ReadFile { .. }
                | WorkspaceOperation::ApplyPatch { .. }
                | WorkspaceOperation::CreateFile { .. }
                | WorkspaceOperation::CreateDirectory { .. }
        ) {
            return self.fallback.prepare(root, operation, allow_protected);
        }

        let runtime = Arc::clone(&self.runtime);
        Box::pin(smol::unblock(move || {
            let state = session.state.lock();
            state.require_open().map_err(WorkspaceError::new)?;
            let preview = prepare_overlay(runtime.as_ref(), &session, operation, allow_protected);
            drop(state);
            preview.map_err(WorkspaceError::new)
        }))
    }

    fn commit(&self, root: PathBuf, mutation: WorkspaceMutation) -> WorkspaceFuture<String> {
        let Some(session) = self.session(&root) else {
            return Box::pin(async {
                Err(WorkspaceError::new(std::io::Error::other(
                    "AgentFS is unavailable. Project files are read-only.",
                )))
            });
        };

        let runtime = Arc::clone(&self.runtime);
        Box::pin(smol::unblock(move || {
            commit_overlay(runtime.as_ref(), &session, &mutation).map_err(WorkspaceError::new)
        }))
    }
}

fn prepare_overlay(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    operation: WorkspaceOperation,
    allow_protected: bool,
) -> std::io::Result<WorkspacePreview> {
    let relative = if operation.is_mutating() {
        apply::mutation_path(&session.root, operation.path())?
    } else {
        let relative = operation.path();
        let target = path::safe_path(&session.root, relative, false)?;
        if path::protected_target(&session.root, relative, &target) && !allow_protected {
            return Ok(protected_read(relative));
        }
        relative.to_owned()
    };

    match operation {
        WorkspaceOperation::ReadFile {
            start_line,
            line_count,
            ..
        } => {
            let bytes = overlay_read(runtime, session, &relative)?.ok_or_else(|| {
                std::io::Error::new(std::io::ErrorKind::NotFound, "file does not exist")
            })?;

            read_preview(&relative, bytes, start_line, line_count)
        }
        WorkspaceOperation::ApplyPatch { unified_diff, .. } => {
            validate_patch_size(&unified_diff)?;
            let bytes = overlay_read(runtime, session, &relative)?
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "file does not exist"))?;
            patch_preview(&relative, bytes, &unified_diff)
        }
        WorkspaceOperation::CreateFile { content, .. } => {
            validate_file_size(content.len())?;
            if overlay_kind(runtime, session, &relative)?.is_some() {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::AlreadyExists,
                    "file already exists",
                ));
            }

            Ok(WorkspacePreview {
                path: relative.clone(),
                summary: format!("proposed new file {relative}"),
                output: String::new(),
                diff: Some(display_diff(&relative, "", &content)),
                protected: false,
                mutation: Some(WorkspaceMutation {
                    path: relative,
                    expected_digest: None,
                    replacement: content.into_bytes(),
                    creates_file: true,
                    creates_directory: false,
                }),
            })
        }
        WorkspaceOperation::CreateDirectory { .. } => {
            prepare_overlay_create_directory(runtime, session, relative)
        }
        _ => unreachable!(),
    }
}

fn prepare_overlay_create_directory(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    relative: String,
) -> std::io::Result<WorkspacePreview> {
    if overlay_kind(runtime, session, &relative)?.is_some() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "path already exists",
        ));
    }

    Ok(WorkspacePreview {
        path: relative.clone(),
        summary: format!("proposed new directory {relative}"),
        output: String::new(),
        diff: None,
        protected: false,
        mutation: Some(WorkspaceMutation {
            path: relative,
            expected_digest: None,
            replacement: Vec::new(),
            creates_file: false,
            creates_directory: true,
        }),
    })
}

fn commit_overlay(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    mutation: &WorkspaceMutation,
) -> io::Result<String> {
    let mut state = session.state.lock();
    state.require_open()?;
    let relative = apply::mutation_path(&session.root, &mutation.path)?;
    validate_file_size(mutation.replacement.len())?;
    let (parents, host_file) = apply::stage_host_entries(session, &relative, &state.changes)?;
    if mutation.creates_directory {
        if host_file.is_some() || overlay_kind(runtime, session, &relative)?.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "path appeared after approval",
            ));
        }
        overlay_mkdir(runtime, session, &relative)?;
        state.changes.extend(parents);
        state
            .changes
            .insert(relative.clone(), StagedEntry::Directory(None));
        drop(state);
        return Ok(format!("staged directory {relative} in AgentFS"));
    }

    let current = overlay_read(runtime, session, &relative)?;
    let actual = current.as_deref().map(digest);
    let original = match state.changes.get(&relative) {
        Some(StagedEntry::File { original, .. }) => original.clone(),
        _ if host_file == mutation.expected_digest => host_file,
        _ => {
            return Err(io::Error::other(
                "host file changed after the proposal was prepared",
            ));
        }
    };
    if actual != mutation.expected_digest {
        return Err(io::Error::other(
            "file changed after the proposal was prepared",
        ));
    }

    overlay_write(runtime, session, &relative, &mutation.replacement)?;
    state.changes.extend(parents);
    state.changes.insert(
        relative.clone(),
        StagedEntry::File {
            original,
            replacement: digest(&mutation.replacement),
        },
    );
    drop(state);
    Ok(format!("staged {relative} in AgentFS"))
}

fn overlay_read(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    relative: &str,
) -> std::io::Result<Option<Vec<u8>>> {
    let target = path::safe_path(&session.root, relative, false)?;
    // The SDK's OverlayFS::open copies base files into the delta even for
    // O_RDONLY. A read or an unapproved preview must leave the delta untouched.
    apply::read_delta_file(runtime, session, relative)?
        .map_or_else(|| apply::read_host_file(&target), |bytes| Ok(Some(bytes)))
}

fn overlay_kind(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    relative: &str,
) -> std::io::Result<Option<bool>> {
    runtime.block_on(async {
        let mut inode = 1_i64;
        let mut kind = None;
        for component in Path::new(relative).components() {
            let name = component.as_os_str().to_string_lossy();
            let Some(stats) = session
                .overlay
                .lookup(inode, &name)
                .await
                .map_err(io_other)?
            else {
                return Ok(None);
            };
            inode = stats.ino;
            kind = Some(stats.is_directory());
        }
        Ok(kind)
    })
}

fn overlay_mkdir(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    relative: &str,
) -> std::io::Result<()> {
    runtime.block_on(async {
        let mut inode = 1_i64;
        for component in Path::new(relative).components() {
            let name = component.as_os_str().to_string_lossy();
            inode = if let Some(stats) = session
                .overlay
                .lookup(inode, &name)
                .await
                .map_err(io_other)?
            {
                if !stats.is_directory() {
                    return Err(std::io::Error::other("directory parent is not a directory"));
                }
                stats.ino
            } else {
                session
                    .overlay
                    .mkdir(inode, &name, 0o755, 0, 0)
                    .await
                    .map_err(io_other)?
                    .ino
            };
        }
        Ok(())
    })
}

fn overlay_write(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    relative: &str,
    bytes: &[u8],
) -> std::io::Result<()> {
    runtime.block_on(async {
        let components = Path::new(relative)
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>();

        let (name, parents) = components
            .split_last()
            .ok_or_else(|| std::io::Error::other("empty overlay path"))?;

        let mut parent_inode = 1_i64;

        for parent in parents {
            parent_inode = if let Some(stats) = session
                .overlay
                .lookup(parent_inode, parent)
                .await
                .map_err(io_other)?
            {
                stats.ino
            } else {
                session
                    .overlay
                    .mkdir(parent_inode, parent, 0o755, 0, 0)
                    .await
                    .map_err(io_other)?
                    .ino
            };
        }

        let file = if let Some(stats) = session
            .overlay
            .lookup(parent_inode, name)
            .await
            .map_err(io_other)?
        {
            session
                .overlay
                .open(stats.ino, libc::O_RDWR)
                .await
                .map_err(io_other)?
        } else {
            session
                .overlay
                .create_file(parent_inode, name, 0o644, 0, 0)
                .await
                .map_err(io_other)?
                .1
        };

        file.truncate(0).await.map_err(io_other)?;
        file.pwrite(0, bytes).await.map_err(io_other)?;
        file.fsync().await.map_err(io_other)
    })
}

fn io_other(error: impl std::fmt::Display) -> std::io::Error {
    std::io::Error::other(error.to_string())
}

#[cfg(test)]
#[path = "../test/agentfs.rs"]
mod tests;
