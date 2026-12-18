use std::{collections::HashSet, io, path::Component};

use serde::{Deserialize, Serialize};
use tokio::runtime::Runtime;

use super::{EntryIdentity, Session, StagedChanges, StagedEntry, apply, io_other};
use crate::{operations::digest, path};

const VERSION: u32 = 1;
const DELTA_ROOT_INODE: i64 = 1;

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
pub(super) enum Phase {
    Pending,
    ApplyStarted,
    Discarded,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Approval {
    version: u32,
    session_id: String,
    root: Vec<u8>,
    root_identity: EntryIdentity,
    database_identity: EntryIdentity,
    phase: Phase,
    // Store pairs so duplicate paths in damaged metadata can be rejected.
    entries: Vec<(String, StagedEntry)>,
}

pub(super) fn save(
    runtime: &Runtime,
    session: &Session,
    changes: &StagedChanges,
    phase: Phase,
) -> io::Result<()> {
    let payload = serde_json::to_string(&Approval {
        version: VERSION,
        session_id: session.id.clone(),
        root: session.root.as_os_str().as_encoded_bytes().to_vec(),
        root_identity: session.root_identity,
        database_identity: session.database_identity,
        entries: changes.clone().into_iter().collect(),
        phase,
    })?;
    runtime.block_on(async {
        let conn = session
            .filesystem
            .get_connection()
            .await
            .map_err(io_other)?;
        // The SDK may leave synchronous OFF after staging. Keep this setting
        // and the atomic approval write on the same connection.
        conn.execute("PRAGMA synchronous = FULL", ())
            .await
            .map_err(io_other)?;
        conn.execute(
            "CREATE TABLE IF NOT EXISTS magenta_review (
                id INTEGER PRIMARY KEY,
                approval TEXT NOT NULL
            )",
            (),
        )
        .await
        .map_err(io_other)?;
        conn.execute(
            "INSERT OR REPLACE INTO magenta_review (id, approval) VALUES (1, ?)",
            (payload.as_str(),),
        )
        .await
        .map_err(io_other)?;
        drop(conn);
        Ok(())
    })
}

pub(super) fn load(runtime: &Runtime, session: &Session) -> io::Result<Option<StagedChanges>> {
    let approval = runtime.block_on(async {
        let conn = session
            .filesystem
            .get_connection()
            .await
            .map_err(io_other)?;
        let mut schema = conn
            .query(
                "SELECT 1 FROM sqlite_schema WHERE type = 'table' AND name = 'magenta_review'",
                (),
            )
            .await
            .map_err(io_other)?;
        if schema.next().await.map_err(io_other)?.is_none() {
            return Ok::<_, io::Error>(None);
        }
        drop(schema);
        let mut rows = conn
            .query("SELECT approval FROM magenta_review WHERE id = 1", ())
            .await
            .map_err(io_other)?;
        let row = rows
            .next()
            .await
            .map_err(io_other)?
            .ok_or_else(invalid_approval)?;
        let payload = row.get::<String>(0).map_err(io_other)?;
        drop(rows);
        drop(conn);
        serde_json::from_str::<Approval>(&payload)
            .map(Some)
            .map_err(|_| invalid_approval())
    })?;
    let Some(approval) = approval else {
        return Ok(None);
    };
    if approval.version != VERSION
        || approval.session_id != session.id
        || approval.root != session.root.as_os_str().as_encoded_bytes()
        || approval.root_identity != session.root_identity
        || approval.database_identity != session.database_identity
    {
        return Err(invalid_approval());
    }
    match approval.phase {
        Phase::Pending => {}
        Phase::ApplyStarted => {
            return Err(io::Error::other(
                "an earlier Apply may have changed project files and this review cannot be reopened",
            ));
        }
        Phase::Discarded => return Err(io::Error::other("this AgentFS review was discarded")),
    }
    let count = approval.entries.len();
    let changes = approval.entries.into_iter().collect::<StagedChanges>();
    if changes.len() != count {
        return Err(invalid_approval());
    }
    Ok(Some(changes))
}

pub(super) fn require_current(
    runtime: &Runtime,
    session: &Session,
    changes: &StagedChanges,
) -> io::Result<()> {
    if load(runtime, session)?.as_ref() != Some(changes) {
        return Err(invalid_approval());
    }
    Ok(())
}

pub(super) fn has_delta(runtime: &Runtime, session: &Session) -> io::Result<bool> {
    runtime
        .block_on(delta_complete(session, 0))
        .map(|empty| !empty)
}

pub(super) fn validate_delta(
    runtime: &Runtime,
    session: &Session,
    changes: &StagedChanges,
) -> io::Result<()> {
    for (relative, entry) in changes {
        let relative_path = path::validate_relative(relative)?;
        if relative.contains('\0')
            || !relative_path
                .components()
                .map(|component| match component {
                    Component::Normal(name) => name.to_str(),
                    _ => None,
                })
                .eq(relative.split('/').map(Some))
            || path::protected_target(&session.root, relative, &session.root.join(relative))
            || apply::ancestors(relative)
                .any(|parent| !matches!(changes.get(parent), Some(StagedEntry::Directory(_))))
        {
            return Err(invalid_approval());
        }
        match entry {
            StagedEntry::Directory(Some(_)) => {
                let prefix = format!("{relative}/");
                if !changes
                    .range(prefix.clone()..)
                    .next()
                    .is_some_and(|(child, _)| child.starts_with(&prefix))
                {
                    return Err(invalid_approval());
                }
            }
            StagedEntry::File {
                original,
                replacement,
            } => {
                if !valid_digest(replacement)
                    || original.as_ref().is_some_and(|value| !valid_digest(value))
                {
                    return Err(invalid_approval());
                }
            }
            StagedEntry::Directory(None) => {}
        }
    }

    runtime.block_on(async {
        let filesystem = &session.filesystem.fs;
        let mut directories = vec![(DELTA_ROOT_INODE, String::new())];
        let mut inodes = HashSet::from([DELTA_ROOT_INODE]);
        while let Some((inode, directory)) = directories.pop() {
            let entries = filesystem
                .readdir_plus(inode)
                .await
                .map_err(io_other)?
                .ok_or_else(invalid_approval)?;
            for entry in entries {
                let relative = if directory.is_empty() {
                    entry.name.clone()
                } else {
                    format!("{directory}/{}", entry.name)
                };
                if entry.name.contains('/') || !inodes.insert(entry.stats.ino) {
                    return Err(apply::unapproved(&relative));
                }
                match changes.get(&relative) {
                    Some(StagedEntry::Directory(_)) if entry.stats.is_directory() => {
                        directories.push((entry.stats.ino, relative));
                    }
                    Some(StagedEntry::File { replacement, .. })
                        if entry.stats.is_file() && entry.stats.nlink == 1 =>
                    {
                        let bytes = apply::read_delta_bytes(session, &entry.stats).await?;
                        if digest(&bytes) != *replacement {
                            return Err(apply::unapproved(&relative));
                        }
                    }
                    _ => return Err(apply::unapproved(&relative)),
                }
            }
        }
        if inodes.len() - 1 != changes.len() || !delta_complete(session, changes.len()).await? {
            return Err(invalid_approval());
        }
        Ok(())
    })
}

// A directory walk alone misses whiteouts and disconnected dentries. Compare
// the number of reachable approved entries to the entire delta table.
async fn delta_complete(session: &Session, count: usize) -> io::Result<bool> {
    let conn = session
        .filesystem
        .get_connection()
        .await
        .map_err(io_other)?;
    let mut rows = conn
        .query(
            "SELECT (SELECT COUNT(*) FROM fs_dentry), EXISTS(SELECT 1 FROM fs_whiteout)",
            (),
        )
        .await
        .map_err(io_other)?;
    let row = rows
        .next()
        .await
        .map_err(io_other)?
        .ok_or_else(invalid_approval)?;
    let entries = row.get::<i64>(0).map_err(io_other)?;
    let whiteouts = row.get::<i64>(1).map_err(io_other)?;
    drop(rows);
    drop(conn);
    Ok(usize::try_from(entries) == Ok(count) && whiteouts == 0)
}

pub(super) fn check_delta_shape(
    runtime: &Runtime,
    session: &Session,
    count: usize,
) -> io::Result<()> {
    if !runtime.block_on(delta_complete(session, count))? {
        return Err(invalid_approval());
    }
    Ok(())
}

fn valid_digest(digest: &str) -> bool {
    digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn invalid_approval() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "AgentFS approval metadata does not match the review",
    )
}
