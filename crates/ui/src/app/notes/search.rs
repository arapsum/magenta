use super::*;

impl NotesPanel {
    pub(super) fn browse(
        &mut self,
        previous: Option<usize>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.screen = Screen::Browse;
        self.filter(cx);
        if let Some(previous) = previous
            && let Some(position) = self.results.iter().position(|&index| index == previous)
        {
            self.selected = position;
            self.scroll.scroll_to_item(position);
        }
        if self.focus.contains_focused(window, cx) {
            self.search.focus_handle(cx).focus(window, cx);
        }
    }

    pub(super) fn filter(&mut self, cx: &mut Context<'_, Self>) {
        let query = self.search.read(cx).value().trim().to_lowercase();
        self.results = self
            .notes
            .iter()
            .enumerate()
            .rev()
            .filter_map(|(index, note)| {
                let current = note.revisions.last()?;
                (query.is_empty()
                    || current.title.to_lowercase().contains(&query)
                    || current.markdown.to_lowercase().contains(&query))
                .then_some(index)
            })
            .collect();
        self.selected = 0;
        self.scroll.set_offset(gpui_kit::Point::default());
        cx.notify();
    }

    pub(super) fn selected_note(&self) -> Option<usize> {
        self.results.get(self.selected).copied()
    }

    pub(super) fn move_selection(&mut self, forward: bool, cx: &mut Context<'_, Self>) {
        if !matches!(self.screen, Screen::Browse) || self.results.is_empty() {
            return;
        }
        let count = self.results.len();
        self.selected = if forward {
            (self.selected + 1) % count
        } else {
            (self.selected + count - 1) % count
        };
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    pub(super) fn save_or_open_draft(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if matches!(self.screen, Screen::Browse) {
            if let Some(index) = self.selected_note() {
                self.open_draft(index, cx);
            }
        } else {
            self.save_editor(window, cx);
        }
    }

    pub(super) fn open_draft(&self, index: usize, cx: &mut Context<'_, Self>) {
        if let Some(revision) = self.saved_revision(index, cx) {
            cx.emit(NotesEvent::OpenDraft(revision.markdown.clone()));
        }
    }

    pub(super) fn quote_note(&self, index: usize, cx: &mut Context<'_, Self>) {
        if self.quote_available
            && let Some(revision) = self.saved_revision(index, cx)
            && !revision.markdown.trim().is_empty()
        {
            cx.emit(NotesEvent::QuoteInDraft(revision.markdown.clone()));
        }
    }

    fn saved_revision(&self, index: usize, cx: &App) -> Option<&NoteRevision> {
        let available = match &self.screen {
            Screen::Browse => self.results.contains(&index),
            Screen::Edit(editor) => editor.note == Some(index) && !editor.dirty(cx),
            _ => false,
        };
        if self.task.is_some() || !available {
            return None;
        }
        self.notes.get(index)?.revisions.last()
    }
}
