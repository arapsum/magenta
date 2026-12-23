//! Bounded, local content search over the same paths as Quick Open.

mod globs;

use std::{
    io::{self, Read as _},
    ops::Range,
    path::Path,
};

use magenta_core::{
    MAX_PROJECT_SEARCH_QUERY_BYTES, ProjectSearchCancellation, ProjectSearchQuery,
    ProjectSearchResult, ProjectSearchResults,
};
use regex::{Regex, RegexBuilder};

use crate::{context, path, quick_open};

const SCAN_BUDGET: u64 = 64 * 1024 * 1024;
const PREVIEW_BEFORE: usize = 36;
const PREVIEW_AFTER: usize = 176;

pub(super) fn search(
    root: &Path,
    query: &ProjectSearchQuery,
    cancellation: &ProjectSearchCancellation,
) -> io::Result<ProjectSearchResults> {
    check_cancelled(cancellation)?;
    if query.text.is_empty() {
        return Ok(ProjectSearchResults::default());
    }
    if query.text.len() > MAX_PROJECT_SEARCH_QUERY_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "project search query exceeds 4 KiB",
        ));
    }
    let filters = match globs::Filters::new(query) {
        Ok(filters) => filters,
        Err(field) => {
            return Ok(ProjectSearchResults {
                invalid_filter: Some(field),
                ..ProjectSearchResults::default()
            });
        }
    };
    let pattern = literal_pattern(query)?;
    let files = quick_open::collect_paths(
        root,
        quick_open::MAX_FILES,
        |path| filters.matches(path),
        || cancellation.is_cancelled(),
    )?;
    let mut results = ProjectSearchResults {
        incomplete: files.incomplete,
        ..ProjectSearchResults::default()
    };
    let mut remaining = SCAN_BUDGET;
    let mut output_bytes = 0;
    for relative in files.paths {
        check_cancelled(cancellation)?;
        match read_file(root, &relative, &mut remaining) {
            Ok(SearchFile::Text(content)) => {
                if !append_matches(
                    &pattern,
                    &relative,
                    &content,
                    &mut results,
                    &mut output_bytes,
                ) {
                    results.incomplete = true;
                    break;
                }
            }
            Ok(SearchFile::NonText) => (),
            Ok(SearchFile::Skipped) | Err(_) => results.incomplete = true,
            Ok(SearchFile::BudgetExhausted) => {
                results.incomplete = true;
                break;
            }
        }
    }
    check_cancelled(cancellation)?;
    Ok(results)
}

fn check_cancelled(cancellation: &ProjectSearchCancellation) -> io::Result<()> {
    if cancellation.is_cancelled() {
        Err(io::ErrorKind::Interrupted.into())
    } else {
        Ok(())
    }
}

fn literal_pattern(query: &ProjectSearchQuery) -> io::Result<Regex> {
    let text = query.text.replace("\r\n", "\n");
    let mut literal = regex::escape(&text).replace('\n', r"\r?\n");
    if query.whole_word {
        literal = format!(r"\b{{start-half}}{literal}\b{{end-half}}");
    }
    RegexBuilder::new(&literal)
        .case_insensitive(!query.match_case)
        .build()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))
}

enum SearchFile {
    Text(String),
    NonText,
    Skipped,
    BudgetExhausted,
}

fn read_file(root: &Path, relative: &str, remaining: &mut u64) -> io::Result<SearchFile> {
    if *remaining == 0 {
        return Ok(SearchFile::BudgetExhausted);
    }
    // This descriptor-based read also rejects a symlink created after the walk.
    let file = context::open_document(root, Path::new(relative))?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > path::MAX_FILE_BYTES {
        return Ok(SearchFile::Skipped);
    }
    let limit = (*remaining).min(path::MAX_FILE_BYTES);
    if metadata.len() > limit {
        return Ok(SearchFile::BudgetExhausted);
    }
    let mut bytes = Vec::new();
    let read = file.take(limit + 1).read_to_end(&mut bytes);
    let read_size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    *remaining = remaining.saturating_sub(read_size);
    read?;
    if read_size > path::MAX_FILE_BYTES {
        return Ok(SearchFile::Skipped);
    }
    if read_size > limit {
        return Ok(SearchFile::BudgetExhausted);
    }
    if bytes.contains(&0) {
        return Ok(SearchFile::NonText);
    }
    Ok(String::from_utf8(bytes).map_or(SearchFile::NonText, SearchFile::Text))
}

fn append_matches(
    pattern: &Regex,
    relative: &str,
    content: &str,
    results: &mut ProjectSearchResults,
    output_bytes: &mut usize,
) -> bool {
    let mut previous = 0;
    let mut line_start = 0;
    let mut line = 0;
    let mut column = 0;
    for hit in pattern.find_iter(content) {
        if results.matches.len() >= path::MAX_SEARCH_RESULTS {
            return false;
        }
        for (index, _) in content[previous..hit.start()].match_indices('\n') {
            line += 1;
            line_start = previous + index + 1;
            column = 0;
        }
        column += content[line_start.max(previous)..hit.start()]
            .chars()
            .count();
        previous = hit.start();

        let (snippet, highlight) = preview(content, line_start, hit.range());
        *output_bytes += relative.len() + snippet.len();
        if *output_bytes > path::MAX_SEARCH_OUTPUT_BYTES {
            return false;
        }
        results.matches.push(ProjectSearchResult {
            path: relative.to_owned(),
            line,
            column: u32::try_from(column).unwrap_or(u32::MAX),
            snippet,
            highlight,
        });
    }
    true
}

fn preview(content: &str, line_start: usize, hit: Range<usize>) -> (String, Range<usize>) {
    let start =
        content.ceil_char_boundary(hit.start.saturating_sub(PREVIEW_BEFORE).max(line_start));
    let max_end = content.floor_char_boundary((hit.start + PREVIEW_AFTER).min(content.len()));
    let end = content[hit.start..max_end]
        .find('\n')
        .map_or(max_end, |newline| hit.start + newline);
    let end = end - usize::from(content[hit.start..end].ends_with('\r'));
    let mut snippet = String::new();
    if start > line_start {
        snippet.push('…');
    }
    push_display_text(&mut snippet, &content[start..hit.start]);
    let highlight_start = snippet.len();
    let hit_end = hit.end.min(end);
    push_display_text(&mut snippet, &content[hit.start..hit_end]);
    let highlight_end = snippet.len();
    push_display_text(&mut snippet, &content[hit_end..end]);
    if hit.end > end || (end == max_end && end < content.len() && content.as_bytes()[end] != b'\n')
    {
        snippet.push('…');
    }
    (snippet, highlight_start..highlight_end)
}

fn push_display_text(target: &mut String, text: &str) {
    target.extend(text.chars().map(|ch| match ch {
        '\t' => ' ',
        '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => '�',
        _ if ch.is_control() => '�',
        _ => ch,
    }));
}

#[cfg(test)]
#[path = "../test/project_search.rs"]
mod tests;
