mod checkout;

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
    process::Command,
};

use magenta_core::{
    RepositoryError, RepositoryErrorKind as Kind, RepositoryWorktree, WorktreeAvailability,
    WorktreeCreateRequest, WorktreeCreation, WorktreeHead,
};

use super::{
    command_error_kind, error, git_command, git_output, git_path, other, path_from_git_bytes,
    success,
};

#[cfg(windows)]
const NULL_DEVICE: &str = "NUL";
#[cfg(not(windows))]
const NULL_DEVICE: &str = "/dev/null";

struct Repository {
    root: PathBuf,
    common_dir: PathBuf,
}

impl Repository {
    fn open(root: &Path) -> Result<Self, RepositoryError> {
        if !root.is_absolute() || !canonical_as_given(root) {
            return Err(error(
                Kind::InvalidPath,
                "The project folder moved or is unavailable.",
            ));
        }
        let discovered = top_level(root)?;
        if discovered != root {
            return Err(error(
                Kind::WorkspaceIsNotRepositoryRoot,
                "Open the root of the Git worktree as a project.",
            ));
        }
        Ok(Self {
            root: discovered,
            common_dir: common_dir(root)?,
        })
    }

    fn entries(&self) -> Result<Vec<RepositoryWorktree>, RepositoryError> {
        let output = success(git_output(local_git(&self.root).args([
            "worktree",
            "list",
            "--porcelain",
            "-z",
        ]))?)?;
        parse_list(&output.stdout)
    }

    fn available(&self, entry: &RepositoryWorktree) -> bool {
        entry.is_available()
            && canonical_as_given(&entry.path)
            && top_level(&entry.path).is_ok_and(|root| root == entry.path)
            && common_dir(&entry.path).is_ok_and(|path| path == self.common_dir)
    }

    fn resolve(&self, expected: &RepositoryWorktree) -> Result<PathBuf, RepositoryError> {
        let entry = self
            .entries()?
            .into_iter()
            .find(|entry| entry.path == expected.path);
        let Some(entry) = entry.filter(|entry| self.available(entry)) else {
            return Err(error(
                Kind::InvalidPath,
                "The worktree is no longer available.",
            ));
        };
        if entry.branch != expected.branch
            || (entry.branch.is_none() && entry.head != expected.head)
        {
            return Err(error(
                Kind::Conflict,
                "The worktree changed. Refresh the list and choose it again.",
            ));
        }
        Ok(entry.path)
    }

    fn head(&self) -> Result<WorktreeHead, RepositoryError> {
        let commit = git_output(local_git(&self.root).args([
            "rev-parse",
            "--verify",
            "--end-of-options",
            "HEAD^{commit}",
        ]))?;
        if !commit.status.success() {
            return Err(command_error_kind(&commit, Kind::HeadUnavailable));
        }
        let oid = String::from_utf8(commit.stdout)
            .map_err(other)?
            .trim_end()
            .to_owned();
        let branch = git_output(local_git(&self.root).args(["symbolic-ref", "--quiet", "HEAD"]))?;
        let branch = if branch.status.code() == Some(1) {
            None
        } else {
            let output = success(branch)?.stdout;
            let name = output.strip_suffix(b"\n").unwrap_or(&output);
            Some(
                String::from_utf8_lossy(name.strip_prefix(b"refs/heads/").unwrap_or(name))
                    .into_owned(),
            )
        };
        Ok(WorktreeHead { branch, oid })
    }

    fn validate_branch(&self, branch: &str) -> Result<(), RepositoryError> {
        let invalid = || error(Kind::InvalidBranch, "Enter a valid Git branch name.");
        if branch.is_empty() || branch.starts_with('-') || branch.contains('\0') {
            return Err(invalid());
        }
        let validated =
            git_output(local_git(&self.root).args(["check-ref-format", "--branch", branch]))?;
        if !validated.status.success()
            || validated.stdout.strip_suffix(b"\n") != Some(branch.as_bytes())
        {
            return Err(invalid());
        }
        let output = success(git_output(local_git(&self.root).args([
            "for-each-ref",
            "--format=%(refname:strip=2)",
            "refs/heads",
        ]))?)?;
        if output.stdout.split(|byte| *byte == b'\n').any(|name| {
            name == branch.as_bytes()
                || ref_contains(name, branch.as_bytes())
                || ref_contains(branch.as_bytes(), name)
        }) {
            return Err(error(
                Kind::BranchExists,
                "A branch with this name already exists or blocks this name.",
            ));
        }
        Ok(())
    }

    fn destination(&self, input: &Path) -> Result<PathBuf, RepositoryError> {
        let invalid = || {
            error(
                Kind::InvalidPath,
                "Choose an absolute path to a new folder with an existing parent.",
            )
        };
        if !input.is_absolute()
            || input
                .components()
                .any(|part| matches!(part, Component::ParentDir))
            || input
                .as_os_str()
                .as_encoded_bytes()
                .iter()
                .any(u8::is_ascii_control)
        {
            return Err(invalid());
        }
        let name = input.file_name().ok_or_else(invalid)?;
        let parent = input
            .parent()
            .ok_or_else(invalid)?
            .canonicalize()
            .map_err(|source| RepositoryError::new(Kind::InvalidPath, source))?;
        if !parent.is_dir() {
            return Err(invalid());
        }
        let destination = parent.join(name);
        if destination
            .as_os_str()
            .as_encoded_bytes()
            .iter()
            .any(u8::is_ascii_control)
        {
            return Err(invalid());
        }
        match fs::symlink_metadata(&destination) {
            Ok(_) => {
                return Err(error(
                    Kind::DestinationExists,
                    "The destination already exists. Choose a new folder.",
                ));
            }
            Err(source) if source.kind() == io::ErrorKind::NotFound => {}
            Err(source) => return Err(RepositoryError::new(Kind::InvalidPath, source)),
        }
        if destination.starts_with(&self.common_dir)
            || self
                .entries()?
                .iter()
                .any(|entry| destination.starts_with(&entry.path))
            || git_output(local_git(&parent).args(["rev-parse", "--git-dir"]))?
                .status
                .success()
        {
            return Err(error(
                Kind::InvalidPath,
                "Choose a new folder outside existing Git worktrees.",
            ));
        }
        Ok(destination)
    }
}

pub(super) fn list(root: &Path) -> Result<Vec<RepositoryWorktree>, RepositoryError> {
    let repository = Repository::open(root)?;
    let mut entries = repository.entries()?;
    for entry in &mut entries {
        entry.current = entry.path == repository.root;
        if entry.is_available() && !repository.available(entry) {
            entry.availability = WorktreeAvailability::Unavailable;
        }
    }
    Ok(entries)
}

pub(super) fn resolve(
    root: &Path,
    expected: &RepositoryWorktree,
) -> Result<PathBuf, RepositoryError> {
    Repository::open(root)?.resolve(expected)
}

pub(super) fn prepare(
    root: &Path,
    request: WorktreeCreateRequest,
) -> Result<WorktreeCreation, RepositoryError> {
    let repository = Repository::open(root)?;
    let head = repository.head()?;
    repository.validate_branch(&request.branch)?;
    let destination = repository.destination(&request.destination)?;
    Ok(WorktreeCreation {
        root: repository.root,
        branch: request.branch,
        destination,
        head,
    })
}

pub(super) fn create(creation: &WorktreeCreation) -> Result<PathBuf, RepositoryError> {
    let repository = Repository::open(&creation.root)?;
    if repository.head()? != creation.head {
        return Err(error(
            Kind::HeadChanged,
            "HEAD changed. Review the current commit before creating the worktree.",
        ));
    }
    repository.validate_branch(&creation.branch)?;
    if repository.destination(&creation.destination)? != creation.destination {
        return Err(error(
            Kind::InvalidPath,
            "The destination moved. Review the location again.",
        ));
    }
    let checkout = checkout::Checkout::new(&repository)?;

    fs::create_dir(&creation.destination).map_err(|source| {
        let kind = if source.kind() == io::ErrorKind::AlreadyExists {
            Kind::DestinationExists
        } else {
            Kind::InvalidPath
        };
        RepositoryError::new(kind, source)
    })?;
    if !canonical_as_given(&creation.destination) {
        return Err(error(
            Kind::InvalidPath,
            "The destination moved. Review the location again.",
        ));
    }
    if let Err(failure) = git_output(
        local_git(&repository.root)
            .args(["worktree", "add", "--no-checkout", "--no-track", "-b"])
            .arg(&creation.branch)
            .arg("--")
            .arg(&creation.destination)
            .arg(&creation.head.oid),
    )
    .and_then(success)
    {
        // Only remove the empty reservation. Git can have created the new branch
        // before failing. Any repository metadata or files stay in place.
        if canonical_as_given(&creation.destination) {
            let _ = fs::remove_dir(&creation.destination);
        }
        return Err(failure);
    }
    checkout.materialize(&repository, creation)?;
    repository.resolve(&RepositoryWorktree {
        path: creation.destination.clone(),
        branch: Some(creation.branch.clone()),
        head: Some(creation.head.oid.clone()),
        current: false,
        locked: false,
        availability: WorktreeAvailability::Available,
    })
}

fn parse_list(bytes: &[u8]) -> Result<Vec<RepositoryWorktree>, RepositoryError> {
    let fields = bytes.split(|byte| *byte == 0).collect::<Vec<_>>();
    fields
        .split(|field| field.is_empty())
        .filter(|group| !group.is_empty())
        .map(|group| {
            let path = group[0]
                .strip_prefix(b"worktree ")
                .ok_or_else(|| error(Kind::Other, "Invalid Git worktree response"))?;
            let mut entry = RepositoryWorktree {
                path: path_from_git_bytes(path)?,
                branch: None,
                head: None,
                current: false,
                locked: false,
                availability: WorktreeAvailability::Available,
            };
            for field in &group[1..] {
                if let Some(branch) = field.strip_prefix(b"branch refs/heads/") {
                    entry.branch = Some(String::from_utf8_lossy(branch).into_owned());
                } else if let Some(head) = field.strip_prefix(b"HEAD ") {
                    entry.head = head
                        .iter()
                        .any(|byte| *byte != b'0')
                        .then(|| String::from_utf8_lossy(head).into_owned());
                } else if *field == b"locked" || field.starts_with(b"locked ") {
                    entry.locked = true;
                } else if *field == b"bare" {
                    entry.availability = WorktreeAvailability::Bare;
                } else if *field == b"prunable" || field.starts_with(b"prunable ") {
                    entry.availability = WorktreeAvailability::Unavailable;
                }
            }
            Ok(entry)
        })
        .collect()
}

fn top_level(root: &Path) -> Result<PathBuf, RepositoryError> {
    let output = git_output(local_git(root).args(["rev-parse", "--show-toplevel"]))?;
    if !output.status.success() {
        return Err(command_error_kind(&output, Kind::NotRepository));
    }
    git_path(&output.stdout)?.canonicalize().map_err(other)
}

fn common_dir(root: &Path) -> Result<PathBuf, RepositoryError> {
    let output = success(git_output(local_git(root).args([
        "rev-parse",
        "--path-format=absolute",
        "--git-common-dir",
    ]))?)?;
    git_path(&output.stdout)?.canonicalize().map_err(other)
}

fn canonical_as_given(path: &Path) -> bool {
    path.is_dir() && path.canonicalize().is_ok_and(|canonical| canonical == path)
}

fn ref_contains(full: &[u8], prefix: &[u8]) -> bool {
    full.strip_prefix(prefix)
        .is_some_and(|rest| rest.starts_with(b"/"))
}

fn local_git(root: &Path) -> Command {
    let mut command = git_command(root);
    for (key, _) in
        std::env::vars_os().filter(|(key, _)| key.as_encoded_bytes().starts_with(b"GIT_"))
    {
        command.env_remove(key);
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", NULL_DEVICE)
        .env("GIT_ALLOW_PROTOCOL", "")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args([
            "-c",
            &format!("core.hooksPath={NULL_DEVICE}"),
            "-c",
            "core.fsmonitor=false",
            "-c",
            "submodule.recurse=false",
            "-c",
            "gc.auto=0",
            "-c",
            "maintenance.auto=false",
        ]);
    command
}

#[cfg(test)]
#[path = "../../../test/worktrees.rs"]
mod tests;
