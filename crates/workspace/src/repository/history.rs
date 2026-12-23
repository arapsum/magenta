use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use magenta_core::{
    RepositoryBranchDiff, RepositoryBranchFile, RepositoryCommitChanges, RepositoryCommitHistory,
    RepositoryCommitSummary, RepositoryError, RepositoryErrorKind, Timestamp,
};

use super::{
    command_error_kind, committed_diff, error, git_output, git_path, is_oid,
    isolated_git::{IsolatedGit, local_git},
    other, parse_oid, success, validate_path,
};

const RECENT_COMMITS: usize = 100;

pub(super) fn history(
    root: &Path,
    path: Option<&Path>,
) -> Result<RepositoryCommitHistory, RepositoryError> {
    let root = project_root(root)?;
    if let Some(path) = path {
        validate_path(path)?;
        if path.file_name().is_none() || path.as_os_str().as_encoded_bytes().contains(&0) {
            return Err(error(
                RepositoryErrorKind::InvalidPath,
                "Choose a file in this project.",
            ));
        }
    }
    let head_oid = resolve_head(&root)?;
    let mut commits = if let Some(oid) = &head_oid {
        let reader = reader(&root)?;
        let mut log = log_command(&reader, oid);
        log.args(["--date-order", "--max-count"])
            .arg((RECENT_COMMITS + 1).to_string());
        if let Some(path) = path {
            log.args(["--find-renames", "--follow", oid, "--"])
                .arg(path);
        } else {
            log.args(["--no-follow", oid, "--"]);
        }
        read_summaries(&success(git_output(&mut log)?)?.stdout)?
    } else {
        Vec::new()
    };
    let has_more = commits.len() > RECENT_COMMITS;
    commits.truncate(RECENT_COMMITS);
    Ok(RepositoryCommitHistory {
        head_oid,
        commits,
        has_more,
    })
}

pub(super) fn changes(root: &Path, oid: &str) -> Result<RepositoryCommitChanges, RepositoryError> {
    let root = project_root(root)?;
    let reader = reader(&root)?;
    let parent_oid = first_parent(&reader, oid)?;
    let output = success(git_output(log_command(&reader, oid).args([
        "--no-follow",
        "--max-count=1",
        oid,
        "--",
    ]))?)?;
    let commit = read_summaries(&output.stdout)?
        .pop()
        .ok_or_else(invalid_commit)?;
    let files = committed_diff::files(
        &mut diff_command(&reader, oid),
        &comparison_revisions(oid, parent_oid.as_deref()),
    )?;
    Ok(RepositoryCommitChanges {
        commit,
        parent_oid,
        files,
    })
}

pub(super) fn diff(
    root: &Path,
    oid: &str,
    file: &RepositoryBranchFile,
) -> Result<RepositoryBranchDiff, RepositoryError> {
    let root = project_root(root)?;
    let reader = reader(&root)?;
    let parent_oid = first_parent(&reader, oid)?;
    committed_diff::file_diff(
        &mut diff_command(&reader, oid),
        &comparison_revisions(oid, parent_oid.as_deref()),
        file,
    )
}

fn project_root(root: &Path) -> Result<PathBuf, RepositoryError> {
    let selected = root.canonicalize().map_err(other)?;
    let discovered = git(&selected, &["rev-parse", "--show-toplevel"])?;
    if !discovered.status.success() {
        return Err(command_error_kind(
            &discovered,
            RepositoryErrorKind::NotRepository,
        ));
    }
    if git_path(&discovered.stdout)?
        .canonicalize()
        .map_err(other)?
        != selected
    {
        return Err(error(
            RepositoryErrorKind::WorkspaceIsNotRepositoryRoot,
            "Open the Git repository root as a project.",
        ));
    }
    Ok(selected)
}

fn resolve_head(root: &Path) -> Result<Option<String>, RepositoryError> {
    let head = git(root, &["rev-parse", "--verify", "--quiet", "HEAD"])?;
    if head.status.success() {
        return parse_oid(&head.stdout).map(Some);
    }
    let target = git(root, &["symbolic-ref", "--quiet", "HEAD"])?;
    if target.status.success() {
        let reference = git_path(&target.stdout)?;
        let exists = git_output(
            history_git(root)
                .args(["show-ref", "--verify", "--quiet"])
                .arg(reference),
        )?;
        if exists.status.code() == Some(1) {
            return Ok(None);
        }
    }
    Err(command_error_kind(
        &head,
        RepositoryErrorKind::HeadUnavailable,
    ))
}

fn reader(root: &Path) -> Result<IsolatedGit, RepositoryError> {
    let common_dir = success(git(
        root,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )?)?;
    let common_dir = git_path(&common_dir.stdout)?;
    let format = success(git(root, &["rev-parse", "--show-object-format"])?)?;
    let format = std::str::from_utf8(&format.stdout)
        .map_err(other)?
        .trim_end();
    let control = IsolatedGit::with_object_format(&common_dir, format)?;
    match fs::copy(common_dir.join("shallow"), control.path().join("shallow")) {
        Ok(_) => {}
        Err(source) if source.kind() == io::ErrorKind::NotFound => {}
        Err(source) => return Err(other(source)),
    }
    Ok(control)
}

fn first_parent(reader: &IsolatedGit, oid: &str) -> Result<Option<String>, RepositoryError> {
    if !is_oid(oid) {
        return Err(invalid_commit());
    }
    let kind = success(git_output(
        reader.object_command().args(["cat-file", "-t", oid]),
    )?)?;
    if kind.stdout != b"commit\n" {
        return Err(invalid_commit());
    }
    // The object header preserves the actual parent at a shallow boundary
    // and bypasses any local graft configuration.
    let object = success(git_output(
        reader.object_command().args(["cat-file", "commit", oid]),
    )?)?;
    object
        .stdout
        .split(|byte| *byte == b'\n')
        .take_while(|line| !line.is_empty())
        .find_map(|line| line.strip_prefix(b"parent "))
        .map(parse_oid)
        .transpose()
}

fn comparison_revisions<'a>(oid: &'a str, parent: Option<&'a str>) -> [&'a str; 2] {
    [parent.unwrap_or("--root"), oid]
}

fn history_git(root: &Path) -> Command {
    let mut command = local_git(root);
    // Honor Git's repository trust settings for the initial discovery.
    command
        .env_remove("GIT_CONFIG_NOSYSTEM")
        .env_remove("GIT_CONFIG_GLOBAL");
    command
}

fn git(root: &Path, args: &[&str]) -> Result<Output, RepositoryError> {
    git_output(history_git(root).args(args))
}

fn tree_reader(reader: &IsolatedGit, oid: &str) -> Command {
    let mut command = reader.object_command();
    command
        .env("GIT_ATTR_NOSYSTEM", "1")
        .env("GIT_ATTR_SOURCE", oid)
        .arg("--literal-pathspecs");
    command
}

fn log_command(reader: &IsolatedGit, oid: &str) -> Command {
    let mut command = tree_reader(reader, oid);
    command.args([
        "log",
        "--no-show-signature",
        "--no-use-mailmap",
        "--no-notes",
        "--no-decorate",
        "--no-patch",
        "--no-ext-diff",
        "--no-textconv",
        "--no-abbrev-commit",
        "--no-color",
        "--encoding=UTF-8",
        "-z",
        "--format=%H%x00%an%x00%ae%x00%at%x00%s%x00%B",
    ]);
    command
}

fn diff_command(reader: &IsolatedGit, oid: &str) -> Command {
    let mut command = tree_reader(reader, oid);
    command
        .args(["diff-tree", "-r", "--no-commit-id"])
        .args(committed_diff::OPTIONS);
    command
}

fn read_summaries(bytes: &[u8]) -> Result<Vec<RepositoryCommitSummary>, RepositoryError> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let records = bytes
        .strip_suffix(b"\0")
        .ok_or_else(invalid_log)?
        .split(|byte| *byte == 0)
        .collect::<Vec<_>>();
    records
        .chunks(6)
        .map(|record| {
            let [oid, author, email, date, summary, message] = record else {
                return Err(invalid_log());
            };
            let authored_at = std::str::from_utf8(date)
                .map_err(other)?
                .parse::<i64>()
                .map_err(other)?
                .checked_mul(1000)
                .ok_or_else(invalid_log)?;
            Ok(RepositoryCommitSummary {
                oid: parse_oid(oid)?,
                author: String::from_utf8_lossy(author).into_owned(),
                author_email: String::from_utf8_lossy(email).into_owned(),
                authored_at: Timestamp(authored_at),
                summary: String::from_utf8_lossy(summary).into_owned(),
                message: String::from_utf8_lossy(message).into_owned(),
            })
        })
        .collect()
}

fn invalid_commit() -> RepositoryError {
    error(RepositoryErrorKind::Other, "Select a full Git commit ID.")
}

fn invalid_log() -> RepositoryError {
    error(
        RepositoryErrorKind::Other,
        "Git returned an invalid commit record.",
    )
}

#[cfg(test)]
#[path = "../../test/repository_history.rs"]
mod tests;
