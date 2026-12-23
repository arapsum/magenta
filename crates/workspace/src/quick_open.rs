//! A bounded path inventory. Only opening a result reads the chosen document.
use crate::path;
use ignore::WalkBuilder;
use magenta_core::WorkspaceFiles;
use std::{io, path::Path};

pub(super) const MAX_FILES: usize = 8192;
const MAX_VISITS: usize = 32_768;
const MAX_PATH_BYTES: usize = 2 * 1024 * 1024;

pub fn file_paths(root: &Path) -> io::Result<WorkspaceFiles> {
    collect_paths(root, MAX_FILES, |_| true, || false)
}

pub(super) fn collect_paths(
    root: &Path,
    limit: usize,
    mut include: impl FnMut(&Path) -> bool,
    cancelled: impl Fn() -> bool,
) -> io::Result<WorkspaceFiles> {
    let canonical = path::canonical_root(root)?;
    if canonical != root {
        return Err(io::Error::other("project location changed"));
    }
    let mut result = WorkspaceFiles::default();
    let mut bytes = 0;
    let walker = WalkBuilder::new(root)
        .standard_filters(true)
        .require_git(false)
        .parents(false)
        .follow_links(false)
        .filter_entry(|entry| {
            let name = entry.file_name();
            !name.as_encoded_bytes().starts_with(b".")
                && !name
                    .to_str()
                    .is_some_and(|name| path::protected(&name.to_ascii_lowercase()))
                && !(entry.file_type().is_some_and(|kind| kind.is_dir())
                    && matches!(
                        name.to_str(),
                        Some("node_modules" | "target" | "__pycache__")
                    ))
        })
        .build();
    for (visited, item) in walker.enumerate() {
        if cancelled() {
            return Err(io::ErrorKind::Interrupted.into());
        }
        if visited >= MAX_VISITS {
            result.incomplete = true;
            break;
        }
        let Ok(entry) = item else {
            result.incomplete = true;
            continue;
        };
        result.incomplete |= entry.error().is_some();
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let Some(relative) = entry.path().strip_prefix(root).ok().and_then(Path::to_str) else {
            result.incomplete = true;
            continue;
        };
        if path::protected_target(root, relative, entry.path())
            || path::validate_relative(relative).is_err()
            || relative.chars().any(char::is_control)
            || !include(Path::new(relative))
        {
            continue;
        }
        bytes += relative.len();
        if result.paths.len() >= limit || bytes > MAX_PATH_BYTES {
            result.incomplete = true;
            break;
        }
        result.paths.push(relative.to_owned());
    }
    result.paths.sort_unstable();
    Ok(result)
}

#[cfg(test)]
#[path = "../test/quick_open.rs"]
mod tests;
