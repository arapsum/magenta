use std::{
    path::Path,
    process::{Command, Output},
    str,
};

use magenta_core::{
    RepositoryBranchChanges, RepositoryBranchComparison, RepositoryBranchDiff,
    RepositoryBranchFile, RepositoryChangeKind, RepositoryError, RepositoryErrorKind,
};

use super::{
    MAX_DIFF_FILE_BYTES, error, git_output, isolated_git::local_git, other, path_from_git_bytes,
    repository_root, success, validate_path,
};

pub(super) fn local_branches(root: &Path) -> Result<Vec<String>, RepositoryError> {
    repository_root(root)?;
    let output = success(git(
        root,
        &[
            "for-each-ref",
            "--sort=refname",
            "--format=%(refname)",
            "refs/heads/",
        ],
    )?)?;
    Ok(output
        .stdout
        .split(|byte| *byte == b'\n')
        .filter_map(|name| str::from_utf8(name).ok()?.strip_prefix("refs/heads/"))
        .map(str::to_owned)
        .collect())
}

pub(super) fn branch_changes(
    root: &Path,
    base: &str,
) -> Result<RepositoryBranchChanges, RepositoryError> {
    repository_root(root)?;
    let base_ref = format!("refs/heads/{base}");
    if !git(root, &["check-ref-format", &base_ref])?
        .status
        .success()
    {
        return Err(error(
            RepositoryErrorKind::Other,
            "Select a valid local base branch.",
        ));
    }
    let base_oid = commit_oid(
        root,
        &base_ref,
        "The selected local base branch is unavailable.",
    )?;
    let head_oid = commit_oid(root, "HEAD", "HEAD does not point to a commit.")?;
    let merge_base = git(root, &["merge-base", &base_oid, &head_oid])?;
    if merge_base.status.code() == Some(1) {
        return Err(error(
            RepositoryErrorKind::Other,
            "HEAD and the selected base branch have no common commit.",
        ));
    }
    let merge_base_oid = parse_oid(&success(merge_base)?.stdout)?;
    let mut command = comparison_command(root);
    let output = success(git_output(command.args([
        "--name-status",
        "-z",
        &merge_base_oid,
        &head_oid,
        "--",
    ]))?)?;
    let mut files = parse_changes(&output.stdout)?;
    files.sort_by(|left, right| left.path.cmp(&right.path));

    Ok(RepositoryBranchChanges {
        comparison: RepositoryBranchComparison {
            base: base.to_owned(),
            base_oid,
            head_oid,
            merge_base_oid,
        },
        files,
    })
}

pub(super) fn branch_diff(
    root: &Path,
    comparison: &RepositoryBranchComparison,
    file: &RepositoryBranchFile,
) -> Result<RepositoryBranchDiff, RepositoryError> {
    repository_root(root)?;
    validate_path(&file.path)?;
    if let Some(original) = &file.original_path {
        validate_path(original)?;
    }
    if !is_oid(&comparison.merge_base_oid) || !is_oid(&comparison.head_oid) {
        return Err(error(
            RepositoryErrorKind::Other,
            "Refresh the branch comparison to load its commits.",
        ));
    }

    let mut command = comparison_command(root);
    command.args([
        "--patch",
        "--raw",
        "-z",
        "--line-prefix=",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--submodule=short",
        &comparison.merge_base_oid,
        &comparison.head_oid,
        "--",
    ]);
    command.arg(&file.path).args(&file.original_path);
    let output = success(git_output(&mut command)?)?;

    let Some((records, patch)) = split_patch(&output.stdout) else {
        return Err(error(
            RepositoryErrorKind::Other,
            "The selected file is missing from the comparison. Refresh the branch changes.",
        ));
    };
    let files = parse_changes(records)?;
    let file_index = files
        .iter()
        .position(|candidate| candidate == file)
        .ok_or_else(invalid_change)?;

    let text = String::from_utf8_lossy(patch);
    let mut starts = std::iter::once(0).chain(
        text.match_indices("\ndiff --git ")
            .map(|(index, _)| index + 1),
    );
    let start = starts.nth(file_index).ok_or_else(invalid_change)?;
    let end = starts.next().unwrap_or(text.len());
    let text = &text[start..end];

    if text.len() as u64 > MAX_DIFF_FILE_BYTES {
        return Ok(RepositoryBranchDiff::Oversized);
    }
    if text.lines().any(|line| line.starts_with("Binary files ")) {
        return Ok(RepositoryBranchDiff::Binary);
    }
    Ok(RepositoryBranchDiff::Text(text.to_owned()))
}

fn split_patch(bytes: &[u8]) -> Option<(&[u8], &[u8])> {
    // Raw Git records identify paths losslessly. A literal pathspec can also
    // match descendants when a file or directory replaced another entry.
    let boundary = bytes.windows(2).position(|pair| pair == [0, 0])?;
    Some((&bytes[..boundary], &bytes[boundary + 2..]))
}

fn comparison_git(root: &Path) -> Command {
    let mut command = local_git(root);
    // Honor repository trust settings while keeping object reads local.
    command
        .env_remove("GIT_CONFIG_NOSYSTEM")
        .env_remove("GIT_CONFIG_GLOBAL");
    command
}

fn git(root: &Path, args: &[&str]) -> Result<Output, RepositoryError> {
    git_output(comparison_git(root).args(args))
}

fn comparison_command(root: &Path) -> Command {
    let mut command = comparison_git(root);
    command.args([
        "--literal-pathspecs",
        "diff",
        "--no-ext-diff",
        "--no-textconv",
        "--no-color",
        "--no-relative",
        "--ignore-submodules=none",
        "--find-renames",
    ]);
    command
}

fn commit_oid(root: &Path, reference: &str, unavailable: &str) -> Result<String, RepositoryError> {
    let output = git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--end-of-options",
            &format!("{reference}^{{commit}}"),
        ],
    )?;
    if !output.status.success() {
        return Err(error(RepositoryErrorKind::Other, unavailable));
    }
    parse_oid(&output.stdout)
}

fn is_oid(oid: &str) -> bool {
    matches!(oid.len(), 40 | 64) && oid.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn parse_oid(bytes: &[u8]) -> Result<String, RepositoryError> {
    let oid = str::from_utf8(bytes).map_err(other)?.trim();
    if !is_oid(oid) {
        return Err(error(
            RepositoryErrorKind::Other,
            "Git returned an invalid object ID.",
        ));
    }
    Ok(oid.to_owned())
}

fn parse_changes(bytes: &[u8]) -> Result<Vec<RepositoryBranchFile>, RepositoryError> {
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
            .and_then(|field| field.first());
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
        files.push(RepositoryBranchFile {
            path,
            original_path,
            kind,
        });
    }

    Ok(files)
}

fn parse_path(field: Option<&[u8]>) -> Result<std::path::PathBuf, RepositoryError> {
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
        "Git returned an invalid branch change record.",
    )
}

#[cfg(test)]
#[path = "../../test/repository_branches.rs"]
mod tests;
