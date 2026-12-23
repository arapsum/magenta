use std::{path::PathBuf, process::Command};

use magenta_core::{
    RepositoryBranchDiff, RepositoryBranchFile, RepositoryChangeKind, RepositoryError,
    RepositoryErrorKind,
};

use super::{MAX_DIFF_FILE_BYTES, error, git_output, path_from_git_bytes, success, validate_path};

pub(super) const OPTIONS: &[&str] = &[
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--no-relative",
    "--ignore-submodules=none",
    "--find-renames",
];

struct ChangeRecord {
    file: RepositoryBranchFile,
    patch_count: usize,
}

pub(super) fn files(
    command: &mut Command,
    revisions: &[&str],
) -> Result<Vec<RepositoryBranchFile>, RepositoryError> {
    let output = success(git_output(
        command
            .args(["--name-status", "-z"])
            .args(revisions)
            .arg("--"),
    )?)?;
    let mut files = parse_changes(&output.stdout)?
        .into_iter()
        .map(|record| record.file)
        .collect::<Vec<_>>();
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(files)
}

pub(super) fn file_diff(
    command: &mut Command,
    revisions: &[&str],
    file: &RepositoryBranchFile,
) -> Result<RepositoryBranchDiff, RepositoryError> {
    validate_path(&file.path)?;
    if let Some(original) = &file.original_path {
        validate_path(original)?;
    }
    let output = success(git_output(
        command
            .args([
                "--patch",
                "--raw",
                "-z",
                "--line-prefix=",
                "--src-prefix=a/",
                "--dst-prefix=b/",
                "--submodule=short",
            ])
            .args(revisions)
            .arg("--")
            .arg(&file.path)
            .args(&file.original_path),
    )?)?;

    // A literal pathspec can still match descendants. The raw records let us
    // identify the requested file before handing its patch to the UI.
    let boundary = output
        .stdout
        .windows(2)
        .position(|pair| pair == [0, 0])
        .ok_or_else(missing_change)?;
    let records = parse_changes(&output.stdout[..boundary])?;
    let file_index = records
        .iter()
        .position(|record| record.file == *file)
        .ok_or_else(missing_change)?;
    let start_index = records[..file_index]
        .iter()
        .map(|record| record.patch_count)
        .sum::<usize>();

    let patch = &output.stdout[boundary + 2..];
    let mut starts = std::iter::once(0).chain(
        patch
            .split_inclusive(|byte| *byte == b'\n')
            .scan(0, |offset, line| {
                let start = *offset;
                *offset += line.len();
                Some((start, line))
            })
            .skip(1)
            .filter_map(|(start, line)| line.starts_with(b"diff --git ").then_some(start)),
    );
    let start = starts.nth(start_index).ok_or_else(invalid_change)?;
    let end = starts
        .nth(records[file_index].patch_count - 1)
        .unwrap_or(patch.len());
    let patch = &patch[start..end];
    if patch.len() as u64 > MAX_DIFF_FILE_BYTES {
        return Ok(RepositoryBranchDiff::Oversized);
    }
    if patch
        .split(|byte| *byte == b'\n')
        .any(|line| line.starts_with(b"Binary files ") || line == b"GIT binary patch")
    {
        return Ok(RepositoryBranchDiff::Binary);
    }
    Ok(RepositoryBranchDiff::Text(
        String::from_utf8_lossy(patch).into_owned(),
    ))
}

fn parse_changes(bytes: &[u8]) -> Result<Vec<ChangeRecord>, RepositoryError> {
    let mut fields = bytes.split(|byte| *byte == 0).peekable();
    let mut files = Vec::new();

    while let Some(status) = fields.next() {
        if status.is_empty() && fields.peek().is_none() {
            break;
        }
        // --raw adds mode and object IDs before the same status code.
        let code = status
            .rsplit(|byte| *byte == b' ')
            .next()
            .and_then(|field| field.first().copied());
        let kind = match code {
            Some(b'A') => RepositoryChangeKind::Added,
            Some(b'D') => RepositoryChangeKind::Deleted,
            Some(b'M' | b'T') => RepositoryChangeKind::Modified,
            Some(b'R') => RepositoryChangeKind::Renamed,
            _ => return Err(invalid_change()),
        };
        let first_path = parse_path(fields.next())?;
        let (original_path, path) = if kind == RepositoryChangeKind::Renamed {
            (Some(first_path), parse_path(fields.next())?)
        } else {
            (None, first_path)
        };
        files.push(ChangeRecord {
            file: RepositoryBranchFile {
                path,
                original_path,
                kind,
            },
            // Git emits a deletion and addition patch for one type change.
            patch_count: if code == Some(b'T') { 2 } else { 1 },
        });
    }

    Ok(files)
}

fn parse_path(field: Option<&[u8]>) -> Result<PathBuf, RepositoryError> {
    let bytes = field
        .filter(|bytes| !bytes.is_empty())
        .ok_or_else(invalid_change)?;
    let path = path_from_git_bytes(bytes)?;
    validate_path(&path)?;
    Ok(path)
}

fn invalid_change() -> RepositoryError {
    error(
        RepositoryErrorKind::Other,
        "Git returned an invalid committed change record.",
    )
}

fn missing_change() -> RepositoryError {
    error(
        RepositoryErrorKind::Other,
        "The selected file is missing from these changes.",
    )
}
