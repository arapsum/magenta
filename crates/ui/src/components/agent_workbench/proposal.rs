//! Coordinates are indices into the unmodified patch. UTF-8 bytes, display
//! columns, physical patch lines and source numbers are different quantities.
use super::*;
use std::ops::Range;

#[derive(Debug, PartialEq, Eq)]
pub struct Line {
    pub text: Range<usize>,
    pub old: Option<usize>,
    pub new: Option<usize>,
    pub hunk: usize,
}

#[derive(Default)]
pub struct Projection {
    pub lines: Vec<Line>,
    // Per-call tool diffs describe just one edit. Only the final overlay
    // preview received from the review controller has a decision owner.
    owner: Option<magenta_core::MessageId>,
    pub scroll: gpui_kit::ScrollHandle,
    pub additions: usize,
    pub deletions: usize,
}

fn side(s: &str, sign: char) -> Option<(usize, usize)> {
    let range = s.strip_prefix(sign)?;
    let (start, len) = range.split_once(',').unwrap_or((range, "1"));
    Some((start.parse().ok()?, len.parse().ok()?))
}

fn advance(side: &mut (usize, usize)) -> Option<usize> {
    let value = side.0;
    side.1 = side.1.checked_sub(1)?;
    side.0 = value.checked_add(1)?;
    Some(value)
}

impl Projection {
    // If a hunk is incomplete, leave its source numbering to the raw viewer.
    pub fn parse(raw: &str) -> Option<Self> {
        let mut out = Self::default();
        let mut offset = 0;
        let (mut old, mut new) = ((0, 0), (0, 0));
        let mut hunk = 0;
        for part in raw.split_inclusive('\n') {
            let start = offset;
            offset += part.len();
            let s = part.trim_end_matches(['\r', '\n']);
            if let Some(header) = s.strip_prefix("@@ ") {
                if old.1 != 0 || new.1 != 0 {
                    return None;
                }
                let mut tokens = header.split_ascii_whitespace();
                old = side(tokens.next()?, '-')?;
                new = side(tokens.next()?, '+')?;
                if tokens.next() != Some("@@") {
                    return None;
                }
                hunk += 1;
                continue;
            }
            if hunk == 0 || s.starts_with("\\ ") {
                continue;
            }
            let (left, right) = match s.as_bytes().first()? {
                b' ' => (Some(advance(&mut old)?), Some(advance(&mut new)?)),
                b'+' => {
                    out.additions += 1;
                    (None, Some(advance(&mut new)?))
                }
                b'-' => {
                    out.deletions += 1;
                    (Some(advance(&mut old)?), None)
                }
                _ => return None,
            };
            out.lines.push(Line {
                text: start + 1..start + s.len(),
                old: left,
                new: right,
                hunk: hunk - 1,
            });
        }
        (old.1 == 0 && new.1 == 0 && !out.lines.is_empty()).then_some(out)
    }

    /// Pair adjacent one-line replacements only. Avoid suggesting a
    /// correspondence for added blocks and unrelated hunks.
    pub fn previous_text<'a>(&self, i: usize, raw: &'a str) -> Option<&'a str> {
        let added = self.lines.get(i)?;
        let removed = self.lines.get(i.checked_sub(1)?)?;
        (matches!((added.old, removed.new), (None, None)) && added.hunk == removed.hunk)
            .then(|| &raw[removed.text.clone()])
    }

    pub fn anchor(&self, hunk: usize) -> Option<usize> {
        self.lines
            .iter()
            .position(|l| l.hunk == hunk && l.old.is_none())
            .or_else(|| {
                self.lines
                    .iter()
                    .position(|l| l.hunk == hunk && l.new.is_none())
            })
    }
}

impl AgentWorkbench {
    pub(crate) fn proposal(
        &self,
        id: magenta_core::MessageId,
    ) -> Option<(&str, &str, &Projection, usize)> {
        let path = self.active_path.as_ref()?;
        let tab = &self.tabs[self.tab_index(path)?];
        let diff = tab.diff.as_ref()?;
        if tab.mode != WorkbenchViewMode::Diff
            || diff.state != WorkspaceChangeState::Staged
            || diff.repository_area.is_some()
        {
            return None;
        }
        let delta = diff.projection.as_ref()?;
        (delta.owner == Some(id)).then_some((path, &diff.raw, delta, diff.selected_hunk))
    }

    pub(crate) fn pending_preview(&self, id: magenta_core::MessageId) -> Option<&str> {
        let path = self.active_path.as_deref()?;
        let tab = &self.tabs[self.tab_index(path)?];
        let diff = tab.diff.as_ref()?;
        (tab.mode == WorkbenchViewMode::Diff
            && diff.state == WorkspaceChangeState::Staged
            && diff.repository_area.is_none()
            && diff.projection.as_ref()?.owner != Some(id))
        .then_some(path)
    }
    pub(crate) fn own_preview(&mut self, id: magenta_core::MessageId, path: &str) {
        if let Some(index) = self.tab_index(path)
            && let Some(delta) = self.tabs[index]
                .diff
                .as_mut()
                .and_then(|d| d.projection.as_mut())
        {
            delta.owner = Some(id);
        }
    }
    pub(crate) fn choose_proposal(
        &mut self,
        id: magenta_core::MessageId,
        path: &str,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if let Some(i) = self.tab_index(path)
            && self.tabs[i]
                .diff
                .as_ref()
                .and_then(|d| d.projection.as_ref())
                .is_some_and(|p| p.owner == Some(id))
        {
            self.tabs[i].mode = WorkbenchViewMode::Diff;
            self.activate_tab(path.to_owned(), cx);
            true
        } else {
            false
        }
    }
    pub(crate) fn jump_to_proposal(
        &mut self,
        path: &str,
        line: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(index) = self.tab_index(path) else {
            return false;
        };
        let tab = &mut self.tabs[index];
        let Some(diff) = &mut tab.diff else {
            return false;
        };
        if diff.state != WorkspaceChangeState::Staged || diff.repository_area.is_some() {
            return false;
        }
        let Some(row) = diff
            .projection
            .as_ref()
            .and_then(|p| p.lines.iter().find(|l| l.new == Some(line)))
        else {
            return false;
        };
        diff.selected_hunk = row.hunk;
        tab.mode = WorkbenchViewMode::Diff;
        self.activate_tab(path.to_owned(), cx);
        self.position_active_diff(path, window, cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn old_and_new_numbers_are_independent_and_offsets_survive_unicode() {
        let raw = "--- a/β\n+++ b/β\n@@ -9,2 +9,3 @@ f\n-é\n+😀\n+λ\n next\n@@ -20 +21,0 @@\n-old\n\\ No newline at end of file";
        let p = Projection::parse(raw).unwrap();
        let rows = p
            .lines
            .iter()
            .map(|r| (r.old, r.new, &raw[r.text.clone()]))
            .collect::<Vec<_>>();
        assert_eq!(
            rows,
            [
                (Some(9), None, "é"),
                (None, Some(9), "😀"),
                (None, Some(10), "λ"),
                (Some(10), Some(11), "next"),
                (Some(20), None, "old")
            ]
        );
        assert_eq!(p.anchor(0), Some(1));
        assert_eq!(p.anchor(1), Some(4));
        assert!(Projection::parse("@@ -1,2 +1 @@\n-old\n+new").is_none());
        assert!(Projection::parse("@@ -1 +1 @@\n+new\n+extra").is_none());
    }
}
