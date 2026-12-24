use gpui_kit::{component::input::GutterDecoration, rgb};

/// Mark the attachable source lines even when focus moves to the toolbar.
/// Match the editor’s UTF-8 selection, including a trailing line break.
pub(super) fn mark_excerpt(
    gutter: &super::GutterDecorationCollection,
    selection: std::ops::Range<usize>,
    cx: &mut gpui_kit::App,
) {
    if selection.is_empty() {
        gutter.clear(cx);
    } else {
        let bar = GutterDecoration::new(selection).with_color(rgb(0xc9_49_87).into());
        gutter.set(vec![bar], cx);
    }
}

/// One bar per run of changed lines. GPUI stores literal colours on the
/// document, so use midtones legible against both editor backgrounds even
/// if the user changes themes with a diff open.
pub(super) fn marks(diff: &str) -> Vec<GutterDecoration> {
    let mut marks = Vec::new();
    let mut offset = 0;
    let mut in_hunk = false;
    let mut lines = diff.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        let start = offset;
        offset += line.len();
        if line.starts_with("@@") {
            in_hunk = true;
        } else if line.starts_with("diff ") {
            in_hunk = false;
        }
        if !in_hunk || !line.starts_with(['+', '-']) {
            continue;
        }
        let sign = line.as_bytes()[0];
        while let Some(next) = lines.next_if(|next| next.as_bytes()[0] == sign) {
            offset += next.len();
        }
        let color = if sign == b'+' { 0x31_98_69 } else { 0xd4_54_70 };
        let end = if diff.as_bytes()[offset - 1] == b'\n' {
            offset - 1
        } else {
            offset
        };
        marks.push(GutterDecoration::new(start..end).with_color(rgb(color).into()));
    }
    marks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_cover_only_hunk_edits_and_keep_byte_offsets() {
        let diff = "--- a/é\n+++ b/é\n@@ -1,2 +1,3 @@\n-old\n+β\n+++c\n context\ndiff --git a/b b/b\n--- a/b\n+++ b/b\n@@ -1 +1 @@\n-δ\n+z";
        let marks = marks(diff);
        assert_eq!(
            marks
                .iter()
                .map(|mark| &diff[mark.range().clone()])
                .collect::<Vec<_>>(),
            ["-old", "+β\n+++c", "-δ", "+z"]
        );
        assert_ne!(marks[0].color(), marks[1].color());
    }
}
