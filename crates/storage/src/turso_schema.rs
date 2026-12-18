use std::{
    fs,
    io::{BufRead as _, BufReader, ErrorKind, Write as _},
    path::Path,
};

use magenta_core::StorageErrorKind;
use rusqlite::{Connection, OpenFlags, OptionalExtension as _};

use crate::{Result, database_error, failure, unavailable};

const SIDECARS: &[&str] = &["-wal", "-journal"];

pub(crate) fn inspect<T>(
    path: &Path,
    read: impl FnOnce(&Connection) -> Result<T>,
) -> Result<Option<T>> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.len() == 0 => return Ok(None),
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(unavailable(error)),
    }

    // SQLite's ordinary read-only mode can create shared-memory sidecars. A
    // private copy is needed to consult pending journal data without doing so.
    let has_journal = SIDECARS.iter().try_fold(false, |found, suffix| {
        fs::metadata(sidecar(path, suffix)).map_or_else(
            |error| {
                if error.kind() == ErrorKind::NotFound {
                    Ok(found)
                } else {
                    Err(unavailable(error))
                }
            },
            |metadata| Ok(found || metadata.len() > 0),
        )
    })?;
    if has_journal {
        let snapshot = tempfile::tempdir().map_err(unavailable)?;
        let copy = snapshot.path().join("snapshot.db");
        copy_database(path, &copy, false)?;
        let connection = Connection::open(copy).map_err(database_error)?;
        read(&connection).map(Some)
    } else {
        let mut uri = String::from("file:");
        for byte in path.as_os_str().as_encoded_bytes() {
            use std::fmt::Write as _;
            write!(&mut uri, "%{byte:02X}").expect("writing a String cannot fail");
        }
        uri.push_str("?immutable=1");
        let connection = Connection::open_with_flags(
            &uri,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
        )
        .map_err(database_error)?;
        read(&connection).map(Some)
    }
}

pub(crate) fn version(connection: &Connection, component: &str) -> Result<i64> {
    // Allow inspection of the older messages schema with an orphaned autoindex.
    connection
        .pragma_update(None, "writable_schema", true)
        .map_err(database_error)?;
    let has_metadata: bool = connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema \
             WHERE type='table' AND name='_magenta_schema')",
            (),
            |row| row.get(0),
        )
        .map_err(database_error)?;
    if !has_metadata {
        return Ok(0);
    }
    connection
        .query_row(
            "SELECT version FROM _magenta_schema WHERE component=?1",
            [component],
            |row| row.get(0),
        )
        .optional()
        .map(|version| version.unwrap_or_default())
        .map_err(database_error)
}

pub(crate) fn copy_database(source: &Path, destination: &Path, verify: bool) -> Result<()> {
    copy_file(source, destination, verify).map_err(unavailable)?;
    for suffix in SIDECARS {
        let source = sidecar(source, suffix);
        match fs::metadata(&source) {
            Ok(metadata) if metadata.len() > 0 => {
                copy_file(&source, &sidecar(destination, suffix), verify).map_err(unavailable)?;
            }
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(unavailable(error)),
        }
    }
    Ok(())
}

fn sidecar(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut path = path.as_os_str().to_owned();
    path.push(suffix);
    path.into()
}

fn copy_file(source: &Path, destination: &Path, verify: bool) -> std::io::Result<()> {
    let mut input = BufReader::new(fs::File::open(source)?);
    let mut output = fs::File::create_new(destination)?;
    std::io::copy(&mut input, &mut output)?;
    output.flush()?;
    if verify {
        output.sync_all()?;
        verify_copy(source, destination)?;
    }
    Ok(())
}

fn verify_copy(source: &Path, copy: &Path) -> std::io::Result<()> {
    let mut original = BufReader::new(fs::File::open(source)?);
    let mut copy = BufReader::new(fs::File::open(copy)?);
    loop {
        let bytes = original.fill_buf()?;
        let copied = copy.fill_buf()?;
        if bytes != copied {
            return Err(std::io::Error::other("database backup verification failed"));
        }
        let count = bytes.len();
        if count == 0 {
            return Ok(());
        }
        original.consume(count);
        copy.consume(count);
    }
}

pub(crate) fn verify_integrity(connection: &Connection) -> Result<()> {
    let result: String = connection
        .pragma_query_value(None, "integrity_check", |row| row.get(0))
        .map_err(database_error)?;
    if result == "ok" {
        Ok(())
    } else {
        Err(failure(
            StorageErrorKind::InvalidData,
            "database integrity verification failed",
        ))
    }
}
