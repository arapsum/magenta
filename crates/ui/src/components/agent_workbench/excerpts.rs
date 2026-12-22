use std::ops::{Range, RangeInclusive};

use super::*;

impl AgentWorkbench {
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
        let lines = selected_lines(&displayed, editor.selected_range());
        cx.emit(AgentWorkbenchEvent::AttachExcerpt(WorkbenchExcerpt {
            root: project.root.clone(),
            path: tab.path.clone(),
            lines,
            displayed,
        }));
    }
}

fn selected_lines(content: &str, selection: Range<usize>) -> Option<RangeInclusive<usize>> {
    if selection.is_empty() || selection.end > content.len() {
        return None;
    }
    let line_at = |offset| {
        content
            .match_indices('\n')
            .take_while(|(position, _)| *position < offset)
            .count()
            + 1
    };
    Some(line_at(selection.start)..=line_at(selection.end - 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_uses_byte_offsets_and_excludes_the_line_after_a_trailing_newline() {
        let source = "écho\r\nsecond\nthird";
        assert_eq!(selected_lines(source, 0..7), Some(1..=1));
        assert_eq!(selected_lines(source, 2..11), Some(1..=2));
        assert_eq!(selected_lines(source, 7..7), None);
    }
}
