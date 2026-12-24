//! Review immutable commits and apply a patch through a controlled Git config.
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io,
    path::Path,
    process::Command,
};

use magenta_core::{
    RepositoryBranchDiff, RepositoryBranchFile, RepositoryError, RepositoryErrorKind as Kind,
    RepositoryWorktree, WorktreeAvailability, WorktreeChange, WorktreeCreation, WorktreeHead,
};

use super::{Repository, error, git_output, other, success};
use crate::repository::{committed_diff, is_oid, isolated_git::IsolatedGit, passive_status};

const MAX_PATCH_BYTES: usize = 16 * 1024 * 1024;

pub(in crate::repository) fn change(
    creation: &WorktreeCreation,
) -> Result<WorktreeChange, RepositoryError> {
    let source = Repository::open(&creation.root)?;
    let first = clean_tip(&source, creation)?;
    let control = IsolatedGit::new(&source.root, &source.common_dir)?;
    validate_range(&control, &creation.head.oid, &first.oid)?;
    let files = committed_diff::files(
        &mut diff_command(&control),
        &[&creation.head.oid, &first.oid],
    )?;
    if files.is_empty() {
        return Err(error(
            Kind::Conflict,
            "Commit a change in the worktree before submitting it for review.",
        ));
    }
    if clean_tip(&source, creation)? != first {
        return Err(stale());
    }
    Ok(WorktreeChange {
        tip: first.oid,
        files,
    })
}

pub(in crate::repository) fn diff(
    creation: &WorktreeCreation,
    tip: &str,
    file: &RepositoryBranchFile,
) -> Result<RepositoryBranchDiff, RepositoryError> {
    let source = Repository::open(&creation.root)?;
    if clean_tip(&source, creation)?.oid != tip {
        return Err(stale());
    }
    let control = IsolatedGit::new(&source.root, &source.common_dir)?;
    validate_range(&control, &creation.head.oid, tip)?;
    committed_diff::file_diff(
        &mut diff_command(&control),
        &[&creation.head.oid, tip],
        file,
    )
}

pub(in crate::repository) fn target(root: &Path) -> Result<WorktreeHead, RepositoryError> {
    let target = Repository::open(root)?.head()?;
    if target.branch.is_none() {
        return Err(error(
            Kind::HeadUnavailable,
            "Check out the target branch before integrating changes.",
        ));
    }
    Ok(target)
}

pub(in crate::repository) fn apply(
    creation: &WorktreeCreation,
    tip: &str,
    target: &WorktreeHead,
) -> Result<(), RepositoryError> {
    let source = Repository::open(&creation.root)?;
    let _integration = integration_lock(&source)?;
    check_target_branch(creation, target)?;
    if source.head()? != *target {
        return Err(error(
            Kind::HeadChanged,
            "The target branch or commit changed. Review and approve the patch again.",
        ));
    }
    if clean_tip(&source, creation)?.oid != tip {
        return Err(stale());
    }
    let control = IsolatedGit::new(&source.root, &source.common_dir)?;
    let patch = patch(&control, &creation.head.oid, tip)?;
    if !contains(&control, &creation.head.oid, &target.oid)? {
        return Err(error(
            Kind::HeadChanged,
            "The target branch no longer includes the worktree's starting commit.",
        ));
    }

    let mut apply = control.worktree_command(&source.root);
    apply.args(["apply", "--whitespace=nowarn"]);
    if !git_output(apply.args(["--check", "--"]).arg(&patch))?
        .status
        .success()
    {
        return Err(error(
            Kind::Conflict,
            "The patch does not apply cleanly. Check for overlapping changes or a patch already applied to the project.",
        ));
    }
    if source.head()? != *target || clean_tip(&source, creation)?.oid != tip {
        return Err(stale());
    }
    // Git checks the complete patch before writing. The controlled repository
    // has no filters or hooks from the project, and no original index is used.
    success(git_output(
        control
            .worktree_command(&source.root)
            .args(["apply", "--whitespace=nowarn", "--"])
            .arg(&patch),
    )?)?;
    Ok(())
}

fn integration_lock(source: &Repository) -> Result<File, RepositoryError> {
    let path = source.common_dir.join("magenta-integration.lock");
    let file = match OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(other)?,
        Err(error) => return Err(other(error)),
    };
    file.try_lock().map_err(|failure| match failure {
        TryLockError::WouldBlock => error(
            Kind::Conflict,
            "Another approved patch is being applied to this repository. Try again.",
        ),
        TryLockError::Error(source) => other(source),
    })?;
    Ok(file)
}

pub(in crate::repository) fn verify(
    creation: &WorktreeCreation,
    tip: &str,
    target: &WorktreeHead,
) -> Result<String, RepositoryError> {
    let source = Repository::open(&creation.root)?;
    let head = source.head()?;
    check_target_branch(creation, target)?;
    let control = IsolatedGit::new(&source.root, &source.common_dir)?;
    if head.branch != target.branch
        || head.oid == target.oid
        || !contains(&control, &target.oid, &head.oid)?
    {
        return Err(not_committed());
    }
    let patch = patch(&control, &creation.head.oid, tip)?;
    success(git_output(
        control.object_command().args(["read-tree", &head.oid]),
    )?)?;
    if !git_output(
        control
            .object_command()
            .args(["apply", "--cached", "--reverse", "--check", "--"])
            .arg(&patch),
    )?
    .status
    .success()
    {
        return Err(not_committed());
    }
    if source.head()? != head {
        return Err(stale());
    }
    Ok(head.oid)
}

fn clean_tip(
    source: &Repository,
    creation: &WorktreeCreation,
) -> Result<WorktreeHead, RepositoryError> {
    let path = source.resolve(&RepositoryWorktree {
        path: creation.destination.clone(),
        branch: Some(creation.branch.clone()),
        head: None,
        current: false,
        locked: false,
        availability: WorktreeAvailability::Available,
    })?;
    let worktree = Repository::open(&path)?;
    let before = worktree.head()?;
    if source.root == worktree.root
        || source.common_dir != worktree.common_dir
        || before.branch.as_deref() != Some(&creation.branch)
    {
        return Err(stale());
    }
    if !passive_status::status(&worktree.root)?.changes.is_empty() {
        return Err(error(
            Kind::Conflict,
            "Commit the reviewed worktree changes before submitting or integrating this revision.",
        ));
    }
    if worktree.head()? != before {
        return Err(stale());
    }
    Ok(before)
}

fn check_target_branch(
    creation: &WorktreeCreation,
    target: &WorktreeHead,
) -> Result<(), RepositoryError> {
    if target.branch.is_none() || target.branch != creation.head.branch || !is_oid(&target.oid) {
        return Err(error(
            Kind::HeadChanged,
            "Return to the project branch this worktree was created from.",
        ));
    }
    Ok(())
}

fn patch(
    control: &IsolatedGit,
    base: &str,
    tip: &str,
) -> Result<std::path::PathBuf, RepositoryError> {
    validate_range(control, base, tip)?;
    let output = success(git_output(diff_command(control).args([
        "--binary",
        "--full-index",
        "--no-renames",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        "--line-prefix=",
        "--submodule=short",
        base,
        tip,
        "--",
    ]))?)?;
    if output.stdout.is_empty() || output.stdout.len() > MAX_PATCH_BYTES {
        return Err(error(
            Kind::Unsupported,
            "Only nonempty patches up to 16 MiB can be integrated here.",
        ));
    }
    let path = control.path().join("review.patch");
    fs::write(&path, output.stdout).map_err(other)?;
    Ok(path)
}

fn diff_command(control: &IsolatedGit) -> Command {
    let mut command = control.object_command();
    command
        .args(["--literal-pathspecs", "diff"])
        .args(committed_diff::OPTIONS);
    command
}

fn validate_range(control: &IsolatedGit, base: &str, tip: &str) -> Result<(), RepositoryError> {
    if !is_oid(base) || !is_oid(tip) || !contains(control, base, tip)? {
        return Err(error(
            Kind::Conflict,
            "The worktree must descend from the commit selected at claim time.",
        ));
    }
    Ok(())
}

fn contains(control: &IsolatedGit, ancestor: &str, tip: &str) -> Result<bool, RepositoryError> {
    let output =
        git_output(
            control
                .object_command()
                .args(["merge-base", "--is-ancestor", ancestor, tip]),
        )?;
    if output.status.code() == Some(1) {
        Ok(false)
    } else {
        success(output).map(|_| true)
    }
}

fn stale() -> RepositoryError {
    error(
        Kind::Conflict,
        "The worktree changed. Submit its current commit for a new review.",
    )
}

fn not_committed() -> RepositoryError {
    error(
        Kind::Conflict,
        "Commit the approved patch in the project branch before completing this work item.",
    )
}
