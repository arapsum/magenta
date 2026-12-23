use std::{
    fs::File,
    io::{self, Read as _},
    path::Path,
};

use crate::path;

pub fn read_document(root: &Path, relative: &str) -> io::Result<String> {
    let file_path = path::validate_relative(relative)?;
    if path::protected_target(root, relative, &root.join(file_path)) {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "protected workspace paths cannot be attached",
        ));
    }
    if path::canonical_root(root)? != root {
        return Err(io::Error::other("the project folder moved"));
    }

    let file = open_document(root, file_path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::other("the path is not a regular file"));
    }
    if metadata.len() > path::MAX_FILE_BYTES {
        return Err(io::Error::other(
            "project context files must be 1 MiB or smaller",
        ));
    }
    let mut bytes = Vec::new();
    file.take(path::MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > path::MAX_FILE_BYTES_USIZE {
        return Err(io::Error::other(
            "project context files must be 1 MiB or smaller",
        ));
    }
    if bytes.contains(&0) {
        return Err(io::Error::other("project context files must be UTF-8 text"));
    }
    String::from_utf8(bytes)
        .map_err(|_| io::Error::other("project context files must be UTF-8 text"))
}

#[cfg(unix)]
pub(super) fn open_document(root: &Path, relative: &Path) -> io::Result<File> {
    use std::path::Component;

    let dirs = root
        .components()
        .chain(relative.components())
        .filter_map(|part| {
            if let Component::Normal(name) = part {
                Some(name)
            } else {
                None
            }
        });
    let mut components = dirs.peekable();
    let mut directory = File::open("/")?;
    while let Some(component) = components.next() {
        let mut flags = libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_RDONLY;
        if components.peek().is_none() {
            return open_child(&directory, component, flags | libc::O_NONBLOCK);
        }
        flags |= libc::O_DIRECTORY;
        directory = open_child(&directory, component, flags)?;
    }
    Err(io::Error::other("expected a workspace file path"))
}

#[cfg(unix)]
fn open_child(directory: &File, name: &std::ffi::OsStr, flags: libc::c_int) -> io::Result<File> {
    use std::{
        ffi::CString,
        os::{
            fd::{AsRawFd as _, FromRawFd as _},
            unix::ffi::OsStrExt as _,
        },
    };

    let name = CString::new(name.as_bytes())?;
    // SAFETY: The directory and component stay live for the call.
    let descriptor = unsafe { libc::openat(directory.as_raw_fd(), name.as_ptr(), flags) };
    if descriptor < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat returned an owned descriptor, which File now closes.
    Ok(unsafe { File::from_raw_fd(descriptor) })
}

#[cfg(not(unix))]
pub(super) fn open_document(root: &Path, relative: &Path) -> io::Result<File> {
    let target = root.join(relative);
    if target.canonicalize()? != target {
        return Err(io::Error::other(
            "symlinks cannot be attached as project context",
        ));
    }
    let file = File::open(&target)?;
    if target.canonicalize()? != target {
        return Err(io::Error::other("the project file moved"));
    }
    Ok(file)
}

#[cfg(test)]
#[path = "../test/excerpt_files.rs"]
mod tests;
