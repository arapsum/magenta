use std::ops::Range;

use magenta_core::{PromptStoreError, PromptTemplate};
use thiserror::Error;

mod portable;
pub use portable::{
    PromptImportStatus, PromptLibraryFileError, prompt_import_statuses, read_prompt_library,
    save_prompt_library,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PromptExpansionError {
    #[error("Fill in every prompt variable.")]
    MissingValues,
    #[error("The prompt is empty.")]
    Empty,
    #[error("The expanded prompt exceeds 1 MiB.")]
    TooLarge,
    #[error("A prompt can have at most 32 distinct variables.")]
    TooManyVariables,
}

/// A saved prompt with optional plain-text placeholders such as `{{project name}}`.
#[derive(Debug, Clone)]
pub struct PromptPattern {
    body: String,
    variables: Vec<String>,
    parts: Vec<Part>,
    too_many_variables: bool,
}

#[derive(Debug, Clone)]
struct Part {
    range: Range<usize>,
    variable: Option<usize>,
}

impl PromptPattern {
    pub const MAX_VARIABLES: usize = 32;
    pub const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

    /// Recognizes double-brace placeholders with Unicode alphanumeric characters,
    /// spaces, hyphens, and underscores. Braces in groups of three or more remain literal.
    /// A backslash before a valid placeholder escapes it and is removed when rendering.
    #[must_use]
    pub fn parse(body: &str) -> Self {
        let mut pattern = Self {
            body: body.to_owned(),
            variables: Vec::new(),
            parts: Vec::new(),
            too_many_variables: false,
        };
        let bytes = body.as_bytes();
        let mut text_start = 0;
        for (start, _) in body.match_indices("{{") {
            if start > 0 && bytes[start - 1] == b'{' {
                continue;
            }
            let content_start = start + 2;
            let remainder = &body[content_start..];
            let name_len = remainder
                .find(|ch: char| !ch.is_alphanumeric() && !matches!(ch, ' ' | '-' | '_'))
                .unwrap_or(remainder.len());
            let close = content_start + name_len;
            if !body[close..].starts_with("}}") || bytes.get(close + 2) == Some(&b'}') {
                continue;
            }
            let name = body[content_start..close].trim();
            if name.is_empty() {
                continue;
            }
            if start > 0 && bytes[start - 1] == b'\\' {
                pattern.push_literal(text_start..start - 1);
                text_start = start;
                continue;
            }
            let variable = if let Some(index) = pattern.variables.iter().position(|key| key == name)
            {
                index
            } else {
                let index = pattern.variables.len();
                if index == Self::MAX_VARIABLES {
                    pattern.too_many_variables = true;
                    continue;
                }
                pattern.variables.push(name.to_owned());
                index
            };
            let end = close + 2;
            pattern.push_literal(text_start..start);
            pattern.parts.push(Part {
                range: start..end,
                variable: Some(variable),
            });
            text_start = end;
        }
        pattern.push_literal(text_start..body.len());
        pattern
    }

    /// Returns case-sensitive variable names in first-appearance order.
    #[must_use]
    pub fn variables(&self) -> &[String] {
        &self.variables
    }

    /// Renders the supplied values, leaving missing or blank values as placeholders.
    /// Output exceeding the size limit ends in an ellipsis.
    #[must_use]
    pub fn preview(&self, values: &[String]) -> String {
        let values = self.filled_values(values);
        let mut preview = String::new();
        for chunk in self.chunks(&values) {
            let available = Self::MAX_OUTPUT_BYTES - preview.len();
            if chunk.len() <= available {
                preview.push_str(chunk);
                continue;
            }
            let ellipsis = '…';
            if let Some(available) = available.checked_sub(ellipsis.len_utf8()) {
                preview.push_str(&chunk[..chunk.floor_char_boundary(available)]);
            } else {
                let limit = Self::MAX_OUTPUT_BYTES - ellipsis.len_utf8();
                preview.truncate(preview.floor_char_boundary(limit));
            }
            preview.push(ellipsis);
            break;
        }
        preview
    }

    /// Renders the exact prompt if all variables have a value and the result can be inserted.
    #[must_use]
    pub fn expand(&self, values: &[String]) -> Option<String> {
        self.try_expand(values).ok()
    }

    /// Renders the exact prompt if all variables have a value and the result can be inserted.
    ///
    /// # Errors
    ///
    /// Returns an error for missing or blank values, an empty result, more than 32
    /// distinct variables, or a result exceeding 1 MiB.
    pub fn try_expand(&self, values: &[String]) -> Result<String, PromptExpansionError> {
        if self.too_many_variables {
            return Err(PromptExpansionError::TooManyVariables);
        }
        let values = self.filled_values(values);
        if values.len() != self.variables.len() || values.contains(&None) {
            return Err(PromptExpansionError::MissingValues);
        }
        let len = self
            .chunks(&values)
            .try_fold(0usize, |len, chunk| {
                len.checked_add(chunk.len())
                    .filter(|len| *len <= Self::MAX_OUTPUT_BYTES)
            })
            .ok_or(PromptExpansionError::TooLarge)?;
        let mut expanded = String::with_capacity(len);
        for chunk in self.chunks(&values) {
            expanded.push_str(chunk);
        }
        if expanded.trim().is_empty() {
            return Err(PromptExpansionError::Empty);
        }
        Ok(expanded)
    }

    fn push_literal(&mut self, range: Range<usize>) {
        if !range.is_empty() {
            self.parts.push(Part {
                range,
                variable: None,
            });
        }
    }

    fn filled_values<'a>(&self, values: &'a [String]) -> Vec<Option<&'a str>> {
        values
            .iter()
            .take(self.variables.len())
            .map(|value| (!value.trim().is_empty()).then_some(value.as_str()))
            .collect()
    }

    fn chunks<'a>(&'a self, values: &'a [Option<&str>]) -> impl Iterator<Item = &'a str> {
        self.parts.iter().map(|part| {
            part.variable
                .and_then(|index| values.get(index).copied().flatten())
                .unwrap_or_else(|| &self.body[part.range.clone()])
        })
    }
}

/// Returns matching template indices ordered by the number of terms in the name,
/// then alphabetically by name. Each term can match either the name or the body.
#[must_use]
pub fn search_prompts(templates: &[PromptTemplate], query: &str) -> Vec<usize> {
    let query = query.to_lowercase();
    let terms = query.split_whitespace().collect::<Vec<_>>();
    let mut matches = templates
        .iter()
        .enumerate()
        .filter_map(|(index, template)| {
            let name = template.name.to_lowercase();
            let name_matches = terms.iter().filter(|term| name.contains(**term)).count();
            if name_matches < terms.len() {
                let body = template.body.to_lowercase();
                if !terms
                    .iter()
                    .all(|term| name.contains(term) || body.contains(term))
                {
                    return None;
                }
            }
            Some((std::cmp::Reverse(name_matches), name, index))
        })
        .collect::<Vec<_>>();
    matches.sort_unstable();
    matches.into_iter().map(|(_, _, index)| index).collect()
}

/// Validates new or edited prompt content and normalizes its name.
///
/// # Errors
///
/// Returns a message for invalid or duplicate names, a blank body, or too many variables.
pub fn validate_prompt(
    templates: &[PromptTemplate],
    replacing: Option<usize>,
    name: &str,
    body: &str,
) -> Result<PromptTemplate, &'static str> {
    let template = PromptTemplate {
        name: name.trim().to_owned(),
        body: body.to_owned(),
    };
    template.validate().map_err(|error| match error {
        PromptStoreError::InvalidName => "Enter a single-line name up to 100 characters.",
        PromptStoreError::EmptyBody => "Enter a prompt.",
        _ => "Check the prompt name and content.",
    })?;
    let normalized_name = template.name.to_lowercase();
    if templates.iter().enumerate().any(|(index, existing)| {
        Some(index) != replacing && existing.name.to_lowercase() == normalized_name
    }) {
        return Err("A prompt with this name already exists.");
    }
    if PromptPattern::parse(body).too_many_variables {
        return Err("A prompt can have at most 32 distinct variables.");
    }
    Ok(template)
}

#[cfg(test)]
#[path = "../test/prompts.rs"]
mod tests;
