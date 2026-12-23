use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
};

use magenta_core::{RepositoryError, RepositoryErrorKind, WorktreeCreation};

use super::{
    Repository, canonical_as_given, common_dir, error, git_output, git_path, local_git, other,
    success,
};

pub(super) struct Checkout {
    control: tempfile::TempDir,
    objects: PathBuf,
}

impl Checkout {
    pub(super) fn new(repository: &Repository) -> Result<Self, RepositoryError> {
        let output = success(git_output(
            local_git(&repository.root).args(["rev-parse", "--show-object-format"]),
        )?)?;
        let format = std::str::from_utf8(&output.stdout)
            .map_err(other)?
            .trim_end();
        let control = tempfile::tempdir().map_err(other)?;
        success(git_output(local_git(control.path()).args([
            "init",
            "--quiet",
            "--bare",
            "--template=",
            &format!("--object-format={format}"),
        ]))?)?;
        Ok(Self {
            control,
            objects: repository.common_dir.join("objects"),
        })
    }

    pub(super) fn materialize(
        &self,
        repository: &Repository,
        creation: &WorktreeCreation,
    ) -> Result<(), RepositoryError> {
        let destination = &creation.destination;
        let admin = linked_admin(repository, destination)?;
        // Read-tree uses only the clean repository's configuration, so checkout
        // cannot invoke the source repository's filters. It refuses to replace
        // existing files. Publish the resulting index without replacing one.
        success(git_output(
            local_git(destination)
                .arg(path_option("--git-dir=", self.control.path()))
                .arg(path_option("--work-tree=", destination))
                .env("GIT_OBJECT_DIRECTORY", &self.objects)
                .args(["read-tree", "-m", "-u", &creation.head.oid]),
        )?)?;
        if linked_admin(repository, destination)? != admin {
            return Err(error(
                RepositoryErrorKind::Conflict,
                "The new worktree changed during checkout.",
            ));
        }
        let staged = tempfile::NamedTempFile::new_in(&admin).map_err(other)?;
        fs::copy(self.control.path().join("index"), staged.path()).map_err(other)?;
        staged
            .persist_noclobber(admin.join("index"))
            .map_err(other)?;
        Ok(())
    }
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

fn path_option(prefix: &str, path: &Path) -> OsString {
    let mut option = OsString::from(prefix);
    option.push(path);
    option
}
