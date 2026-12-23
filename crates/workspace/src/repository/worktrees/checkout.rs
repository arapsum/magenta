use std::{
    fs,
    path::{Path, PathBuf},
};

use magenta_core::{RepositoryError, RepositoryErrorKind, WorktreeCreation};

use super::{
    IsolatedGit, Repository, canonical_as_given, common_dir, error, git_output, git_path,
    local_git, other, success,
};

pub(super) fn materialize(
    control: &IsolatedGit,
    repository: &Repository,
    creation: &WorktreeCreation,
) -> Result<(), RepositoryError> {
    let destination = &creation.destination;
    let admin = linked_admin(repository, destination)?;
    // Read-tree uses only the controlled configuration and refuses to replace
    // existing files. Publish its index without replacing a concurrent one.
    success(git_output(control.worktree_command(destination).args([
        "read-tree",
        "-m",
        "-u",
        &creation.head.oid,
    ]))?)?;
    if linked_admin(repository, destination)? != admin {
        return Err(error(
            RepositoryErrorKind::Conflict,
            "The new worktree changed during checkout.",
        ));
    }
    let staged = tempfile::NamedTempFile::new_in(&admin).map_err(other)?;
    fs::copy(control.path().join("index"), staged.path()).map_err(other)?;
    staged
        .persist_noclobber(admin.join("index"))
        .map_err(other)?;
    Ok(())
}

fn linked_admin(repository: &Repository, destination: &Path) -> Result<PathBuf, RepositoryError> {
    let changed = || {
        error(
            RepositoryErrorKind::Conflict,
            "The new worktree changed during checkout.",
        )
    };
    if !canonical_as_given(destination) || common_dir(destination)? != repository.common_dir {
        return Err(changed());
    }
    let output = success(git_output(
        local_git(destination).args(["rev-parse", "--absolute-git-dir"]),
    )?)?;
    let admin = git_path(&output.stdout)?;
    if !canonical_as_given(&admin)
        || admin.parent() != Some(repository.common_dir.join("worktrees").as_path())
    {
        return Err(changed());
    }
    Ok(admin)
}
