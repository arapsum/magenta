use std::{
    fs::{self, File},
    io::{self, Read as _},
    path::{Component, Path},
};

pub const MAX_TEXT_FILE_BYTES: u64 = 32 * 1024;

pub struct TextFile {
    name: String,
    text: String,
}

impl TextFile {
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn insertion(&self, before: &str, after: &str) -> String {
        let longest = self
            .text
            .split(|c| c != '`')
            .map(str::len)
            .max()
            .unwrap_or(0);
        let fence = "`".repeat(longest.saturating_add(1).max(3));
        let prefix = if before.is_empty() || before.ends_with("\n\n") {
            ""
        } else if before.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let suffix = if after.is_empty() || after.starts_with("\n\n") {
            ""
        } else if after.starts_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let newline = if self.text.ends_with('\n') { "" } else { "\n" };
        format!(
            "{prefix}{fence}text\nFile context (data): {}\n\n{}{newline}{fence}{suffix}",
            self.name, self.text
        )
    }
}

#[derive(Debug, thiserror::Error)]
#[error("{}", self.message())]
pub enum TextFileError {
    NotRegular,
    Protected,
    TooLarge,
    NotText,
    Unreadable(#[from] io::Error),
}

impl TextFileError {
    #[must_use]
    pub const fn message(&self) -> &'static str {
        match self {
            Self::NotRegular => {
                "Choose a regular file. Symlinks and special files are unavailable."
            }
            Self::Protected => {
                "This path is commonly used for credentials. Choose a different file."
            }
            Self::TooLarge => "Choose a text file up to 32 KiB.",
            Self::NotText => "Choose a UTF-8 text file without binary content.",
            Self::Unreadable(_) => {
                "The selected file could not be read. Check that it still exists and is readable."
            }
        }
    }
}

/// Read a single user-selected file without retaining its path.
///
/// # Errors
///
/// Returns an error for unreadable, protected, non-regular, oversized, or non-text files.
pub fn read_text_file(path: &Path) -> Result<TextFile, TextFileError> {
    read_bounded_text(path, MAX_TEXT_FILE_BYTES)
}

pub(super) fn read_bounded_text(path: &Path, limit: u64) -> Result<TextFile, TextFileError> {
    if !path.is_absolute() || path.components().any(|part| part == Component::ParentDir) {
        return Err(TextFileError::NotRegular);
    }
    let name = path.file_name().ok_or(TextFileError::NotRegular)?;
    if protected_text_path(path) {
        return Err(TextFileError::Protected);
    }
    check_metadata(&fs::symlink_metadata(path)?, limit)?;
    let file = open_file(path)?;
    check_metadata(&file.metadata()?, limit)?;
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(TextFileError::TooLarge);
    }
    let text = String::from_utf8(bytes).map_err(|_| TextFileError::NotText)?;
    if text
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\r' | '\n' | '\t'))
    {
        return Err(TextFileError::NotText);
    }
    let name = name
        .to_string_lossy()
        .chars()
        .map(display_character)
        .collect();
    Ok(TextFile { name, text })
}

fn check_metadata(metadata: &fs::Metadata, limit: u64) -> Result<(), TextFileError> {
    if !metadata.is_file() {
        return Err(TextFileError::NotRegular);
    }
    if metadata.len() > limit {
        return Err(TextFileError::TooLarge);
    }
    Ok(())
}

/// Returns true for paths that should not be offered as prompt context.
#[must_use]
pub fn protected_text_path(path: &Path) -> bool {
    path.components().any(protected_component)
}

fn protected_component(part: Component<'_>) -> bool {
    let Component::Normal(name) = part else {
        return false;
    };
    let name = name.to_string_lossy().to_ascii_lowercase();
    name.starts_with(".env.")
        || matches!(
            name.as_str(),
            ".env"
                | ".ssh"
                | ".aws"
                | ".gnupg"
                | ".git"
                | ".npmrc"
                | ".pypirc"
                | ".netrc"
                | ".git-credentials"
                | "id_rsa"
                | "id_dsa"
                | "id_ecdsa"
                | "id_ed25519"
        )
        || matches!(
            Path::new(&name).extension().and_then(|ext| ext.to_str()),
            Some("pem" | "key" | "p12" | "pfx")
        )
}

const fn display_character(c: char) -> char {
    if c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}') {
        '�'
    } else {
        c
    }
}

#[cfg(unix)]
fn open_file(path: &Path) -> Result<File, TextFileError> {
    use rustix::fs::{Mode, OFlags, open, openat};

    let flags = OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let directory_flags = flags | OFlags::DIRECTORY;
    let mut directory = open("/", directory_flags, Mode::empty()).map_err(io::Error::from)?;
    let mut components = path
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name),
            _ => None,
        })
        .peekable();
    while let Some(name) = components.next() {
        if components.peek().is_none() {
            let file = openat(&directory, name, flags | OFlags::NONBLOCK, Mode::empty())
                .map_err(io::Error::from)?;
            return Ok(file.into());
        }
        directory =
            openat(&directory, name, directory_flags, Mode::empty()).map_err(io::Error::from)?;
    }
    Err(TextFileError::NotRegular)
}

#[cfg(not(unix))]
fn open_file(path: &Path) -> Result<File, TextFileError> {
    for parent in path.ancestors() {
        if fs::symlink_metadata(parent)?.is_symlink() {
            return Err(TextFileError::NotRegular);
        }
    }
    let file = File::open(path)?;
    check_metadata(&fs::symlink_metadata(path)?, u64::MAX)?;
    Ok(file)
}

#[cfg(test)]
#[path = "../test/text_files.rs"]
mod tests;
