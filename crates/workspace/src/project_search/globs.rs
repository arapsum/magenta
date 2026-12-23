use std::path::Path;

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use magenta_core::{ProjectSearchFilter, ProjectSearchQuery};

const MAX_FILTER_BYTES: usize = 1024;
const MAX_PATTERNS: usize = 32;

pub(super) struct Filters {
    include: GlobSet,
    exclude: GlobSet,
}

impl Filters {
    pub(super) fn new(query: &ProjectSearchQuery) -> Result<Self, ProjectSearchFilter> {
        Ok(Self {
            include: compile(&query.include, ProjectSearchFilter::Include)?,
            exclude: compile(&query.exclude, ProjectSearchFilter::Exclude)?,
        })
    }

    pub(super) fn matches(&self, path: &Path) -> bool {
        (self.include.is_empty() || self.include.is_match(path)) && !self.exclude.is_match(path)
    }
}

fn compile(value: &str, field: ProjectSearchFilter) -> Result<GlobSet, ProjectSearchFilter> {
    if value.len() > MAX_FILTER_BYTES {
        return Err(field);
    }
    let mut builder = GlobSetBuilder::new();
    for (index, pattern) in patterns(value).enumerate() {
        if index >= MAX_PATTERNS {
            return Err(field);
        }
        let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
        let pattern = if pattern.ends_with('/') {
            format!("{pattern}**")
        } else if !pattern.contains('/') {
            format!("**/{pattern}")
        } else {
            pattern.to_owned()
        };
        builder.add(
            GlobBuilder::new(&pattern)
                .literal_separator(true)
                .backslash_escape(true)
                .build()
                .map_err(|_| field)?,
        );
    }
    builder.build().map_err(|_| field)
}

// A comma separates patterns outside a brace group or character class.
fn patterns(value: &str) -> impl Iterator<Item = &str> {
    let (mut braces, mut class, mut escaped) = (0_usize, false, false);
    value
        .split(move |ch| {
            if std::mem::take(&mut escaped) {
                return false;
            }
            match ch {
                '\\' => escaped = true,
                ']' if class => class = false,
                _ if class => (),
                '[' => class = true,
                '{' => braces += 1,
                '}' => braces = braces.saturating_sub(1),
                ',' if braces == 0 => return true,
                _ => (),
            }
            false
        })
        .map(str::trim)
        .filter(|pattern| !pattern.is_empty())
}
