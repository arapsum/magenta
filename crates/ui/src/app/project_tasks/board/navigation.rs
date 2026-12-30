use super::*;

impl TaskPanel {
    pub(in crate::app::project_tasks) fn open_card(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<'_, MainView>,
    ) {
        if self.view.page == Page::Board {
            let size = window.viewport_size();
            if size.width >= px(1430.)
                && size.height >= px(790.)
                && self
                    .board
                    .iter()
                    .flat_map(TaskBoard::tasks)
                    .any(|t| t.id() == id && t.stage() == Stage::NeedsDecision)
            {
                self.view.inspect = true;
                self.select(Some(id), window, cx);
                return;
            }
            self.view.page = Page::Detail;
            if self.selected == Some(id) {
                self.focus.focus(window, cx);
                cx.notify();
                return;
            }
        }
        self.select(Some(id), window, cx);
    }

    // Inbox may retire the inspector that owned focus. Keep a fallback
    // only for callers inside this board, never for the adjacent chat.
    pub(in crate::app) fn inbox_fallback(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        (self.on_board() && self.view.cursor.is_some() && self.focus.contains_focused(window, cx))
            .then(|| self.view.focus.clone())
    }

    pub(in crate::app) fn focus_page(&self, window: &mut Window, cx: &mut App) {
        if self.on_board() && self.view.cursor.is_some() {
            self.view.focus.focus(window, cx);
        } else {
            self.focus.focus(window, cx);
        }
    }

    pub(in crate::app::project_tasks) fn focus_board(&mut self, window: &mut Window, cx: &mut App) {
        let id = self
            .selected
            .or_else(|| self.board.as_ref()?.tasks().last().map(ProjectTask::id));
        self.reveal_card(id);
        self.focus_page(window, cx);
    }

    pub(super) fn reveal_card(&mut self, id: Option<u64>) {
        self.view.cursor = id;
        let Some(id) = id else { return };
        let columns = self.columns();
        let mut offset = 0;
        for (index, column) in columns.iter().enumerate() {
            offset += 1; // The stacked layout includes each header in its scroll area.
            if let Some(row) = column.iter().position(|task| task.id() == id) {
                self.view.lanes.scroll_to_item(index);
                self.view.scroll[index].scroll_to_item(row);
                self.view.stack.scroll_to_item(offset + row);
                self.view.folded[index] = false;
                break;
            }
            if !self.view.folded[index] {
                offset += column.len();
            }
        }
    }

    fn neighbor(&self, key: &str, stacked: bool) -> Option<u64> {
        let mut columns = self.columns();
        if stacked {
            for (i, column) in columns.iter_mut().enumerate() {
                if self.view.folded[i] {
                    column.clear();
                }
            }
        }
        let id = self.view.cursor?;
        let (index, row) = columns.iter().enumerate().find_map(|(i, column)| {
            column
                .iter()
                .position(|task| task.id() == id)
                .map(|r| (i, r))
        })?;
        let column = &columns[index];
        let next = || columns[index + 1..].iter().find(|group| !group.is_empty());
        let previous = || {
            columns[..index]
                .iter()
                .rev()
                .find(|group| !group.is_empty())
        };
        let target = match key {
            "down" if stacked && row + 1 == column.len() => next()?.first()?,
            "up" if stacked && row == 0 => previous()?.last()?,
            "up" => column.get(row.checked_sub(1)?)?,
            "down" => column.get(row + 1)?,
            "home" => column.first()?,
            "end" => column.last()?,
            "left" | "right" => {
                let group = if key == "left" { previous()? } else { next()? };
                group.get(row.min(group.len() - 1))?
            }
            _ => return None,
        };
        Some(target.id())
    }
}

impl MainView {
    pub(super) fn board_key(
        &mut self,
        event: &gpui_kit::KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let stacked = TaskPanel::stacked(self.dock_width(window, cx), cx);
        let Some(panel) = self.project_tasks.as_mut().filter(|p| p.on_board()) else {
            return;
        };
        if event.keystroke.modifiers.modified() || !panel.view.focus.is_focused(window) {
            return;
        }
        let key = event.keystroke.key.as_str();
        if matches!(key, "enter" | "space") {
            if let Some(id) = panel.view.cursor {
                self.task_intent(Intent::Select(id), false, window, cx);
            }
        } else if let Some(id) = panel.neighbor(key, stacked) {
            panel.reveal_card(Some(id));
            cx.notify();
        } else {
            return;
        }
        cx.stop_propagation();
    }

    pub(super) fn fold_column(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        let Some(panel) = self.project_tasks.as_mut().filter(|p| p.on_board()) else {
            return;
        };
        panel.view.folded[index] = !panel.view.folded[index];
        let columns = panel.columns();
        let mut visible = columns
            .iter()
            .enumerate()
            .filter(|(i, _)| !panel.view.folded[*i])
            .flat_map(|(_, column)| column.iter().map(|t| t.id()));
        if !visible.clone().any(|id| Some(id) == panel.view.cursor) {
            // With all groups closed, keep the previous position for a
            // resize back to columns. Only a visible card tracks focus.
            panel.view.cursor = visible.next().or(panel.view.cursor);
        }
        cx.notify();
    }
}
