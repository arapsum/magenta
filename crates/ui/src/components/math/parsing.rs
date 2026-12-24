use gpui_kit::App;

use super::{FormulaKey, MathMode};
use crate::components::markdown::{Fence, is_code_line};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct MathSegment {
    pub(super) source: String,
    pub(super) math: bool,
}

pub(super) fn block_math_source(source: &str) -> Option<&str> {
    let source = source.trim();
    let body = source.strip_prefix("$$")?.strip_suffix("$$")?.trim();
    (!body.is_empty()).then_some(body)
}

pub(super) fn inline_math_segments(source: &str) -> Option<Vec<MathSegment>> {
    let mut segments = Vec::new();
    let mut text_start = 0;
    let mut index = 0;
    let mut code_ticks = None;

    while index < source.len() {
        if let Some(ticks) = count_run(source, index, b'`') {
            if code_ticks == Some(ticks) {
                code_ticks = None;
            } else if code_ticks.is_none() {
                code_ticks = Some(ticks);
            }
            index += ticks;
            continue;
        }

        if code_ticks.is_none()
            && source.as_bytes()[index] == b'$'
            && source.as_bytes().get(index + 1) != Some(&b'$')
            && !is_escaped(source, index)
            && let Some(end) = find_inline_math_end(source, index + 1)
        {
            let math = source[index + 1..end].trim();
            if !math.is_empty() && !math.contains('\n') {
                if text_start < index {
                    segments.push(MathSegment {
                        source: source[text_start..index].to_string(),
                        math: false,
                    });
                }
                segments.push(MathSegment {
                    source: math.to_string(),
                    math: true,
                });
                index = end + 1;
                text_start = index;
                continue;
            }
        }

        index += source[index..].chars().next().map_or(1, char::len_utf8);
    }

    segments.iter().any(|segment| segment.math).then(|| {
        if text_start < source.len() {
            segments.push(MathSegment {
                source: source[text_start..].to_string(),
                math: false,
            });
        }
        segments
    })
}

pub(in crate::components) fn normalize_delimiters(source: &str) -> String {
    let canonical = canonicalize_delimiters(source);
    if canonical.contains("$$") {
        replace_display_math(&canonical)
    } else {
        canonical
    }
}

fn canonicalize_delimiters(source: &str) -> String {
    if !source.contains(r"\(") && !source.contains(r"\[") {
        return source.to_owned();
    }
    let mut normalized = String::with_capacity(source.len());
    let mut code_fence = None;
    let mut display_open = false;
    let mut inline_open = false;

    for raw_line in source.split_inclusive('\n') {
        if is_code_line(raw_line.trim_end_matches('\n'), &mut code_fence) {
            normalized.push_str(raw_line);
            continue;
        }

        let mut index = 0;
        let mut code_ticks = None;
        while index < raw_line.len() {
            if let Some(ticks) = count_run(raw_line, index, b'`') {
                if code_ticks == Some(ticks) {
                    code_ticks = None;
                } else if code_ticks.is_none() {
                    code_ticks = Some(ticks);
                }
                normalized.push_str(&raw_line[index..index + ticks]);
                index += ticks;
                continue;
            }

            let rest = &raw_line[index..];
            if code_ticks.is_none()
                && matches!(rest.as_bytes(), [b'\\', b'(' | b')' | b'[' | b']', ..])
                && !is_escaped(raw_line, index)
            {
                if display_open && rest.starts_with(r"\]") {
                    normalized.push_str("\n$$");
                    display_open = false;
                    index += 2;
                    continue;
                }
                if inline_open && rest.starts_with(r"\)") {
                    normalized.push('$');
                    inline_open = false;
                    index += 2;
                    continue;
                }
                if !display_open && !inline_open && rest.starts_with(r"\[") {
                    normalized.push_str("$$\n");
                    display_open = true;
                    index += 2;
                    continue;
                }
                if !display_open && !inline_open && rest.starts_with(r"\(") {
                    normalized.push('$');
                    inline_open = true;
                    index += 2;
                    continue;
                }
            }

            let width = raw_line[index..].chars().next().map_or(1, char::len_utf8);
            normalized.push_str(&raw_line[index..index + width]);
            index += width;
        }
    }

    normalized
}

#[cfg(test)]
pub(in crate::components) fn formulas(source: &str) -> Vec<FormulaKey> {
    formulas_with_settings(source, None)
}

pub(in crate::components) fn configured_formulas(source: &str, cx: &App) -> Vec<FormulaKey> {
    formulas_with_settings(source, Some(cx))
}

fn formulas_with_settings(source: &str, cx: Option<&App>) -> Vec<FormulaKey> {
    if !source.contains(['$', '\\']) {
        return Vec::new();
    }
    let source = canonicalize_delimiters(source);
    let mut formulas = Vec::new();
    let mut index = 0;
    let mut code_ticks = None;
    let mut code_fence = None;

    while index < source.len() {
        if let Some(end) = code_end(&source, index, &mut code_fence, &mut code_ticks) {
            index = end;
            continue;
        }

        if source.as_bytes()[index] == b'$' && !is_escaped(&source, index) {
            let display = source.as_bytes().get(index + 1) == Some(&b'$');
            let start = index + usize::from(display) + 1;
            if let Some(end) = find_math_end(&source, start, display) {
                let body = source[start..end].trim();
                if !body.is_empty() {
                    let mode = if display {
                        MathMode::Display
                    } else {
                        MathMode::Inline
                    };
                    let key = cx.map_or_else(
                        || FormulaKey::new(body, mode),
                        |cx| FormulaKey::configured(body, mode, cx),
                    );
                    if !formulas.contains(&key) {
                        formulas.push(key);
                    }
                }
                index = end + if display { 2 } else { 1 };
                continue;
            }
        }

        index += source[index..].chars().next().map_or(1, char::len_utf8);
    }

    formulas
}

/// Formula discovery and Markdown replacement must skip the same literal
/// text. Only inspect fence markers at the beginning of a physical line.
fn code_end(
    source: &str,
    index: usize,
    fence: &mut Option<Fence>,
    ticks: &mut Option<usize>,
) -> Option<usize> {
    if index == 0 || source.as_bytes()[index - 1] == b'\n' {
        let rest = &source[index..];
        let line = rest.split_once('\n').map_or(rest, |(line, _)| line);
        let end = (index + line.len() + 1).min(source.len());
        if is_code_line(line, fence) {
            return Some(end);
        }
    }
    if let Some(run) = count_run(source, index, b'`') {
        if *ticks == Some(run) {
            *ticks = None;
        } else if ticks.is_none() {
            *ticks = Some(run);
        }
        return Some(index + run);
    }
    ticks.map(|_| index + source[index..].chars().next().map_or(1, char::len_utf8))
}

fn replace_display_math(source: &str) -> String {
    let mut normalized = String::with_capacity(source.len());
    let mut code_fence = None;
    let mut code_ticks = None;
    let mut index = 0;

    while index < source.len() {
        if let Some(end) = code_end(source, index, &mut code_fence, &mut code_ticks) {
            normalized.push_str(&source[index..end]);
            index = end;
            continue;
        }
        if source[index..].starts_with("$$")
            && !is_escaped(source, index)
            && let Some(end) = find_math_end(source, index + 2, true)
        {
            let body = source[index + 2..end].trim();
            if !body.is_empty() {
                normalized.push_str("\n```magenta-math\n");
                normalized.push_str(body);
                normalized.push_str("\n```\n");
                index = end + 2;
                continue;
            }
        }

        let width = source[index..].chars().next().map_or(1, char::len_utf8);
        normalized.push_str(&source[index..index + width]);
        index += width;
    }

    normalized
}

fn find_math_end(source: &str, mut index: usize, display: bool) -> Option<usize> {
    while index < source.len() {
        if source.as_bytes()[index] == b'$' && !is_escaped(source, index) {
            if display && source.as_bytes().get(index + 1) == Some(&b'$') {
                return Some(index);
            }
            if !display && source.as_bytes().get(index + 1) != Some(&b'$') {
                return Some(index);
            }
        }
        if !display && source.as_bytes()[index] == b'\n' {
            return None;
        }
        index += source[index..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

fn find_inline_math_end(source: &str, mut index: usize) -> Option<usize> {
    while index < source.len() {
        if source.as_bytes()[index] == b'$'
            && source.as_bytes().get(index + 1) != Some(&b'$')
            && !is_escaped(source, index)
        {
            return Some(index);
        }
        if source.as_bytes()[index] == b'\n' {
            return None;
        }
        index += source[index..].chars().next().map_or(1, char::len_utf8);
    }
    None
}

fn count_run(source: &str, index: usize, needle: u8) -> Option<usize> {
    if source.as_bytes().get(index) != Some(&needle) {
        return None;
    }
    Some(
        source[index..]
            .bytes()
            .take_while(|byte| *byte == needle)
            .count(),
    )
}

fn is_escaped(source: &str, index: usize) -> bool {
    source[..index]
        .bytes()
        .rev()
        .take_while(|byte| *byte == b'\\')
        .count()
        % 2
        == 1
}
