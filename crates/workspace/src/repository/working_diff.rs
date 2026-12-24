use std::{
    fs::{self, File},
    io::{self, Read as _, Seek as _, Write as _},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use magenta_core::{RepositoryDiff, RepositoryDiffArea, RepositoryError, RepositoryErrorKind};

use super::{
    MAX_DIFF_FILE_BYTES, error, git_output,
    isolated_git::IsolatedGit,
    other, parse_oid,
    passive_status::{checked_root, git_location, inspection_git, worktree},
    success, validate_path,
};

const DIFF_OPTIONS: &[&str] = &[
    "--patch",
    "--full-index",
    "--no-ext-diff",
    "--no-textconv",
    "--no-color",
    "--no-relative",
    "--no-renames",
    "--ignore-submodules=dirty",
    "--submodule=short",
    "--src-prefix=a/",
    "--dst-prefix=b/",
];

struct DiffSource {
    root: PathBuf,
    index: PathBuf,
    control: IsolatedGit,
    options: Vec<String>,
}

impl DiffSource {
    fn new(root: PathBuf, index: PathBuf, path: &str) -> Result<Self, RepositoryError> {
        let (control, options) = worktree(&root, Some(path))?;
        Ok(Self {
            root,
            index,
            control,
            options,
        })
    }

    fn command(&self) -> Command {
        let mut command = self.control.worktree_command(&self.root);
        command
            .args(&self.options)
            .arg("--literal-pathspecs")
            .env("GIT_INDEX_FILE", &self.index);
        command
    }

    fn snapshot(
        &self,
        path: &str,
        area: RepositoryDiffArea,
    ) -> Result<RepositoryDiff, RepositoryError> {
        let mut command = self.command();
        command.args(["diff", "--raw", "-z"]).args(DIFF_OPTIONS);
        if area == RepositoryDiffArea::Staged {
            command.arg("--cached");
            let head = git_output(inspection_git(&self.root).args([
                "rev-parse",
                "--verify",
                "--quiet",
                "HEAD^{commit}",
            ]))?;
            if head.status.code() != Some(1) {
                command.arg(parse_oid(&success(head)?.stdout)?);
            }
        }
        command.args(["--", path]);
        let Some(output) = bounded_output(&mut command)? else {
            return Ok(diff_result(path, area, String::new(), true, false));
        };
        if output.is_empty() {
            return if area == RepositoryDiffArea::Unstaged {
                self.untracked(path)
            } else {
                Ok(diff_result(path, area, String::new(), false, false))
            };
        }
        let mut fields = output.splitn(3, |byte| *byte == 0);
        let raw = fields.next().unwrap_or_default();
        let literal_path = fields.next().unwrap_or_default();
        if area == RepositoryDiffArea::Unstaged
            && literal_path == path.as_bytes()
            && (raw.starts_with(b"::") || raw.ends_with(b" U"))
        {
            // Git's combined raw output can omit the patch. Read it separately
            // for inspection and keep conflict hunks out of the index action.
            return self.conflict_diff(path);
        }
        let diff_bytes = fields.next().and_then(|field| field.strip_prefix(b"\0"));
        let Some(diff_bytes) = diff_bytes.filter(|_| literal_path == path.as_bytes()) else {
            return Err(error(
                RepositoryErrorKind::Unsupported,
                "Git did not return a single diff for this exact path.",
            ));
        };
        let Ok(text) = std::str::from_utf8(diff_bytes) else {
            return Ok(diff_result(path, area, String::new(), true, false));
        };
        let binary = text.lines().any(|line| line.starts_with("Binary files "));
        let mut details = raw.split(|byte| *byte == b' ');
        let old = details.next().unwrap_or_default();
        let new = details.next().unwrap_or_default();
        let regular = matches!(
            (old, new),
            (b":100644", b"100644") | (b":100755", b"100755")
        );
        let hunk_staging =
            !binary && regular && raw.ends_with(b" M") && text.lines().any(hunk_header);
        Ok(diff_result(
            path,
            area,
            text.to_owned(),
            binary,
            hunk_staging,
        ))
    }

    fn conflict_diff(&self, path: &str) -> Result<RepositoryDiff, RepositoryError> {
        let conflict = bounded_output(
            self.command()
                .args(["diff", "--cc"])
                .args(DIFF_OPTIONS)
                .args(["--", path]),
        )?
        .and_then(|bytes| String::from_utf8(bytes).ok());
        let binary = conflict.is_none();
        Ok(diff_result(
            path,
            RepositoryDiffArea::Unstaged,
            conflict.unwrap_or_default(),
            binary,
            false,
        ))
    }

    fn untracked(&self, path: &str) -> Result<RepositoryDiff, RepositoryError> {
        let area = RepositoryDiffArea::Unstaged;
        let output = success(git_output(self.command().args([
            "ls-files",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            path,
        ]))?)?;
        if output.stdout.strip_suffix(b"\0") != Some(path.as_bytes()) {
            return Ok(diff_result(path, area, String::new(), false, false));
        }

        let file = self.root.join(path);
        // An untracked symlink has no regular file content in Git.
        if file.canonicalize().map_err(other)? != file
            || !fs::symlink_metadata(&file).map_err(other)?.is_file()
        {
            return Ok(diff_result(path, area, String::new(), true, false));
        }
        let mut bytes = Vec::new();
        crate::context::open_document(&self.root, Path::new(path))
            .map_err(other)?
            .take(MAX_DIFF_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(other)?;
        if bytes.len() as u64 > MAX_DIFF_FILE_BYTES || bytes.contains(&0) {
            return Ok(diff_result(path, area, String::new(), true, false));
        }
        let Ok(content) = String::from_utf8(bytes) else {
            return Ok(diff_result(path, area, String::new(), true, false));
        };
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
        Ok(diff_result(path, area, unified, false, false))
    }
}

pub(super) fn diff(
    root: &Path,
    path: &str,
    area: RepositoryDiffArea,
) -> Result<RepositoryDiff, RepositoryError> {
    validate_diff_path(path)?;
    let root = checked_root(root)?;
    let index = index_path(&root)?;
    DiffSource::new(root, index, path)?.snapshot(path, area)
}

pub(super) fn apply_hunk(
    root: &Path,
    reviewed: &RepositoryDiff,
    hunk: usize,
) -> Result<(), RepositoryError> {
    validate_diff_path(&reviewed.path)?;
    let root = checked_root(root)?;
    let index = index_path(&root)?;
    let lock = IndexLock::acquire(&index)?;
    let source = DiffSource::new(root, index.clone(), &reviewed.path)?;
    let current = source.snapshot(&reviewed.path, reviewed.area)?;
    if current != *reviewed {
        return Err(stale());
    }
    let patch = single_hunk(&current, hunk)?;

    // Hold Git's index lock while working on a separate copy. Publish only
    // after Git has applied the generated patch and the source still matches.
    let copy = source.control.path().join("index");
    fs::copy(&index, &copy).map_err(other)?;
    let mut command = source.command();
    command
        .env("GIT_INDEX_FILE", &copy)
        .args(["update-index", "--no-split-index"]);
    success(git_output(&mut command)?)?;

    let mut input = tempfile::tempfile().map_err(other)?;
    input.write_all(patch.as_bytes()).map_err(other)?;
    input.rewind().map_err(other)?;
    let mut command = source.command();
    command
        .env("GIT_INDEX_FILE", &copy)
        .args(["apply", "--cached", "--whitespace=nowarn"]);
    if reviewed.area == RepositoryDiffArea::Staged {
        command.arg("--reverse");
    }
    success(git_output(command.arg("-").stdin(input))?)?;
    let refreshed = DiffSource::new(source.root, index.clone(), &reviewed.path)?;
    if refreshed.snapshot(&reviewed.path, reviewed.area)? != current {
        return Err(stale());
    }
    lock.publish(&copy, &index)
}

fn index_path(root: &Path) -> Result<PathBuf, RepositoryError> {
    git_location(root, &["--path-format=absolute", "--git-path", "index"])
}

fn validate_diff_path(path: &str) -> Result<(), RepositoryError> {
    validate_path(Path::new(path))?;
    if path.contains('\0') || path.split('/').any(|part| matches!(part, "" | "." | "..")) {
        return Err(error(
            RepositoryErrorKind::InvalidPath,
            "Select an exact repository file path.",
        ));
    }
    Ok(())
}

fn diff_result(
    path: &str,
    area: RepositoryDiffArea,
    unified_diff: String,
    binary: bool,
    hunk_staging: bool,
) -> RepositoryDiff {
    RepositoryDiff {
        path: path.to_owned(),
        area,
        unified_diff,
        binary,
        hunk_staging,
    }
}

fn hunk_header(line: &str) -> bool {
    line.starts_with("@@ ")
}

fn single_hunk(diff: &RepositoryDiff, hunk: usize) -> Result<String, RepositoryError> {
    let unsupported = || {
        error(
            RepositoryErrorKind::Unsupported,
            "Select a text hunk in a tracked file modification.",
        )
    };
    if !diff.hunk_staging {
        return Err(unsupported());
    }
    let text = &diff.unified_diff;
    let mut offsets = text
        .split_inclusive('\n')
        .scan(0, |offset, line| {
            let start = *offset;
            *offset += line.len();
            Some((start, line))
        })
        .filter_map(|(offset, line)| hunk_header(line).then_some(offset));
    let header_end = offsets.next().ok_or_else(unsupported)?;
    let start = if hunk == 0 {
        header_end
    } else {
        offsets.nth(hunk - 1).ok_or_else(unsupported)?
    };
    let end = offsets.next().unwrap_or(text.len());
    Ok(format!("{}{}", &text[..header_end], &text[start..end]))
}

fn stale() -> RepositoryError {
    error(
        RepositoryErrorKind::Conflict,
        "This diff changed. Review the refreshed diff before moving a hunk.",
    )
}

fn bounded_output(command: &mut Command) -> Result<Option<Vec<u8>>, RepositoryError> {
    let mut stderr = tempfile::tempfile().map_err(other)?;
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(stderr.try_clone().map_err(other)?)
        .spawn()
        .map_err(other)?;
    let mut bytes = Vec::new();
    let read = child
        .stdout
        .take()
        .unwrap()
        .take(MAX_DIFF_FILE_BYTES + 1)
        .read_to_end(&mut bytes);
    if read.is_err() || bytes.len() as u64 > MAX_DIFF_FILE_BYTES {
        _ = child.kill();
        _ = child.wait();
        read.map_err(other)?;
        return Ok(None);
    }
    if !child.wait().map_err(other)?.success() {
        stderr.rewind().map_err(other)?;
        let mut detail = String::new();
        _ = stderr.take(4096).read_to_string(&mut detail);
        return Err(error(RepositoryErrorKind::Other, detail.trim()));
    }
    Ok(Some(bytes))
}

struct IndexLock {
    path: PathBuf,
    file: File,
    published: bool,
}

impl IndexLock {
    fn acquire(index: &Path) -> Result<Self, RepositoryError> {
        let mut path = index.as_os_str().to_owned();
        path.push(".lock");
        let path = PathBuf::from(path);
        let file = File::create_new(&path).map_err(|source| {
            if source.kind() == io::ErrorKind::AlreadyExists {
                error(
                    RepositoryErrorKind::Conflict,
                    "Another Git operation holds the index lock. Try again when it finishes.",
                )
            } else {
                other(source)
            }
        })?;
        Ok(Self {
            path,
            file,
            published: false,
        })
    }

    fn publish(mut self, copy: &Path, index: &Path) -> Result<(), RepositoryError> {
        let metadata = fs::symlink_metadata(index).map_err(other)?;
        if !metadata.is_file() {
            return Err(error(
                RepositoryErrorKind::InvalidPath,
                "The Git index must be a regular file.",
            ));
        }
        self.file
            .set_permissions(metadata.permissions())
            .map_err(other)?;
        io::copy(&mut File::open(copy).map_err(other)?, &mut self.file).map_err(other)?;
        self.file.sync_all().map_err(other)?;
        fs::rename(&self.path, index).map_err(other)?;
        self.published = true;
        Ok(())
    }
}

impl Drop for IndexLock {
    fn drop(&mut self) {
        if !self.published {
            _ = fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
#[path = "../../test/repository_hunks.rs"]
mod tests;
