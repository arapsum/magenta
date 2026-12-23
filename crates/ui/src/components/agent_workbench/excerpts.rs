use std::ops::{Range, RangeInclusive};

use super::*;
use gpui_kit::component::input::{Rope, RopeExt as _};

impl AgentWorkbench {
    pub(crate) fn selected_code(&self, focused_in: Option<&Window>, cx: &App) -> Option<String> {
        use gpui_kit::Focusable as _;

        let tab = &self.tabs[self.tab_index(self.active_path.as_deref()?)?];
        if self.branch_review.has_preview()
            || tab.mode != WorkbenchViewMode::File
            || tab.state != TabLoadState::Ready
        {
            return None;
        }
        let editor = tab.editor.read(cx);
        if focused_in.is_some_and(|window| !editor.focus_handle(cx).is_focused(window)) {
            return None;
        }
        let range = editor.selected_range();
        if range.is_empty() {
            return None;
        }
        editor.value().get(range).map(str::to_owned)
    }

    pub(super) fn attach_excerpt(&self, cx: &mut Context<'_, Self>) {
        let Some(project) = &self.project else {
            return;
        };
        let Some(tab) = self
            .active_path
            .as_deref()
            .and_then(|path| self.tab_index(path))
            .map(|index| &self.tabs[index])
        else {
            return;
        };
        if tab.mode != WorkbenchViewMode::File || tab.state != TabLoadState::Ready {
            return;
        }
        let editor = tab.editor.read(cx);
        let displayed = editor.value();
        let lines = selected_lines(editor.text(), editor.selected_range());
        cx.emit(AgentWorkbenchEvent::AttachExcerpt(WorkbenchExcerpt {
            root: project.root.clone(),
            path: tab.path.clone(),
            lines,
            displayed,
        }));
    }
}

fn selected_lines(content: &Rope, selection: Range<usize>) -> Option<RangeInclusive<usize>> {
    if selection.is_empty() || selection.end > content.len() {
        return None;
    }
    let line_at = |offset| content.offset_to_point(offset).row + 1;
    Some(line_at(selection.start)..=line_at(selection.end - 1))
}

pub(super) fn attach_label(editor: &EditorState) -> String {
    match selected_lines(editor.text(), editor.selected_range()) {
        Some(lines) if lines.start() == lines.end() => format!("Attach L{}", lines.start()),
        Some(lines) => format!("Attach L{}–{}", lines.start(), lines.end()),
        None => "Attach file".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_uses_byte_offsets_and_excludes_the_line_after_a_trailing_newline() {
        let source = &Rope::from("écho\r\nsecond\nthird");
        assert_eq!(selected_lines(source, 0..7), Some(1..=1));
        assert_eq!(selected_lines(source, 2..11), Some(1..=2));
        assert_eq!(selected_lines(source, 7..7), None);
    }
}
