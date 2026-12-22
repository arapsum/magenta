use std::{
    ops::RangeInclusive,
    path::{Path, PathBuf},
};

use magenta_core::{WorkspaceError, estimate_text_tokens};
use sha2::{Digest as _, Sha256};

use super::ProjectCatalog;

pub const MAX_PROJECT_EXCERPTS: usize = 4;
const MAX_EXCERPT_BYTES: usize = 8 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectExcerpt {
    root: PathBuf,
    path: String,
    lines: Option<RangeInclusive<usize>>,
    content: String,
    file_digest: [u8; 32],
}

impl ProjectExcerpt {
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub fn label(&self) -> String {
        self.lines.as_ref().map_or_else(
            || self.path.clone(),
            |lines| format!("{}:{}–{}", self.path, lines.start(), lines.end()),
        )
    }

    #[must_use]
    pub fn content(&self) -> &str {
        &self.content
    }

    #[must_use]
    pub fn estimated_tokens(&self) -> u64 {
        estimate_text_tokens(&self.provider_data().to_string())
    }

    pub(crate) fn provider_data(&self) -> serde_json::Value {
        serde_json::json!({
            "source": self.label(),
            "content": self.content,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectExcerptError {
    #[error("the project file could not be read for attachment")]
    Unavailable(#[source] WorkspaceError),
    #[error("the project file changed since preview")]
    Changed,
    #[error("the selected lines are unavailable")]
    RangeUnavailable,
    #[error("the file excerpt is larger than 8 KiB")]
    TooLarge,
    #[error("the excerpt belongs to a different project")]
    WrongProject,
    #[error("the message has more than four file excerpts")]
    TooMany,
}

impl ProjectCatalog {
    /// Reads the committed file and prepares a preview for the selected lines.
    ///
    /// # Errors
    /// Returns an error for invalid, protected, changed, or oversized files and excerpts.
    pub async fn preview_excerpt(
        &self,
        root: PathBuf,
        path: String,
        lines: Option<RangeInclusive<usize>>,
        displayed: &str,
    ) -> Result<ProjectExcerpt, ProjectExcerptError> {
        let current = self.read_excerpt_source(&root, &path).await?;
        if current != displayed {
            return Err(ProjectExcerptError::Changed);
        }
        let content = excerpt_content(&current, lines.as_ref())?;
        let excerpt = ProjectExcerpt {
            root,
            path,
            lines,
            content: content.to_owned(),
            file_digest: Sha256::digest(current.as_bytes()).into(),
        };
        if excerpt.provider_data().to_string().len() > MAX_EXCERPT_BYTES {
            return Err(ProjectExcerptError::TooLarge);
        }
        Ok(excerpt)
    }

    pub(crate) async fn validate_excerpts(
        &self,
        root: &Path,
        excerpts: &[ProjectExcerpt],
    ) -> Result<(), ProjectExcerptError> {
        if excerpts.len() > MAX_PROJECT_EXCERPTS {
            return Err(ProjectExcerptError::TooMany);
        }
        if excerpts.iter().any(|excerpt| excerpt.root != root) {
            return Err(ProjectExcerptError::WrongProject);
        }
        for excerpt in excerpts {
            let current = self.read_excerpt_source(root, &excerpt.path).await?;
            let current_digest: [u8; 32] = Sha256::digest(current.as_bytes()).into();
            if current_digest != excerpt.file_digest {
                return Err(ProjectExcerptError::Changed);
            }
        }
        Ok(())
    }

    async fn read_excerpt_source(
        &self,
        root: &Path,
        path: &str,
    ) -> Result<String, ProjectExcerptError> {
        self.browser
            .read_context_document(root.to_path_buf(), path.to_owned())
            .await
            .map_err(ProjectExcerptError::Unavailable)
    }
}

fn excerpt_content<'a>(
    content: &'a str,
    lines: Option<&RangeInclusive<usize>>,
) -> Result<&'a str, ProjectExcerptError> {
    let Some(lines) = lines else {
        return Ok(content);
    };
    let length = lines
        .end()
        .checked_sub(*lines.start())
        .ok_or(ProjectExcerptError::RangeUnavailable)?;
    let start = lines
        .start()
        .checked_sub(1)
        .ok_or(ProjectExcerptError::RangeUnavailable)?;
    let start_offset = if start == 0 {
        0
    } else {
        content
            .match_indices('\n')
            .nth(start - 1)
            .ok_or(ProjectExcerptError::RangeUnavailable)?
            .0
            + 1
    };
    let rest = &content[start_offset..];
    let mut end = 0;
    let mut remaining = rest.split_inclusive('\n');
    for _ in 0..=length {
        end += remaining
            .next()
            .ok_or(ProjectExcerptError::RangeUnavailable)?
            .len();
    }
    Ok(&rest[..end])
}
