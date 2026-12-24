pub(super) const IMAGE_PLACEHOLDER: &str = "icons/image.svg";

#[derive(Clone, Copy)]
struct Fence {
    marker: u8,
    length: usize,
}

/// Normalize Markdown constructs that the native text renderer does not support.
///
/// GPUI Kit's text renderer treats hard line breaks inside a paragraph as an
/// unsupported inline node. A regular line break has the same conversational
/// appearance and avoids dropping content while the response is rendered.
/// Fenced code is copied byte-for-byte so formatting inside code blocks remains
/// intact.
pub(super) fn normalize_for_text_view(source: &str) -> String {
    let source = super::math::normalize_delimiters(source);
    let mut normalized = String::with_capacity(source.len());
    let mut blocks = CodeLines::default();

    for raw_line in source.split_inclusive('\n') {
        let (line, line_ending) = split_line_ending(raw_line);

        if blocks.is_code(line) {
            normalized.push_str(raw_line);
            continue;
        }

        normalized.push_str(normalize_plain_line(line, !line_ending.is_empty()));
        normalized.push_str(line_ending);
    }

    normalized
}

fn split_line_ending(raw_line: &str) -> (&str, &str) {
    let Some(without_lf) = raw_line.strip_suffix('\n') else {
        return (raw_line, "");
    };

    without_lf
        .strip_suffix('\r')
        .map_or((without_lf, "\n"), |line| (line, "\r\n"))
}

fn normalize_plain_line(line: &str, has_line_ending: bool) -> &str {
    let line = line.trim_end_matches([' ', '\t']);
    if !has_line_ending {
        return line;
    }

    let trailing_backslashes = line.bytes().rev().take_while(|byte| *byte == b'\\').count();
    if trailing_backslashes % 2 == 1 {
        &line[..line.len() - 1]
    } else {
        line
    }
}

/// Markdown counts indentation from the enclosing item's text column.
/// Share this cursor between hard-break cleanup and both math passes.
#[derive(Default)]
pub(super) struct CodeLines {
    fence: Option<Fence>,
    list_columns: Vec<usize>,
}

impl CodeLines {
    pub(super) fn is_code(&mut self, line: &str) -> bool {
        if line.trim().is_empty() {
            return self.fence.is_some();
        }
        let indent = line.len() - line.trim_start_matches(' ').len();
        while self
            .list_columns
            .last()
            .is_some_and(|&column| column > indent)
        {
            self.list_columns.pop();
            self.fence = None;
        }
        let mut content = &line[self.list_columns.last().copied().unwrap_or(0)..];
        if let Some(marker) = self.fence {
            if is_closing_fence(content, marker) {
                self.fence = None;
            }
            return true;
        }
        // Check the trailing rule once, including after nested prefixes.
        // Rechecking every remaining suffix can be quadratic on long lists.
        let rule = rule_suffix_len(content);
        while content.len() > rule
            && let Some(body) = list_body(content)
        {
            self.list_columns.push(line.len() - body.len());
            content = body;
        }
        if content.starts_with("    ") || content.trim_start_matches(' ').starts_with('\t') {
            return true;
        }
        self.fence = opening_fence(content);
        self.fence.is_some()
    }
}

/// Only '-' and '*' can be confused with list bullets. Keep their full
/// trailing run, including spaces, so earlier list prefixes still count.
fn rule_suffix_len(line: &str) -> usize {
    let Some(marker @ (b'-' | b'*')) = line.trim_end().bytes().next_back() else {
        return 0;
    };
    let mut count = 0;
    let mut length = 0;
    for byte in line.bytes().rev() {
        if byte == marker {
            count += 1;
        } else if !byte.is_ascii_whitespace() {
            break;
        }
        length += 1;
    }
    if count >= 3 { length } else { 0 }
}

/// Skip a bullet or one to nine digits, a delimiter and the list padding.
/// Five or more spaces leave an indented code block after the first space.
fn list_body(line: &str) -> Option<&str> {
    if line.starts_with("    ") {
        return None;
    }
    let text = line.trim_start_matches(' ');
    let rest = if let Some(rest) = text.strip_prefix(['-', '*', '+']) {
        rest
    } else {
        let digits = text.bytes().take(10).take_while(u8::is_ascii_digit).count();
        if !(1..=9).contains(&digits) {
            return None;
        }
        text[digits..].strip_prefix(['.', ')'])?
    };
    let body = rest.strip_prefix(' ')?;
    let trimmed = body.trim_start_matches(' ');
    Some(if body.len() - trimmed.len() < 4 {
        trimmed
    } else {
        body
    })
}

fn opening_fence(line: &str) -> Option<Fence> {
    let indent = line.bytes().take_while(|byte| *byte == b' ').count();
    if indent > 3 {
        return None;
    }

    let rest = line.get(indent..)?;
    let marker = *rest.as_bytes().first()?;
    if marker != b'`' && marker != b'~' {
        return None;
    }

    let length = rest.bytes().take_while(|byte| *byte == marker).count();
    if length < 3 || (marker == b'`' && rest[length..].contains('`')) {
        return None;
    }

    Some(Fence { marker, length })
}

fn is_closing_fence(line: &str, fence: Fence) -> bool {
    let indent = line.bytes().take_while(|byte| *byte == b' ').count();
    if indent > 3 {
        return false;
    }

    let Some(rest) = line.get(indent..) else {
        return false;
    };
    if rest.as_bytes().first().copied() != Some(fence.marker) {
        return false;
    }

    let length = rest
        .bytes()
        .take_while(|byte| *byte == fence.marker)
        .count();
    length >= fence.length && rest[length..].trim().is_empty()
}

#[cfg(test)]
#[path = "../../test/components/markdown.rs"]
mod tests;
