use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::Command,
};

use magenta_core::RepositoryError;

use super::{git_command, git_output, other, success};

#[cfg(windows)]
const NULL_DEVICE: &str = "NUL";
#[cfg(not(windows))]
const NULL_DEVICE: &str = "/dev/null";

pub(super) struct IsolatedGit {
    directory: tempfile::TempDir,
    objects: PathBuf,
}

impl IsolatedGit {
    pub(super) fn new(root: &Path, common_dir: &Path) -> Result<Self, RepositoryError> {
        let output = success(git_output(
            local_git(root).args(["rev-parse", "--show-object-format"]),
        )?)?;
        let format = std::str::from_utf8(&output.stdout)
            .map_err(other)?
            .trim_end();
        Self::with_object_format(common_dir, format)
    }

    pub(super) fn with_object_format(
        common_dir: &Path,
        format: &str,
    ) -> Result<Self, RepositoryError> {
        let directory = tempfile::tempdir().map_err(other)?;
        success(git_output(local_git(directory.path()).args([
            "init",
            "--quiet",
            "--bare",
            "--template=",
            &format!("--object-format={format}"),
        ]))?)?;
        Ok(Self {
            directory,
            objects: common_dir.join("objects"),
        })
    }

    pub(super) fn path(&self) -> &Path {
        self.directory.path()
    }

    pub(super) fn object_command(&self) -> Command {
        let mut command = local_git(self.path());
        command.env("GIT_OBJECT_DIRECTORY", &self.objects);
        command
    }

    pub(super) fn worktree_command(&self, root: &Path) -> Command {
        let mut command = local_git(root);
        command
            .arg(path_option("--git-dir=", self.path()))
            .arg(path_option("--work-tree=", root))
            .env("GIT_OBJECT_DIRECTORY", &self.objects);
        command
    }
}

pub(super) fn local_git(root: &Path) -> Command {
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

fn path_option(prefix: &str, path: &Path) -> OsString {
    let mut option = OsString::from(prefix);
    option.push(path);
    option
}
