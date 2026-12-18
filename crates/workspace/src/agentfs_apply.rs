use std::{
    collections::BTreeMap,
    fs::{self, File, Metadata, OpenOptions, Permissions},
    io::{self, Read, Write},
    path::{Component, Path},
    time::SystemTime,
};

#[cfg(unix)]
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};

use agentfs_sdk::filesystem::{FileSystem, Stats};
use magenta_core::{AgentWorkspaceChange, WorkspaceChangeKind, WorkspaceChangeState};
use serde::{Deserialize, Serialize};

use crate::{
    operations::{digest, display_diff},
    path,
};

use super::{Session, io_other};

pub(super) type StagedChanges = BTreeMap<String, StagedEntry>;
type Directories = BTreeMap<String, EntryIdentity>;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) enum StagedEntry {
    // AgentFS copies existing ancestors into its delta. These directories are
    // dependencies of the approved writes, and only missing ones are created.
    Directory(Option<EntryIdentity>),
    File {
        original: Option<String>,
        replacement: String,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EntryIdentity {
    #[cfg(unix)]
    device: u64,
    #[cfg(unix)]
    inode: u64,
    created: Option<SystemTime>,
}

impl EntryIdentity {
    pub(super) fn directory(path: &Path) -> io::Result<Self> {
        host_directory(path)?.ok_or_else(|| conflict(&path.display().to_string()))
    }

    pub(super) fn of(metadata: &Metadata) -> Self {
        Self {
            #[cfg(unix)]
            device: metadata.dev(),
            #[cfg(unix)]
            inode: metadata.ino(),
            created: metadata.created().ok(),
        }
    }
}

#[derive(PartialEq, Eq)]
struct FileState {
    identity: EntryIdentity,
    modified: Option<SystemTime>,
    permissions: Permissions,
    digest: String,
}

impl FileState {
    fn new(metadata: &Metadata, bytes: &[u8]) -> Self {
        Self {
            identity: EntryIdentity::of(metadata),
            modified: metadata.modified().ok(),
            permissions: metadata.permissions(),
            digest: digest(bytes),
        }
    }
}

struct HostFile {
    state: FileState,
    bytes: Vec<u8>,
}

enum PlannedChange<'a> {
    Directory(&'a str),
    File {
        relative: &'a str,
        original: Option<HostFile>,
        replacement: Vec<u8>,
    },
}

enum AppliedChange<'a> {
    Directory(&'a str),
    File {
        relative: &'a str,
        original: Option<HostFile>,
        installed: FileState,
    },
}

pub(super) fn mutation_path(root: &Path, relative: &str) -> io::Result<String> {
    path::mutation_target(root, relative, false)?;
    let relative = Path::new(relative)
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => name.to_str(),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/");
    if relative.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "cannot modify the workspace root",
        ));
    }
    Ok(relative)
}

pub(super) fn stage_host_entries(
    session: &Session,
    relative: &str,
    staged: &StagedChanges,
) -> io::Result<(StagedChanges, Option<String>)> {
    let root = &session.root;
    if EntryIdentity::directory(root)? != session.root_identity {
        return Err(conflict("workspace root"));
    }
    let mut parents = StagedChanges::new();
    for parent in ancestors(relative) {
        let actual = host_directory(&root.join(parent))?;
        if let Some(entry) = staged.get(parent) {
            if !matches!(entry, StagedEntry::Directory(expected) if *expected == actual) {
                return Err(conflict(parent));
            }
        } else {
            parents.insert(parent.to_owned(), StagedEntry::Directory(actual));
        }
    }
    let original = host_file(&root.join(relative))?.map(|file| file.state.digest);
    Ok((parents, original))
}

pub(super) fn apply_changes(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    staged: &StagedChanges,
    begin: impl FnOnce() -> io::Result<()>,
    retry: impl FnOnce() -> io::Result<()>,
) -> io::Result<Vec<String>> {
    super::approval::validate_delta(runtime, session, staged)?;
    let (plan, mut directories) = preflight(runtime, session, staged)?;
    begin()?;
    let mut applied = Vec::new();
    let result = apply_plan(&session.root, plan, &mut directories, &mut applied);
    if let Err(error) = result {
        return Err(rollback(&session.root, applied, &directories, error, retry));
    }
    Ok(applied
        .into_iter()
        .map(|change| match change {
            AppliedChange::Directory(relative) | AppliedChange::File { relative, .. } => {
                relative.to_owned()
            }
        })
        .collect())
}

fn preflight<'a>(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    staged: &'a StagedChanges,
) -> io::Result<(Vec<PlannedChange<'a>>, Directories)> {
    let mut plan = Vec::new();
    if EntryIdentity::directory(&session.root)? != session.root_identity {
        return Err(conflict("workspace root"));
    }
    let mut directories = Directories::from([(String::new(), session.root_identity)]);
    // Sorted paths place each parent before its children, including during preflight.
    for (relative, entry) in staged {
        path::mutation_target(&session.root, relative, false)?;
        let target = session.root.join(relative);
        match entry {
            StagedEntry::Directory(expected) => {
                let actual = host_directory(&target)?;
                if actual != *expected {
                    return Err(conflict(relative));
                }
                if let Some(identity) = actual {
                    directories.insert(relative.clone(), identity);
                    continue;
                }
                plan.push(PlannedChange::Directory(relative));
            }
            StagedEntry::File {
                original,
                replacement,
            } => {
                let current = approved_host_file(&session.root, relative, original.as_deref())?;
                let bytes = read_delta_file(runtime, session, relative)?;
                let bytes = bytes
                    .filter(|bytes| digest(bytes) == *replacement)
                    .ok_or_else(|| unapproved(relative))?;
                plan.push(PlannedChange::File {
                    relative,
                    original: current,
                    replacement: bytes,
                });
            }
        }
    }
    Ok((plan, directories))
}

pub(super) fn preview_change(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    staged: &StagedChanges,
    relative: &str,
) -> io::Result<Option<AgentWorkspaceChange>> {
    if EntryIdentity::directory(&session.root)? != session.root_identity {
        return Err(conflict("workspace root"));
    }
    path::mutation_target(&session.root, relative, false)?;
    let entry = staged.get(relative).ok_or_else(|| unapproved(relative))?;
    for parent in ancestors(relative) {
        let actual = host_directory(&session.root.join(parent))?;
        if !matches!(staged.get(parent), Some(StagedEntry::Directory(expected)) if *expected == actual)
        {
            return Err(conflict(parent));
        }
    }

    super::approval::check_delta_shape(runtime, session, staged.len())?;
    let stats = runtime.block_on(delta_entry(session, relative))?;
    match entry {
        StagedEntry::Directory(None) if stats.is_directory() => {
            if host_directory(&session.root.join(relative))?.is_some() {
                return Err(conflict(relative));
            }
            Ok(None)
        }
        StagedEntry::File {
            original,
            replacement,
        } if stats.is_file() && stats.nlink == 1 => {
            let host = approved_host_file(&session.root, relative, original.as_deref())?;
            let before = host.map_or_else(Vec::new, |file| file.bytes);
            let bytes = runtime.block_on(read_delta_bytes(session, &stats))?;
            if digest(&bytes) != *replacement {
                return Err(unapproved(relative));
            }
            let before = String::from_utf8(before).map_err(io_other)?;
            let content = String::from_utf8(bytes).map_err(io_other)?;
            Ok(Some(AgentWorkspaceChange {
                call_id: String::new(),
                path: relative.to_owned(),
                kind: if original.is_some() {
                    WorkspaceChangeKind::Modify
                } else {
                    WorkspaceChangeKind::Create
                },
                diff: display_diff(relative, &before, &content),
                content,
                state: WorkspaceChangeState::Staged,
                error: None,
            }))
        }
        _ => Err(unapproved(relative)),
    }
}

async fn delta_entry(session: &Session, relative: &str) -> io::Result<Stats> {
    let delta = &session.filesystem.fs;
    let (parent, name) = relative.rsplit_once('/').unwrap_or(("", relative));
    let mut inode = 1;
    for component in parent.split('/').filter(|component| !component.is_empty()) {
        let stats = delta.lookup(inode, component).await.map_err(io_other)?;
        inode = stats
            .filter(Stats::is_directory)
            .ok_or_else(|| unapproved(relative))?
            .ino;
    }
    delta
        .lookup(inode, name)
        .await
        .map_err(io_other)?
        .ok_or_else(|| unapproved(relative))
}

fn approved_host_file(
    root: &Path,
    relative: &str,
    original: Option<&str>,
) -> io::Result<Option<HostFile>> {
    let current = host_file(&root.join(relative))?;
    if current.as_ref().map(|file| file.state.digest.as_str()) != original {
        return Err(conflict(relative));
    }
    Ok(current)
}

fn apply_plan<'a>(
    root: &Path,
    plan: Vec<PlannedChange<'a>>,
    directories: &mut Directories,
    applied: &mut Vec<AppliedChange<'a>>,
) -> io::Result<()> {
    for change in plan {
        match change {
            PlannedChange::Directory(relative) => {
                validate_parents(root, relative, directories)?;
                let target = root.join(relative);
                fs::create_dir(&target)?;
                applied.push(AppliedChange::Directory(relative));
                directories.insert(
                    relative.to_owned(),
                    host_directory(&target)?.ok_or_else(|| conflict(relative))?,
                );
            }
            PlannedChange::File {
                relative,
                original,
                replacement,
            } => {
                let installed = install_file(
                    root,
                    relative,
                    &replacement,
                    original.as_ref().map(|file| &file.state),
                    original.as_ref().map(|file| &file.state.permissions),
                    directories,
                )?;
                applied.push(AppliedChange::File {
                    relative,
                    original,
                    installed,
                });
            }
        }
    }
    Ok(())
}

fn install_file(
    root: &Path,
    relative: &str,
    bytes: &[u8],
    expected: Option<&FileState>,
    permissions: Option<&Permissions>,
    directories: &Directories,
) -> io::Result<FileState> {
    validate_parents(root, relative, directories)?;
    let target = root.join(relative);
    let parent = target
        .parent()
        .ok_or_else(|| io::Error::other("destination has no parent"))?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(bytes)?;
    if let Some(permissions) = permissions {
        temporary.as_file().set_permissions(permissions.clone())?;
    }
    temporary.as_file().sync_all()?;
    let installed = FileState::new(&temporary.as_file().metadata()?, bytes);

    validate_parents(root, relative, directories)?;
    if let Some(expected) = expected {
        verify_file(&target, expected, relative)?;
        temporary.persist(&target).map_err(io::Error::from)?;
    } else {
        temporary
            .persist_noclobber(&target)
            .map_err(io::Error::from)?;
    }
    Ok(installed)
}

fn rollback(
    root: &Path,
    applied: Vec<AppliedChange<'_>>,
    directories: &Directories,
    error: io::Error,
    retry: impl FnOnce() -> io::Result<()>,
) -> io::Error {
    let mut failures = Vec::new();
    for change in applied.into_iter().rev() {
        let (relative, result) = match change {
            AppliedChange::Directory(relative) => (
                relative,
                validate_parents(root, relative, directories).and_then(|()| {
                    let target = root.join(relative);
                    if Some(&EntryIdentity::directory(&target)?) != directories.get(relative) {
                        return Err(conflict(relative));
                    }
                    fs::remove_dir(target)
                }),
            ),
            AppliedChange::File {
                relative,
                original: Some(original),
                installed,
            } => (
                relative,
                install_file(
                    root,
                    relative,
                    &original.bytes,
                    Some(&installed),
                    Some(&original.state.permissions),
                    directories,
                )
                .map(|_| ()),
            ),
            AppliedChange::File {
                relative,
                original: None,
                installed,
            } => (
                relative,
                validate_parents(root, relative, directories).and_then(|()| {
                    let target = root.join(relative);
                    verify_file(&target, &installed, relative)?;
                    fs::remove_file(target)
                }),
            ),
        };
        if let Err(failure) = result {
            failures.push(format!("{relative}: {failure}"));
        }
    }
    if failures.is_empty() {
        match retry() {
            Ok(()) => error,
            Err(failure) => io::Error::other(format!(
                "{error}. The AgentFS review could not be reopened: {failure}"
            )),
        }
    } else {
        io::Error::other(format!(
            "{error}. Rollback incomplete: {}",
            failures.join("; ")
        ))
    }
}

fn validate_parents(root: &Path, relative: &str, directories: &Directories) -> io::Result<()> {
    if Some(&EntryIdentity::directory(root)?) != directories.get("") {
        return Err(conflict("workspace root"));
    }
    for parent in ancestors(relative) {
        let actual = host_directory(&root.join(parent))?;
        if actual.is_none() || actual.as_ref() != directories.get(parent) {
            return Err(conflict(parent));
        }
    }
    Ok(())
}

pub(super) fn ancestors(relative: &str) -> impl Iterator<Item = &str> {
    relative
        .match_indices('/')
        .map(|(index, _)| &relative[..index])
}

fn host_directory(target: &Path) -> io::Result<Option<EntryIdentity>> {
    match fs::symlink_metadata(target) {
        Ok(metadata) if metadata.is_dir() => Ok(Some(EntryIdentity::of(&metadata))),
        Ok(_) => Err(io::Error::other(format!(
            "{} is not a directory",
            target.display()
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

pub(super) fn read_host_file(target: &Path) -> io::Result<Option<Vec<u8>>> {
    Ok(host_file(target)?.map(|file| file.bytes))
}

pub(super) fn read_delta_file(
    runtime: &tokio::runtime::Runtime,
    session: &Session,
    relative: &str,
) -> io::Result<Option<Vec<u8>>> {
    runtime.block_on(async {
        let fs = &session.filesystem.fs;
        let Some(stats) = fs.lstat(relative).await.map_err(io_other)? else {
            return Ok(None);
        };
        read_delta_bytes(session, &stats).await.map(Some)
    })
}

pub(super) async fn read_delta_bytes(session: &Session, stats: &Stats) -> io::Result<Vec<u8>> {
    if !stats.is_file() {
        return Err(io::Error::other("the path is not a regular file"));
    }
    let size = u64::try_from(stats.size).unwrap_or(u64::MAX);
    if size > path::MAX_FILE_BYTES {
        return Err(io::Error::other("file exceeds the one MiB limit"));
    }
    let handle = FileSystem::open(&session.filesystem.fs, stats.ino, libc::O_RDONLY)
        .await
        .map_err(io_other)?;
    let bytes = handle.pread(0, size).await.map_err(io_other)?;
    if bytes.len() as u64 != size {
        return Err(io::Error::other("the staged file changed while reading"));
    }
    Ok(bytes)
}

fn host_file(target: &Path) -> io::Result<Option<HostFile>> {
    let metadata = match fs::symlink_metadata(target) {
        Ok(metadata) if metadata.is_file() => metadata,
        Ok(_) => {
            return Err(io::Error::other(format!(
                "{} is not a regular file",
                target.display()
            )));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    if metadata.len() > path::MAX_FILE_BYTES {
        return Err(io::Error::other("file exceeds the one MiB limit"));
    }
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    let file: File = options.open(target)?;
    let opened = file.metadata()?;
    if EntryIdentity::of(&opened) != EntryIdentity::of(&metadata) {
        return Err(conflict(&target.display().to_string()));
    }
    let mut bytes = Vec::new();
    file.take(path::MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > path::MAX_FILE_BYTES_USIZE {
        return Err(io::Error::other("file exceeds the one MiB limit"));
    }
    Ok(Some(HostFile {
        state: FileState::new(&opened, &bytes),
        bytes,
    }))
}

fn verify_file(target: &Path, expected: &FileState, relative: &str) -> io::Result<()> {
    if host_file(target)?.is_none_or(|file| file.state != *expected) {
        return Err(conflict(relative));
    }
    Ok(())
}

fn conflict(relative: &str) -> io::Error {
    io::Error::other(format!("{relative} changed after approval"))
}

pub(super) fn unapproved(relative: &str) -> io::Error {
    io::Error::other(format!("{relative} has unapproved AgentFS changes"))
}

#[cfg(test)]
#[path = "../test/agentfs_apply.rs"]
mod tests;
