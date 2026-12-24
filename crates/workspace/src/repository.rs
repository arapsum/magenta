use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    process::{Command, Output},
};

use magenta_core::{
    RepositoryAccess, RepositoryBranchChanges, RepositoryBranchComparison, RepositoryBranchDiff,
    RepositoryBranchFile, RepositoryChange, RepositoryChangeKind, RepositoryCommit,
    RepositoryCommitChanges, RepositoryCommitHistory, RepositoryDiff, RepositoryDiffArea,
    RepositoryError, RepositoryErrorKind, RepositoryFuture, RepositoryStatus, RepositoryWorktree,
    WorktreeChange, WorktreeCreateRequest, WorktreeCreation, WorktreeHead,
};

mod branches;
mod committed_diff;
mod history;
mod isolated_git;
mod passive_status;
mod worktrees;

const MAX_DIFF_FILE_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, Default)]
pub struct LocalRepository;

impl RepositoryAccess for LocalRepository {
    fn status(&self, root: PathBuf) -> RepositoryFuture<RepositoryStatus> {
        Box::pin(smol::unblock(move || passive_status::status(&root)))
    }

    fn diff(
        &self,
        root: PathBuf,
        path: String,
        area: RepositoryDiffArea,
    ) -> RepositoryFuture<RepositoryDiff> {
        Box::pin(smol::unblock(move || diff(&root, &path, area)))
    }

    fn stage(&self, root: PathBuf, paths: Vec<String>) -> RepositoryFuture<()> {
        Box::pin(smol::unblock(move || mutate_paths(&root, "add", &paths)))
    }

    fn unstage(&self, root: PathBuf, paths: Vec<String>) -> RepositoryFuture<()> {
        Box::pin(smol::unblock(move || unstage(&root, &paths)))
    }

    fn commit(&self, root: PathBuf, message: String) -> RepositoryFuture<RepositoryCommit> {
        Box::pin(smol::unblock(move || commit(&root, &message)))
    }

    fn local_branches(&self, root: PathBuf) -> RepositoryFuture<Vec<String>> {
        Box::pin(smol::unblock(move || branches::local_branches(&root)))
    }

    fn branch_changes(
        &self,
        root: PathBuf,
        base: String,
    ) -> RepositoryFuture<RepositoryBranchChanges> {
        Box::pin(smol::unblock(move || {
            branches::branch_changes(&root, &base)
        }))
    }

    fn branch_diff(
        &self,
        root: PathBuf,
        comparison: RepositoryBranchComparison,
        file: RepositoryBranchFile,
    ) -> RepositoryFuture<RepositoryBranchDiff> {
        Box::pin(smol::unblock(move || {
            branches::branch_diff(&root, &comparison, &file)
        }))
    }

    fn commit_history(
        &self,
        root: PathBuf,
        path: Option<PathBuf>,
    ) -> RepositoryFuture<RepositoryCommitHistory> {
        Box::pin(smol::unblock(move || {
            history::history(&root, path.as_deref())
        }))
    }

    fn commit_changes(
        &self,
        root: PathBuf,
        oid: String,
    ) -> RepositoryFuture<RepositoryCommitChanges> {
        Box::pin(smol::unblock(move || history::changes(&root, &oid)))
    }

    fn commit_diff(
        &self,
        root: PathBuf,
        oid: String,
        file: RepositoryBranchFile,
    ) -> RepositoryFuture<RepositoryBranchDiff> {
        Box::pin(smol::unblock(move || history::diff(&root, &oid, &file)))
    }

    fn worktrees(&self, root: PathBuf) -> RepositoryFuture<Vec<RepositoryWorktree>> {
        Box::pin(smol::unblock(move || worktrees::list(&root)))
    }

    fn resolve_worktree(
        &self,
        root: PathBuf,
        worktree: RepositoryWorktree,
    ) -> RepositoryFuture<PathBuf> {
        Box::pin(smol::unblock(move || worktrees::resolve(&root, &worktree)))
    }

    fn prepare_worktree(
        &self,
        root: PathBuf,
        request: WorktreeCreateRequest,
    ) -> RepositoryFuture<WorktreeCreation> {
        Box::pin(smol::unblock(move || worktrees::prepare(&root, request)))
    }

    fn create_worktree(&self, creation: WorktreeCreation) -> RepositoryFuture<PathBuf> {
        Box::pin(smol::unblock(move || worktrees::create(&creation)))
    }

    fn worktree_change(&self, creation: WorktreeCreation) -> RepositoryFuture<WorktreeChange> {
        Box::pin(smol::unblock(move || {
            worktrees::integration::change(&creation)
        }))
    }

    fn worktree_change_diff(
        &self,
        creation: WorktreeCreation,
        tip: String,
        file: RepositoryBranchFile,
    ) -> RepositoryFuture<RepositoryBranchDiff> {
        Box::pin(smol::unblock(move || {
            worktrees::integration::diff(&creation, &tip, &file)
        }))
    }

    fn integration_target(&self, root: PathBuf) -> RepositoryFuture<WorktreeHead> {
        Box::pin(smol::unblock(move || worktrees::integration::target(&root)))
    }

    fn apply_worktree_change(
        &self,
        creation: WorktreeCreation,
        tip: String,
        target: WorktreeHead,
    ) -> RepositoryFuture<()> {
        Box::pin(smol::unblock(move || {
            worktrees::integration::apply(&creation, &tip, &target)
        }))
    }

    fn verify_worktree_integration(
        &self,
        creation: WorktreeCreation,
        tip: String,
        target: WorktreeHead,
    ) -> RepositoryFuture<String> {
        Box::pin(smol::unblock(move || {
            worktrees::integration::verify(&creation, &tip, &target)
        }))
    }
}

fn status(root: &Path) -> Result<RepositoryStatus, RepositoryError> {
    repository_root(root)?;

    let output = git(
        root,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--branch",
            "--untracked-files=all",
        ],
    )?;
    success(output).and_then(|output| parse_status(&output.stdout))
}

fn parse_status(bytes: &[u8]) -> Result<RepositoryStatus, RepositoryError> {
    let records = bytes
        .split(|byte| *byte == 0)
        .filter(|record| !record.is_empty())
        .collect::<Vec<_>>();
    let mut branch = None;
    let mut detached = false;
    let mut unborn = false;
    let mut changes = Vec::new();
    let mut index = 0;

    while index < records.len() {
        let record = String::from_utf8_lossy(records[index]);

        if let Some(header) = record.strip_prefix("## ") {
            unborn = header.contains("No commits yet") || header.contains("Initial commit");
            detached = header.starts_with("HEAD ") || header == "HEAD (no branch)";
            branch = (!detached).then(|| {
                header
                    .strip_prefix("No commits yet on ")
                    .or_else(|| header.strip_prefix("Initial commit on "))
                    .unwrap_or(header)
                    .split("...")
                    .next()
                    .unwrap_or(header)
                    .trim()
                    .to_owned()
            });
            index += 1;
            continue;
        }

        if record.len() < 4 {
            return Err(error(
                RepositoryErrorKind::Other,
                "invalid Git status response",
            ));
        }
        let mut chars = record.chars();
        let x = chars.next().unwrap_or(' ');
        let y = chars.next().unwrap_or(' ');
        let path = record[3..].to_owned();
        let conflicted = is_conflicted(x, y);

        let rename = matches!(x, 'R' | 'C') || matches!(y, 'R' | 'C');
        let original_path = if rename {
            index += 1;
            records
                .get(index)
                .map(|value| String::from_utf8_lossy(value).into_owned())
        } else {
            None
        };

        changes.push(RepositoryChange {
            path,
            original_path,
            staged: if conflicted {
                None
            } else {
                status_kind(x, false)
            },
            unstaged: if conflicted {
                Some(RepositoryChangeKind::Conflicted)
            } else {
                status_kind(y, x == '?' && y == '?')
            },
        });
        index += 1;
    }

    changes.sort_by(|left, right| left.path.cmp(&right.path));
    Ok(RepositoryStatus {
        branch,
        detached,
        unborn,
        changes,
    })
}

const fn is_conflicted(index: char, worktree: char) -> bool {
    matches!(
        (index, worktree),
        ('D' | 'U', 'D') | ('A' | 'D' | 'U', 'U') | ('A' | 'U', 'A')
    )
}

const fn status_kind(code: char, untracked: bool) -> Option<RepositoryChangeKind> {
    if untracked {
        return Some(RepositoryChangeKind::Untracked);
    }
    match code {
        'A' => Some(RepositoryChangeKind::Added),
        'M' | 'T' => Some(RepositoryChangeKind::Modified),
        'D' => Some(RepositoryChangeKind::Deleted),
        'R' | 'C' => Some(RepositoryChangeKind::Renamed),
        'U' => Some(RepositoryChangeKind::Conflicted),
        _ => None,
    }
}

fn diff(
    root: &Path,
    path: &str,
    area: RepositoryDiffArea,
) -> Result<RepositoryDiff, RepositoryError> {
    repository_root(root)?;
    validate_path(Path::new(path))?;

    let state = status(root)?
        .changes
        .into_iter()
        .find(|change| change.path == path);
    if area == RepositoryDiffArea::Unstaged
        && state.as_ref().and_then(|change| change.unstaged)
            == Some(RepositoryChangeKind::Untracked)
    {
        return untracked_diff(root, path);
    }

    let mut args = vec!["diff", "--no-ext-diff", "--no-textconv", "--no-color"];
    if area == RepositoryDiffArea::Staged {
        args.push("--cached");
    }

    args.extend(["--", path]);
    let output = success(git(root, &args)?)?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let binary = text.contains("Binary files ") || text.contains("GIT binary patch");

    Ok(RepositoryDiff {
        path: path.to_owned(),
        area,
        unified_diff: text,
        binary,
    })
}

fn untracked_diff(root: &Path, path: &str) -> Result<RepositoryDiff, RepositoryError> {
    let file = root.join(path);
    let metadata = fs::metadata(&file).map_err(other)?;

    if metadata.len() > MAX_DIFF_FILE_BYTES {
        return Ok(RepositoryDiff {
            path: path.to_owned(),
            area: RepositoryDiffArea::Unstaged,
            unified_diff: String::new(),
            binary: true,
        });
    }

    let bytes = fs::read(&file).map_err(other)?;

    if bytes.contains(&0) {
        return Ok(RepositoryDiff {
            path: path.to_owned(),
            area: RepositoryDiffArea::Unstaged,
            unified_diff: String::new(),
            binary: true,
        });
    }

    let content = String::from_utf8(bytes).map_err(other)?;
    let mut unified = format!(
        "--- /dev/null\n+++ b/{path}\n@@ -0,0 +1,{} @@\n",
        content.lines().count()
    );
    for line in content.split_inclusive('\n') {
        unified.push('+');
        unified.push_str(line);
    }

    if !content.is_empty() && !content.ends_with('\n') {
        unified.push_str("\n\\ No newline at end of file\n");
    }

    Ok(RepositoryDiff {
        path: path.to_owned(),
        area: RepositoryDiffArea::Unstaged,
        unified_diff: unified,
        binary: false,
    })
}

fn mutate_paths(root: &Path, operation: &str, paths: &[String]) -> Result<(), RepositoryError> {
    repository_root(root)?;
    validate_paths(paths)?;

    if paths.is_empty() {
        return Ok(());
    }

    let mut args = vec![operation, "--"];
    args.extend(paths.iter().map(String::as_str));
    success(git(root, &args)?)?;

    Ok(())
}

fn unstage(root: &Path, paths: &[String]) -> Result<(), RepositoryError> {
    repository_root(root)?;
    validate_paths(paths)?;

    if paths.is_empty() {
        return Ok(());
    }

    let mut args = vec!["restore", "--staged", "--"];
    args.extend(paths.iter().map(String::as_str));
    let output = git(root, &args)?;
    if output.status.success() {
        return Ok(());
    }

    if status(root)?.unborn {
        let mut fallback = vec!["rm", "--cached", "--quiet", "--"];
        fallback.extend(paths.iter().map(String::as_str));
        success(git(root, &fallback)?)?;
        return Ok(());
    }

    Err(command_error(&output))
}

fn commit(root: &Path, message: &str) -> Result<RepositoryCommit, RepositoryError> {
    repository_root(root)?;
    let message = message.trim();

    if message.is_empty() {
        return Err(error(
            RepositoryErrorKind::Conflict,
            "commit message cannot be empty",
        ));
    }
    success(git(
        root,
        &["-c", "commit.gpgsign=false", "commit", "-m", message],
    )?)?;
    let oid = success(git(root, &["rev-parse", "--short=12", "HEAD"])?)?;
    let summary = success(git(root, &["log", "-1", "--pretty=%s"])?)?;

    Ok(RepositoryCommit {
        oid: String::from_utf8_lossy(&oid.stdout).trim().to_owned(),
        summary: String::from_utf8_lossy(&summary.stdout).trim().to_owned(),
    })
}

fn repository_root(root: &Path) -> Result<PathBuf, RepositoryError> {
    let selected = root.canonicalize().map_err(other)?;
    let output = git(&selected, &["rev-parse", "--show-toplevel"])?;

    if !output.status.success() {
        return Err(command_error_kind(
            &output,
            RepositoryErrorKind::NotRepository,
        ));
    }

    let discovered = git_path(&output.stdout)?.canonicalize().map_err(other)?;

    if discovered != selected {
        return Err(error(
            RepositoryErrorKind::WorkspaceIsNotRepositoryRoot,
            "the selected workspace is inside a repository; open the repository root as the project",
        ));
    }

    Ok(discovered)
}

fn validate_paths(paths: &[String]) -> Result<(), RepositoryError> {
    paths
        .iter()
        .try_for_each(|path| validate_path(Path::new(path)))
}

fn validate_path(path: &Path) -> Result<(), RepositoryError> {
    if path.as_os_str().is_empty()
        || path.is_absolute()
        || path.components().any(|component| {
            matches!(
                component,
                Component::ParentDir | Component::RootDir | Component::Prefix(_)
            )
        })
        || path
            .components()
            .any(|component| component.as_os_str() == ".git")
    {
        return Err(error(
            RepositoryErrorKind::InvalidPath,
            "repository paths must be relative and cannot access .git",
        ));
    }
    Ok(())
}

fn git(root: &Path, args: &[&str]) -> Result<Output, RepositoryError> {
    git_output(git_command(root).args(args))
}

fn git_command(root: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .arg("--no-pager")
        .arg("-C")
        .arg(root)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_EDITOR", "true")
        .env("GIT_OPTIONAL_LOCKS", "0");
    command
}

fn git_output(command: &mut Command) -> Result<Output, RepositoryError> {
    command.output().map_err(|source| {
        RepositoryError::new(
            if source.kind() == io::ErrorKind::NotFound {
                RepositoryErrorKind::GitUnavailable
            } else {
                RepositoryErrorKind::Other
            },
            source,
        )
    })
}

fn git_path(bytes: &[u8]) -> Result<PathBuf, RepositoryError> {
    path_from_git_bytes(bytes.strip_suffix(b"\n").unwrap_or(bytes))
}

fn is_oid(oid: &str) -> bool {
    matches!(oid.len(), 40 | 64) && oid.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn parse_oid(bytes: &[u8]) -> Result<String, RepositoryError> {
    let oid = std::str::from_utf8(bytes).map_err(other)?.trim();
    if !is_oid(oid) {
        return Err(error(
            RepositoryErrorKind::Other,
            "Git returned an invalid object ID.",
        ));
    }
    Ok(oid.to_owned())
}

fn path_from_git_bytes(bytes: &[u8]) -> Result<PathBuf, RepositoryError> {
    if bytes.is_empty() || bytes.contains(&0) {
        return Err(error(
            RepositoryErrorKind::InvalidPath,
            "Git returned an invalid path",
        ));
    }
    #[cfg(unix)]
    {
        use std::{ffi::OsStr, os::unix::ffi::OsStrExt as _};
        Ok(PathBuf::from(OsStr::from_bytes(bytes)))
    }
    #[cfg(not(unix))]
    {
        std::str::from_utf8(bytes).map(PathBuf::from).map_err(other)
    }
}

fn success(output: Output) -> Result<Output, RepositoryError> {
    if output.status.success() {
        Ok(output)
    } else {
        Err(command_error(&output))
    }
}

fn command_error(output: &Output) -> RepositoryError {
    command_error_kind(output, RepositoryErrorKind::Other)
}

fn command_error_kind(output: &Output, kind: RepositoryErrorKind) -> RepositoryError {
    let detail = String::from_utf8_lossy(&output.stderr).trim().to_owned();
    error(
        kind,
        if detail.is_empty() {
            "Git command failed"
        } else {
            &detail
        },
    )
}

fn other(source: impl std::error::Error + Send + Sync + 'static) -> RepositoryError {
    RepositoryError::new(RepositoryErrorKind::Other, source)
}

fn error(kind: RepositoryErrorKind, message: &str) -> RepositoryError {
    RepositoryError::new(kind, io::Error::other(message.to_owned()))
}

#[cfg(test)]
#[path = "../test/repository.rs"]
mod tests;
