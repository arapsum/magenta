use std::collections::HashSet;

use serde::{Deserialize, Serialize};

/// A named prompt with its original, unexpanded body.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PromptTemplate {
    pub name: String,
    pub body: String,
}

impl PromptTemplate {
    pub const MAX_NAME_CHARS: usize = 100;

    /// # Errors
    ///
    /// Returns an error for an invalid name or a blank body.
    pub fn validate(&self) -> Result<(), PromptStoreError> {
        if self.name.is_empty()
            || self.name.trim() != self.name
            || self.name.chars().count() > Self::MAX_NAME_CHARS
            || self.name.contains([
                '\n', '\r', '\u{000b}', '\u{000c}', '\u{0085}', '\u{2028}', '\u{2029}',
            ])
        {
            return Err(PromptStoreError::InvalidName);
        }
        if self.body.trim().is_empty() {
            return Err(PromptStoreError::EmptyBody);
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Returns an error for an invalid template or a duplicate lowercase name.
    pub fn validate_all(templates: &[Self]) -> Result<(), PromptStoreError> {
        let mut names = HashSet::with_capacity(templates.len());
        for template in templates {
            template.validate()?;
            if !names.insert(template.name.to_lowercase()) {
                return Err(PromptStoreError::DuplicateName);
            }
        }
        Ok(())
    }
}

/// Errors suitable for display without exposing prompt or filesystem details.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PromptStoreError {
    #[error("Could not read the prompt library.")]
    Read,
    #[error("Could not save the prompt library.")]
    Write,
    #[error("The prompt library file is invalid.")]
    InvalidData,
    #[error("This version of Magenta cannot read the prompt library format.")]
    UnsupportedVersion,
    #[error("Enter a single-line name of 1 to 100 characters without leading or trailing spaces.")]
    InvalidName,
    #[error("A prompt already uses that name.")]
    DuplicateName,
    #[error("Enter a prompt body.")]
    EmptyBody,
    #[error("The prompt library changed since it was loaded.")]
    Conflict,
}

/// Local prompt persistence. Call these operations from a background worker.
pub trait PromptStore: Send + Sync {
    /// Reads the saved templates in library order.
    ///
    /// # Errors
    ///
    /// Returns an error if the library cannot be read or its data is invalid.
    fn load(&self) -> Result<Vec<PromptTemplate>, PromptStoreError>;

    /// Replaces the library if its current contents still match `expected`.
    ///
    /// # Errors
    ///
    /// Returns an error if validation, reading, or writing fails, or if the
    /// library changed since `expected` was loaded.
    fn save(
        &self,
        expected: &[PromptTemplate],
        templates: &[PromptTemplate],
    ) -> Result<(), PromptStoreError>;
}
