use std::{
    collections::HashSet,
    fs,
    io::{self, Seek as _, Write as _},
    path::{Path, PathBuf},
    process::Command,
};

use magenta_core::{RepositoryError, RepositoryErrorKind, RepositoryStatus};

use super::{
    command_error_kind, error, git_output, git_path,
    isolated_git::{IsolatedGit, local_git},
    other, parse_status, success,
};

pub(super) fn status(root: &Path) -> Result<RepositoryStatus, RepositoryError> {
    let root = checked_root(root)?;
    let (control, options) = worktree(&root, None)?;
    let head = git_output(inspection_git(&root).args(["rev-parse", "--verify", "HEAD^{commit}"]))?;
    let branch = git_output(inspection_git(&root).args(["symbolic-ref", "--quiet", "HEAD"]))?;
    let branch = if branch.status.code() == Some(1) {
        None
    } else {
        let output = success(branch)?.stdout;
        let name = output.strip_suffix(b"\n").unwrap_or(&output);
        Some(
            String::from_utf8_lossy(name.strip_prefix(b"refs/heads/").unwrap_or(name)).into_owned(),
        )
    };
    if head.status.success() {
        fs::write(control.path().join("HEAD"), &head.stdout).map_err(other)?;
    } else if branch.is_none() {
        return Err(command_error_kind(
            &head,
            RepositoryErrorKind::HeadUnavailable,
        ));
    }

    // Use passive config so status cannot run filters or refresh the original index.
    let index = git_location(&root, &["--path-format=absolute", "--git-path", "index"])?;
    let output = success(git_output(
        control
            .worktree_command(&root)
            .args(options)
            .env("GIT_INDEX_FILE", index)
            .args([
                "status",
                "--porcelain=v1",
                "-z",
                "--untracked-files=all",
                "--ignore-submodules=dirty",
            ]),
    )?)?;
    let mut snapshot = parse_status(&output.stdout)?;
    snapshot.detached = branch.is_none();
    snapshot.unborn = !head.status.success();
    snapshot.branch = branch;
    Ok(snapshot)
}

pub(super) fn checked_root(root: &Path) -> Result<PathBuf, RepositoryError> {
    let root = root.canonicalize().map_err(other)?;
    let discovered = git_output(inspection_git(&root).args(["rev-parse", "--show-toplevel"]))?;
    if !discovered.status.success() {
        return Err(command_error_kind(
            &discovered,
            RepositoryErrorKind::NotRepository,
        ));
    }
    if git_path(&discovered.stdout)?
        .canonicalize()
        .map_err(other)?
        != root
    {
        return Err(error(
            RepositoryErrorKind::WorkspaceIsNotRepositoryRoot,
            "Open the Git repository root as a project.",
        ));
    }
    Ok(root)
}

pub(super) fn worktree(
    root: &Path,
    path: Option<&str>,
) -> Result<(IsolatedGit, Vec<String>), RepositoryError> {
    let common_dir = git_location(root, &["--path-format=absolute", "--git-common-dir"])?;
    let config = success(git_output(inspection_git(root).args([
        "config",
        "--includes",
        "--null",
        "--list",
    ]))?)?;
    let options = status_options(root, &config.stdout, path)?;
    let control = IsolatedGit::new(root, &common_dir)?;

    let parent_info = control.path().join("info");
    fs::create_dir_all(&parent_info).map_err(other)?;
    for name in ["attributes", "exclude", "sparse-checkout"] {
        let key = format!("info/{name}");
        copy_optional(
            &git_location(root, &["--path-format=absolute", "--git-path", &key])?,
            &parent_info.join(name),
        )?;
    }
    let shared = success(git_output(inspection_git(root).args([
        "rev-parse",
        "--path-format=absolute",
        "--shared-index-path",
    ]))?)?;
    if !shared.stdout.is_empty() {
        let path = git_path(&shared.stdout)?;
        let name = path.file_name().ok_or_else(|| {
            error(
                RepositoryErrorKind::InvalidPath,
                "Invalid shared Git index path",
            )
        })?;
        copy_optional(&root.join(&path), &control.path().join(name))?;
    }
    Ok((control, options))
}

pub(super) fn inspection_git(root: &Path) -> Command {
    let mut git = local_git(root);
    // Config and attribute inspection can safely read the user's effective
    // config. Only allowlisted values reach the command that computes status.
    git.env_remove("GIT_CONFIG_NOSYSTEM")
        .env_remove("GIT_CONFIG_GLOBAL");
    git
}

pub(super) fn git_location(root: &Path, args: &[&str]) -> Result<PathBuf, RepositoryError> {
    let output = success(git_output(
        inspection_git(root).arg("rev-parse").args(args),
    )?)?;
    git_path(&output.stdout)
}

fn copy_optional(source: &Path, target: &Path) -> Result<(), RepositoryError> {
    match fs::copy(source, target) {
        Ok(_) => Ok(()),
        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(other(source)),
    }
}

fn status_options(
    root: &Path,
    config: &[u8],
    path: Option<&str>,
) -> Result<Vec<String>, RepositoryError> {
    let mut options = Vec::new();
    let mut filters = HashSet::new();
    for entry in config
        .split(|byte| *byte == 0)
        .filter(|entry| !entry.is_empty())
    {
        let mut fields = entry.splitn(2, |byte| *byte == b'\n');
        let key = fields.next().unwrap_or_default();
        let value = fields.next();
        if let Some(filter) = key.strip_prefix(b"filter.").and_then(|rest| {
            rest.strip_suffix(b".clean")
                .or_else(|| rest.strip_suffix(b".process"))
        }) && value.is_some_and(|value| !value.is_empty())
        {
            filters.insert(filter);
        }
        if matches!(
            key,
            b"core.autocrlf"
                | b"core.eol"
                | b"core.safecrlf"
                | b"core.filemode"
                | b"core.ignorecase"
                | b"core.symlinks"
                | b"core.trustctime"
                | b"core.checkstat"
                | b"core.precomposeunicode"
                | b"core.excludesfile"
                | b"core.attributesfile"
                | b"core.sparsecheckout"
                | b"core.sparsecheckoutcone"
                | b"index.sparse"
        ) {
            let key = std::str::from_utf8(key).map_err(other)?;
            let value = std::str::from_utf8(value.unwrap_or(b"true")).map_err(other)?;
            options.extend(["-c".to_owned(), format!("{key}={value}")]);
        }
    }
    reject_active_filters(root, &filters, path)?;
    Ok(options)
}

fn reject_active_filters(
    root: &Path,
    filters: &HashSet<&[u8]>,
    path: Option<&str>,
) -> Result<(), RepositoryError> {
    if filters.is_empty() {
        return Ok(());
    }
    let mut command = inspection_git(root);
    command.args(["check-attr", "-z"]);
    if let Some(path) = path {
        command.args(["filter", "--", path]);
    } else {
        let tracked = success(git_output(
            inspection_git(root).args(["ls-files", "-z", "--cached"]),
        )?)?;
        if tracked.stdout.is_empty() {
            return Ok(());
        }
        let mut input = tempfile::tempfile().map_err(other)?;
        input.write_all(&tracked.stdout).map_err(other)?;
        input.rewind().map_err(other)?;
        command.args(["--stdin", "filter"]).stdin(input);
    }
    let attrs = success(git_output(&mut command)?)?;
    if attrs
        .stdout
        .split(|byte| *byte == 0)
        .skip(2)
        .step_by(3)
        .any(|value| filters.contains(value))
    {
        return Err(error(
            RepositoryErrorKind::Unsupported,
            if path.is_some() {
                "This diff is unavailable because the file uses an external Git filter."
            } else {
                "Status is unavailable because tracked files use external Git filters."
            },
        ));
    }
    Ok(())
}
