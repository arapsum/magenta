use std::{
    io,
    path::{Component, Path, PathBuf},
};

pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
pub const MAX_FILE_BYTES_USIZE: usize = 1024 * 1024;
pub const MAX_PATCH_BYTES: usize = 256 * 1024;
pub const MAX_READ_OUTPUT_BYTES: usize = 256 * 1024;
pub const MAX_SEARCH_RESULTS: usize = 100;
pub const MAX_SEARCH_OUTPUT_BYTES: usize = 128 * 1024;
pub const MAX_LIST_ENTRIES: usize = 500;

pub fn canonical_root(root: &Path) -> io::Result<PathBuf> {
    let root = root.canonicalize()?;
    if !root.is_dir() {
        return Err(invalid("workspace root is not a directory"));
    }
    Ok(root)
}

pub fn safe_path(root: &Path, relative: &str, must_exist: bool) -> io::Result<PathBuf> {
    let relative_path = validate_relative(relative)?;
    let candidate = root.join(relative_path);
    if candidate.exists() {
        let canonical = candidate.canonicalize()?;
        if !canonical.starts_with(root) {
            return Err(invalid("the resolved path is outside the workspace"));
        }
        exclude_git(canonical.strip_prefix(root).unwrap_or(&canonical))?;
        return Ok(canonical);
    }
    if must_exist {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "workspace path does not exist",
        ));
    }

    let mut parent = candidate
        .parent()
        .ok_or_else(|| invalid("workspace path has no parent"))?;
    while !parent.exists() {
        parent = parent
            .parent()
            .ok_or_else(|| invalid("workspace path has no existing parent"))?;
    }
    let remainder = candidate.strip_prefix(parent).map_err(io::Error::other)?;
    let parent = parent.canonicalize()?;
    let relative_parent = parent
        .strip_prefix(root)
        .map_err(|_| invalid("the destination parent is outside the workspace"))?;
    exclude_git(relative_parent)?;
    Ok(parent.join(remainder))
}

pub fn validate_relative(relative: &str) -> io::Result<&Path> {
    let relative_path = Path::new(relative);
    if relative.trim().is_empty() || relative_path.is_absolute() {
        return Err(invalid("workspace paths must be non-empty and relative"));
    }
    if relative_path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(invalid(
            "workspace paths cannot escape through parent components",
        ));
    }
    exclude_git(relative_path)?;
    Ok(relative_path)
}

pub fn mutation_target(root: &Path, relative: &str, must_exist: bool) -> io::Result<PathBuf> {
    let target = safe_path(root, relative, must_exist)?;
    if protected_target(root, relative, &target) {
        return Err(invalid("protected workspace paths cannot be modified"));
    }
    Ok(target)
}

pub fn protected_target(root: &Path, relative: &str, target: &Path) -> bool {
    protected_path(Path::new(relative)) || target.strip_prefix(root).is_ok_and(protected_path)
}

pub fn protected(relative: &str) -> bool {
    Path::new(relative).file_name().is_some_and(protected_name)
}

fn protected_path(path: &Path) -> bool {
    path.components()
        .any(|component| protected_name(component.as_os_str()))
}

fn protected_name(name: &std::ffi::OsStr) -> bool {
    let name = name.to_string_lossy();
    name == ".env"
        || name.starts_with(".env.")
        || matches!(name.as_ref(), ".npmrc" | ".pypirc" | ".netrc")
        || matches!(
            name.as_ref(),
            "id_rsa" | "id_dsa" | "id_ecdsa" | "id_ed25519"
        )
        || matches!(
            Path::new(name.as_ref())
                .extension()
                .and_then(|value| value.to_str()),
            Some("pem" | "key" | "p12" | "pfx")
        )
}

fn exclude_git(path: &Path) -> io::Result<()> {
    if path
        .components()
        .any(|component| component.as_os_str().eq_ignore_ascii_case(".git"))
    {
        return Err(invalid("the .git directory is not available to the agent"));
    }
    Ok(())
}

pub fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
