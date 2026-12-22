use std::{
    collections::HashMap,
    fs::{self, File},
    io::Read as _,
    path::Path,
};

use magenta_core::{PromptStoreError, PromptTemplate};
use serde::{Deserialize, Serialize};

use super::PromptPattern;
use crate::ExportError;

const FORMAT: &str = "magenta.prompt-library";
const VERSION: u64 = 1;
const MAX_FILE_BYTES: usize = 4 * 1024 * 1024;
const MAX_TEMPLATES: usize = 1_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PromptLibraryFileError {
    #[error("Could not read the selected JSON file.")]
    Read,
    #[error("Choose a regular JSON file.")]
    FileType,
    #[error("Portable prompt libraries must fit within 4 MiB and 1,000 prompts.")]
    TooLarge,
    #[error("The selected JSON is not a Magenta prompt library.")]
    InvalidFormat,
    #[error("This version of Magenta cannot read that portable library version.")]
    Version,
    #[error("The library contains a prompt with an invalid name or body.")]
    InvalidPrompt,
    #[error("The file repeats a prompt name. Give each entry a unique name and try again.")]
    Duplicate,
    #[error("Each prompt body must fit within 1 MiB and 32 distinct variables.")]
    PromptTooLarge,
    #[error("Choose a new filename. The existing file was kept.")]
    AlreadyExists,
    #[error("Could not create the JSON library file.")]
    Write,
}

#[derive(Deserialize)]
struct Header {
    format: String,
    version: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Library<Format, Templates> {
    format: Format,
    version: u64,
    templates: Templates,
}

/// Load a bounded, validated portable library from a user-selected file.
///
/// # Errors
/// Returns an error if the source is unavailable, invalid or exceeds the portable limits.
pub fn read_prompt_library(path: &Path) -> Result<Vec<PromptTemplate>, PromptLibraryFileError> {
    let file_type = fs::metadata(path).map_err(|_| PromptLibraryFileError::Read)?;
    if !file_type.is_file() {
        return Err(PromptLibraryFileError::FileType);
    }
    let file = File::open(path).map_err(|_| PromptLibraryFileError::Read)?;
    let metadata = file.metadata().map_err(|_| PromptLibraryFileError::Read)?;
    if !metadata.is_file() {
        return Err(PromptLibraryFileError::FileType);
    }
    let max_bytes = u64::try_from(MAX_FILE_BYTES).unwrap_or(u64::MAX - 1);
    if metadata.len() > max_bytes {
        return Err(PromptLibraryFileError::TooLarge);
    }
    let mut bytes = Vec::new();
    file.take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| PromptLibraryFileError::Read)?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err(PromptLibraryFileError::TooLarge);
    }
    let header: Header =
        serde_json::from_slice(&bytes).map_err(|_| PromptLibraryFileError::InvalidFormat)?;
    if header.format != FORMAT {
        return Err(PromptLibraryFileError::InvalidFormat);
    }
    if header.version != VERSION {
        return Err(PromptLibraryFileError::Version);
    }
    let library: Library<String, Vec<PromptTemplate>> =
        serde_json::from_slice(&bytes).map_err(|_| PromptLibraryFileError::InvalidFormat)?;
    validate_portable(&library.templates)?;
    Ok(library.templates)
}

/// Write a portable snapshot without replacing an existing file.
///
/// # Errors
/// Returns an error if the snapshot cannot be encoded or the file cannot be created.
pub fn save_prompt_library(
    path: &Path,
    templates: &[PromptTemplate],
) -> Result<(), PromptLibraryFileError> {
    validate_portable(templates)?;
    let mut json = serde_json::to_string_pretty(&Library {
        format: FORMAT,
        version: VERSION,
        templates,
    })
    .map_err(|_| PromptLibraryFileError::Write)?;
    json.push('\n');
    if json.len() > MAX_FILE_BYTES {
        return Err(PromptLibraryFileError::TooLarge);
    }
    crate::export::write_new(path, &json).map_err(|error| match error {
        ExportError::AlreadyExists => PromptLibraryFileError::AlreadyExists,
        _ => PromptLibraryFileError::Write,
    })
}

fn validate_portable(templates: &[PromptTemplate]) -> Result<(), PromptLibraryFileError> {
    if templates.len() > MAX_TEMPLATES
        || templates.iter().fold(0_usize, |bytes, template| {
            bytes
                .saturating_add(template.name.len())
                .saturating_add(template.body.len())
        }) > MAX_FILE_BYTES
    {
        return Err(PromptLibraryFileError::TooLarge);
    }
    PromptTemplate::validate_all(templates).map_err(|error| match error {
        PromptStoreError::DuplicateName => PromptLibraryFileError::Duplicate,
        _ => PromptLibraryFileError::InvalidPrompt,
    })?;
    if templates.iter().any(|template| {
        template.body.len() > PromptPattern::MAX_OUTPUT_BYTES
            || PromptPattern::parse(&template.body).too_many_variables
    }) {
        return Err(PromptLibraryFileError::PromptTooLarge);
    }
    Ok(())
}

/// How an incoming template compares to a saved template of the same name.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PromptImportStatus {
    New,
    Identical,
    NameInUse,
}

/// Classify a validated batch in file order. A collision never replaces a saved template.
#[must_use]
pub fn prompt_import_statuses(
    saved: &[PromptTemplate],
    incoming: &[PromptTemplate],
) -> Vec<PromptImportStatus> {
    let names: HashMap<_, _> = saved
        .iter()
        .map(|template| (template.name.to_lowercase(), template))
        .collect();
    incoming
        .iter()
        .map(|template| match names.get(&template.name.to_lowercase()) {
            None => PromptImportStatus::New,
            Some(saved) if *saved == template => PromptImportStatus::Identical,
            Some(_) => PromptImportStatus::NameInUse,
        })
        .collect()
}

#[cfg(test)]
#[path = "../../test/prompts/portable.rs"]
mod tests;
