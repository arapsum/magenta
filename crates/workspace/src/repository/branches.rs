use std::{
    path::Path,
    process::{Command, Output},
    str,
};

use magenta_core::{
    RepositoryBranchChanges, RepositoryBranchComparison, RepositoryBranchDiff,
    RepositoryBranchFile, RepositoryError, RepositoryErrorKind,
};

use super::{
    committed_diff, error, git_output, is_oid, isolated_git::local_git, parse_oid, repository_root,
    success,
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
    let files =
        committed_diff::files(&mut comparison_command(root), &[&merge_base_oid, &head_oid])?;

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
    if !is_oid(&comparison.merge_base_oid) || !is_oid(&comparison.head_oid) {
        return Err(error(
            RepositoryErrorKind::Other,
            "Refresh the branch comparison to load its commits.",
        ));
    }

    committed_diff::file_diff(
        &mut comparison_command(root),
        &[&comparison.merge_base_oid, &comparison.head_oid],
        file,
    )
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
    command
        .args(["--literal-pathspecs", "diff"])
        .args(committed_diff::OPTIONS);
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

#[cfg(test)]
#[path = "../../test/repository_branches.rs"]
mod tests;
