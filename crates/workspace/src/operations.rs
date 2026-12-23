use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};

use globset::{Glob, GlobSetBuilder};
use ignore::WalkBuilder;
use magenta_core::{
    ProjectSearchCancellation, ProjectSearchQuery, ProjectSearchResults, WorkspaceAccess,
    WorkspaceBrowser, WorkspaceDocument, WorkspaceEntry, WorkspaceEntryKind, WorkspaceError,
    WorkspaceFuture, WorkspaceMutation, WorkspaceOperation, WorkspacePreview,
};
use sha2::{Digest, Sha256};

use crate::{patch::apply_unified, path};

#[derive(Clone, Copy, Debug, Default)]
pub struct LocalWorkspace;

impl WorkspaceAccess for LocalWorkspace {
    fn prepare(
        &self,
        root: PathBuf,
        operation: WorkspaceOperation,
        allow_protected: bool,
    ) -> WorkspaceFuture<WorkspacePreview> {
        Box::pin(smol::unblock(move || {
            prepare(&root, &operation, allow_protected).map_err(WorkspaceError::new)
        }))
    }

    fn commit(&self, root: PathBuf, mutation: WorkspaceMutation) -> WorkspaceFuture<String> {
        Box::pin(smol::unblock(move || {
            commit(&root, &mutation).map_err(WorkspaceError::new)
        }))
    }
}

impl WorkspaceBrowser for LocalWorkspace {
    fn canonicalize_root(&self, root: PathBuf) -> WorkspaceFuture<PathBuf> {
        Box::pin(smol::unblock(move || {
            path::canonical_root(&root).map_err(WorkspaceError::new)
        }))
    }

    fn list_directory(
        &self,
        root: PathBuf,
        relative: String,
    ) -> WorkspaceFuture<Vec<WorkspaceEntry>> {
        Box::pin(smol::unblock(move || {
            browse_directory(&root, &relative).map_err(WorkspaceError::new)
        }))
    }

    fn file_paths(&self, root: PathBuf) -> WorkspaceFuture<magenta_core::WorkspaceFiles> {
        Box::pin(smol::unblock(move || {
            crate::quick_open::file_paths(&root).map_err(WorkspaceError::new)
        }))
    }

    fn search_project(
        &self,
        root: PathBuf,
        query: ProjectSearchQuery,
        cancellation: ProjectSearchCancellation,
    ) -> WorkspaceFuture<ProjectSearchResults> {
        Box::pin(smol::unblock(move || {
            crate::project_search::search(&root, &query, &cancellation).map_err(WorkspaceError::new)
        }))
    }

    fn read_document(&self, root: PathBuf, relative: String) -> WorkspaceFuture<WorkspaceDocument> {
        Box::pin(smol::unblock(move || {
            browse_document(&root, &relative).map_err(WorkspaceError::new)
        }))
    }

    fn read_context_document(&self, root: PathBuf, relative: String) -> WorkspaceFuture<String> {
        Box::pin(smol::unblock(move || {
            crate::context::read_document(&root, &relative).map_err(WorkspaceError::new)
        }))
    }
}

fn browse_directory(root: &Path, relative: &str) -> io::Result<Vec<WorkspaceEntry>> {
    let root = path::canonical_root(root)?;
    let directory = if relative.trim().is_empty() || relative == "." {
        root.clone()
    } else {
        path::safe_path(&root, relative, true)?
    };
    if !directory.is_dir() {
        return Err(invalid("workspace browser requires a directory"));
    }

    let mut entries = Vec::new();
    for entry in WalkBuilder::new(&directory)
        .hidden(false)
        .standard_filters(true)
        .max_depth(Some(1))
        .build()
    {
        let entry = entry.map_err(|error| invalid(&error.to_string()))?;
        if entry.depth() == 0 || entry.file_name() == ".git" {
            continue;
        }
        let Some(file_type) = entry.file_type() else {
            continue;
        };
        let kind = if file_type.is_dir() {
            WorkspaceEntryKind::Directory
        } else if file_type.is_file() {
            WorkspaceEntryKind::File
        } else {
            continue;
        };
        entries.push(WorkspaceEntry {
            path: path::relative(&root, entry.path()),
            name: entry.file_name().to_string_lossy().into_owned(),
            kind,
        });
    }
    entries.sort_by(|left, right| {
        let left_rank = matches!(left.kind, WorkspaceEntryKind::File);
        let right_rank = matches!(right.kind, WorkspaceEntryKind::File);
        left_rank
            .cmp(&right_rank)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
    });
    Ok(entries)
}

fn browse_document(root: &Path, relative: &str) -> io::Result<WorkspaceDocument> {
    let root = path::canonical_root(root)?;
    let file = path::safe_path(&root, relative, true)?;
    let content = String::from_utf8(read_bounded(&file)?)
        .map_err(|_| invalid("workspace browser only supports UTF-8 text files"))?;
    Ok(WorkspaceDocument {
        path: relative.to_owned(),
        content,
        language: language_for(relative).to_owned(),
    })
}

fn language_for(path: &str) -> &'static str {
    let name = Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    match (name, extension) {
        ("CMakeLists.txt", _) | (_, "cmake") => "cmake",
        (_, "rs") => "rust",
        (_, "c" | "h") => "c",
        (_, "cc" | "cpp" | "cxx" | "hpp") => "cpp",
        (_, "sh" | "bash") => "bash",
        (_, "json") => "json",
        (_, "toml") => "toml",
        (_, "yaml" | "yml") => "yaml",
        (_, "md" | "markdown") => "markdown",
        (_, "js" | "mjs" | "cjs") => "javascript",
        (_, "ts") => "typescript",
        (_, "tsx") => "tsx",
        (_, "py") => "python",
        (_, "zig") => "zig",
        _ => "text",
    }
}

fn prepare(
    root: &Path,
    operation: &WorkspaceOperation,
    allow_protected: bool,
) -> io::Result<WorkspacePreview> {
    let root = path::canonical_root(root)?;
    match operation {
        WorkspaceOperation::ListFiles {
            path: relative,
            depth,
        } => list_files(&root, relative, *depth),
        WorkspaceOperation::SearchText {
            query,
            path: relative,
            glob,
        } => search_text(&root, query, relative, glob.as_deref()),
        WorkspaceOperation::ReadFile {
            path: relative,
            start_line,
            line_count,
        } => read_file(&root, relative, *start_line, *line_count, allow_protected),
        WorkspaceOperation::ApplyPatch {
            path: relative,
            unified_diff,
        } => apply_patch(&root, relative, unified_diff),
        WorkspaceOperation::CreateFile {
            path: relative,
            content,
        } => create_file(&root, relative, content),
        WorkspaceOperation::CreateDirectory { path: relative } => create_directory(&root, relative),
    }
}

fn list_files(root: &Path, relative: &str, depth: u8) -> io::Result<WorkspacePreview> {
    let directory = path::safe_path(root, relative, true)?;
    if !directory.is_dir() {
        return Err(invalid("list_files requires a directory"));
    }
    let mut entries = Vec::new();
    let walker = WalkBuilder::new(&directory)
        .hidden(false)
        .standard_filters(true)
        .max_depth(Some(usize::from(depth) + 1))
        .build();
    for entry in walker {
        let entry = entry.map_err(|error| invalid(&error.to_string()))?;
        if entry.depth() == 0
            || entry
                .path()
                .components()
                .any(|component| component.as_os_str() == ".git")
        {
            continue;
        }
        let suffix = if entry.file_type().is_some_and(|kind| kind.is_dir()) {
            "/"
        } else {
            ""
        };
        entries.push(format!("{}{suffix}", path::relative(root, entry.path())));
        if entries.len() >= path::MAX_LIST_ENTRIES {
            break;
        }
    }
    entries.sort_unstable();
    Ok(WorkspacePreview {
        path: relative.to_owned(),
        summary: format!("{} workspace entries", entries.len()),
        output: entries.join("\n"),
        diff: None,
        protected: false,
        mutation: None,
    })
}

fn search_text(
    root: &Path,
    query: &str,
    relative: &str,
    glob: Option<&str>,
) -> io::Result<WorkspacePreview> {
    if query.is_empty() {
        return Err(invalid("search_text requires a non-empty query"));
    }
    let directory = path::safe_path(root, relative, true)?;
    let matcher = glob
        .map(|value| {
            let mut builder = GlobSetBuilder::new();
            builder.add(Glob::new(value).map_err(|error| invalid(&error.to_string()))?);
            builder.build().map_err(|error| invalid(&error.to_string()))
        })
        .transpose()?;
    let mut results = Vec::new();
    let mut output_bytes = 0;
    let walker = WalkBuilder::new(directory)
        .hidden(false)
        .standard_filters(true)
        .build();
    'files: for entry in walker {
        let entry = entry.map_err(|error| invalid(&error.to_string()))?;
        let Some(kind) = entry.file_type() else {
            continue;
        };
        if !kind.is_file()
            || entry
                .path()
                .components()
                .any(|component| component.as_os_str() == ".git")
        {
            continue;
        }
        let relative_path = path::relative(root, entry.path());
        if matcher
            .as_ref()
            .is_some_and(|set| !set.is_match(&relative_path))
            || path::protected_target(root, &relative_path, entry.path())
        {
            continue;
        }
        let metadata = fs::metadata(entry.path())?;
        if metadata.len() > path::MAX_FILE_BYTES {
            continue;
        }
        let content = String::from_utf8(read_bounded(entry.path())?)
            .map_err(|_| invalid("search only supports UTF-8 text files"))?;
        for (line_number, line) in content.lines().enumerate() {
            if line.contains(query) {
                let result = format!("{relative_path}:{}:{}", line_number + 1, line.trim());
                output_bytes += result.len() + usize::from(!results.is_empty());
                if output_bytes > path::MAX_SEARCH_OUTPUT_BYTES {
                    break 'files;
                }
                results.push(result);
                if results.len() >= path::MAX_SEARCH_RESULTS {
                    break 'files;
                }
            }
        }
    }
    Ok(WorkspacePreview {
        path: relative.to_owned(),
        summary: format!("{} search matches", results.len()),
        output: results.join("\n"),
        diff: None,
        protected: false,
        mutation: None,
    })
}

fn read_file(
    root: &Path,
    relative: &str,
    start_line: Option<u32>,
    line_count: Option<u32>,
    allow_protected: bool,
) -> io::Result<WorkspacePreview> {
    let file = path::safe_path(root, relative, true)?;
    if !file.is_file() {
        return Err(invalid("read_file requires a regular file"));
    }
    if path::protected_target(root, relative, &file) && !allow_protected {
        return Ok(protected_read(relative));
    }
    read_preview(relative, read_bounded(&file)?, start_line, line_count)
}

pub fn protected_read(relative: &str) -> WorkspacePreview {
    WorkspacePreview {
        path: relative.to_owned(),
        summary: "protected file requires approval".into(),
        output: String::new(),
        diff: None,
        protected: true,
        mutation: None,
    }
}

fn read_bounded(path: &Path) -> io::Result<Vec<u8>> {
    if !fs::metadata(path)?.is_file() {
        return Err(invalid("the path is not a regular file"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(path::MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)?;
    validate_file_size(bytes.len())?;
    Ok(bytes)
}

pub fn read_preview(
    relative: &str,
    bytes: Vec<u8>,
    start_line: Option<u32>,
    line_count: Option<u32>,
) -> io::Result<WorkspacePreview> {
    let content = String::from_utf8(bytes)
        .map_err(|_| invalid("read_file only supports UTF-8 text files"))?;
    let first = usize::try_from(start_line.unwrap_or(1).max(1) - 1)
        .map_err(|_| invalid("invalid start line"))?;
    let count =
        usize::try_from(line_count.unwrap_or(1_000)).map_err(|_| invalid("invalid line count"))?;
    let mut output = String::new();
    for (index, line) in content.lines().skip(first).take(count).enumerate() {
        if output.len() + line.len() + usize::from(index > 0) > path::MAX_READ_OUTPUT_BYTES {
            return Err(invalid(
                "requested file range exceeds the 256 KiB response limit",
            ));
        }
        if index > 0 {
            output.push('\n');
        }
        output.push_str(line);
    }
    Ok(WorkspacePreview {
        path: relative.to_owned(),
        summary: format!("read {relative}"),
        output,
        diff: None,
        protected: false,
        mutation: None,
    })
}

fn apply_patch(root: &Path, relative: &str, unified_diff: &str) -> io::Result<WorkspacePreview> {
    validate_patch_size(unified_diff)?;
    let file = path::mutation_target(root, relative, true)?;
    patch_preview(relative, read_bounded(&file)?, unified_diff)
}

pub fn validate_patch_size(unified_diff: &str) -> io::Result<()> {
    if unified_diff.len() > path::MAX_PATCH_BYTES {
        return Err(invalid("patch exceeds the 256 KiB limit"));
    }
    Ok(())
}

pub fn validate_file_size(size: usize) -> io::Result<()> {
    if size > path::MAX_FILE_BYTES_USIZE {
        return Err(invalid("file exceeds the one MiB limit"));
    }
    Ok(())
}

pub fn patch_preview(
    relative: &str,
    bytes: Vec<u8>,
    unified_diff: &str,
) -> io::Result<WorkspacePreview> {
    let source =
        String::from_utf8(bytes).map_err(|_| invalid("patch only supports UTF-8 text files"))?;
    let replacement = apply_unified(&source, unified_diff)?;
    validate_file_size(replacement.len())?;
    let digest = digest(source.as_bytes());
    Ok(WorkspacePreview {
        path: relative.to_owned(),
        summary: format!("proposed patch for {relative}"),
        output: String::new(),
        diff: Some(display_diff(relative, &source, &replacement)),
        protected: false,
        mutation: Some(WorkspaceMutation {
            path: relative.to_owned(),
            expected_digest: Some(digest),
            replacement: replacement.into_bytes(),
            creates_file: false,
            creates_directory: false,
        }),
    })
}

fn create_file(root: &Path, relative: &str, content: &str) -> io::Result<WorkspacePreview> {
    validate_file_size(content.len())?;
    let file = path::mutation_target(root, relative, false)?;
    if file.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "file already exists",
        ));
    }
    Ok(WorkspacePreview {
        path: relative.to_owned(),
        summary: format!("proposed new file {relative}"),
        output: String::new(),
        diff: Some(display_diff(relative, "", content)),
        protected: false,
        mutation: Some(WorkspaceMutation {
            path: relative.to_owned(),
            expected_digest: None,
            replacement: content.as_bytes().to_vec(),
            creates_file: true,
            creates_directory: false,
        }),
    })
}

fn create_directory(root: &Path, relative: &str) -> io::Result<WorkspacePreview> {
    let directory = path::mutation_target(root, relative, false)?;
    if directory.exists() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "path already exists",
        ));
    }
    Ok(WorkspacePreview {
        path: relative.to_owned(),
        summary: format!("proposed new directory {relative}"),
        output: String::new(),
        diff: None,
        protected: false,
        mutation: Some(WorkspaceMutation {
            path: relative.to_owned(),
            expected_digest: None,
            replacement: Vec::new(),
            creates_file: false,
            creates_directory: true,
        }),
    })
}

fn commit(root: &Path, mutation: &WorkspaceMutation) -> io::Result<String> {
    let root = path::canonical_root(root)?;
    validate_file_size(mutation.replacement.len())?;
    let mut file = path::mutation_target(
        &root,
        &mutation.path,
        !mutation.creates_file && !mutation.creates_directory,
    )?;
    if mutation.creates_directory {
        if file.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "directory already exists",
            ));
        }
        fs::create_dir_all(&file)?;
        return Ok(format!("created directory {}", mutation.path));
    }
    if mutation.creates_file {
        let parent = file
            .parent()
            .ok_or_else(|| invalid("destination has no parent"))?;
        fs::create_dir_all(parent)?;
        file = path::mutation_target(&root, &mutation.path, false)?;
        if file.exists() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "file appeared after approval",
            ));
        }
    } else {
        let current = read_bounded(&file)?;
        if mutation.expected_digest.as_deref() != Some(digest(&current).as_str()) {
            return Err(invalid("file changed after the proposal was prepared"));
        }
    }
    let parent = file
        .parent()
        .ok_or_else(|| invalid("destination has no parent"))?;
    let temporary = tempfile::NamedTempFile::new_in(parent)?;
    fs::write(temporary.path(), &mutation.replacement)?;
    temporary.as_file().sync_all()?;
    let action = if mutation.creates_file {
        temporary
            .persist_noclobber(&file)
            .map_err(io::Error::from)?;
        "created"
    } else {
        temporary.persist(&file).map_err(io::Error::from)?;
        "updated"
    };
    Ok(format!("{action} {}", mutation.path))
}

pub fn display_diff(path: &str, before: &str, after: &str) -> String {
    let mut diff = format!("--- a/{path}\n+++ b/{path}\n@@\n");
    for line in before.lines() {
        diff.push('-');
        diff.push_str(line);
        diff.push('\n');
    }
    for line in after.lines() {
        diff.push('+');
        diff.push_str(line);
        diff.push('\n');
    }
    diff
}

pub fn digest(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
#[path = "../test/operations.rs"]
mod tests;
