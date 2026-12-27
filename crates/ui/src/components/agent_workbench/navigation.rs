use super::*;
use gpui_kit::Focusable as _;

impl AgentWorkbench {
    pub(super) fn position_active_diff(
        &self,
        path: &str,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let selected_hunk = self
            .tab_index(path)
            .and_then(|index| self.tabs[index].diff.as_ref())
            .and_then(|diff| {
                diff.editor
                    .clone()
                    .zip(diff.hunk_lines.get(diff.selected_hunk).copied())
            });
        if let Some((editor, line)) = selected_hunk {
            set_diff_cursor(&editor, line, window, cx);
        }
    }

    pub(super) fn tab_index(&self, path: &str) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.path == path)
    }

    pub(super) fn activate_tab(&mut self, path: String, cx: &mut Context<'_, Self>) {
        let Some(index) = self.tab_index(&path) else {
            return;
        };
        if self.tabs[index].diff.is_none() && self.active_path.as_deref() != Some(&path) {
            self.record_jump(&path, None, cx);
        }
        self.bookmarks = None;
        self.pending_folder = None;
        self.branch_review.close_preview();
        self.closed_files.retain(|(closed, _)| closed != &path);
        if self.section == WorkbenchSection::Files
            && self.explorer_open
            && self.tabs[index].diff.is_none()
        {
            self.expand_ancestors(&path, cx);
        }
        self.active_path = Some(path);
        self.sync_tree_selection(cx);
        cx.notify();
    }

    pub(super) fn reveal_active_tab(&self) {
        if let Some(index) = self
            .active_path
            .as_deref()
            .and_then(|path| self.tab_index(path))
        {
            self.tab_scroll.scroll_to_item(index);
        }
    }

    pub(super) fn sync_tree_selection(&self, cx: &mut Context<'_, Self>) {
        self.reveal_active_tab();
        let selected: Option<SharedString> = self.active_path.clone().map(Into::into);
        self.tree_state.update(cx, |state, cx| {
            let index = selected.as_ref().and_then(|path| state.index_of(path));
            state.set_selected_index(index, cx);
            if let Some(index) = index {
                state.scroll_to_item(index, gpui_kit::ScrollStrategy::Nearest);
            }
        });
    }

    pub(super) fn close_tab(&mut self, path: &str, cx: &mut Context<'_, Self>) {
        let Some(index) = self.tab_index(path) else {
            return;
        };
        let was_active = self.active_path.as_deref() == Some(path);
        let tab = self.tabs.remove(index);
        // Never keep file text, diff previews or failed reads in the stack.
        if tab.state == TabLoadState::Ready && tab.diff.is_none() && self.project.is_some() {
            self.closed_files
                .push((tab.path, tab.editor.read(cx).cursor_position()));
            if self.closed_files.len() > 16 {
                self.closed_files.remove(0);
            }
        }
        if was_active {
            self.active_path = self
                .tabs
                .get(index)
                .or_else(|| index.checked_sub(1).and_then(|index| self.tabs.get(index)))
                .map(|tab| tab.path.clone());
        }
        self.sync_tree_selection(cx);
        cx.notify();
    }

    pub(crate) fn last_closed_file(&self) -> Option<&str> {
        self.closed_files.last().map(|(path, _)| path.as_str())
    }

    pub(crate) fn reopen_file(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(path) = self.last_closed_file().map(str::to_owned) {
            self.reopen_closed_file(path, window, cx);
        }
    }

    pub(super) fn reopen_closed_file(
        &mut self,
        path: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(project) = self.project.as_ref() else {
            return;
        };
        if let Some((_, position)) = self
            .closed_files
            .iter()
            .rfind(|(closed, _)| closed == &path)
        {
            self.quick_open(&project.root.clone(), path, Some(*position), window, cx);
        }
    }

    pub(super) fn focus_active_file(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(index) = self
            .active_path
            .as_deref()
            .and_then(|path| self.tab_index(path))
        {
            let tab = &self.tabs[index];
            if tab.mode == WorkbenchViewMode::Preview {
                tab.preview
                    .as_ref()
                    .and_then(|preview| preview.focus(cx))
                    .unwrap_or_else(|| self.panel_focus.clone())
                    .focus(window, cx);
                return;
            }
            let editor = tab
                .diff
                .as_ref()
                .filter(|_| tab.mode == WorkbenchViewMode::Diff)
                .and_then(|diff| diff.editor.as_ref())
                .unwrap_or(&tab.editor);
            editor.read(cx).focus_handle(cx).focus(window, cx);
        } else {
            self.panel_focus.focus(window, cx);
        }
    }

    pub(super) fn close_active_tab(&mut self, cx: &mut Context<'_, Self>) {
        if let Some(path) = self.active_path.clone() {
            self.close_tab(&path, cx);
        }
    }

    pub(super) fn cycle_tab(
        &mut self,
        offset: isize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.tabs.len() < 2 {
            return;
        }
        let current = self
            .active_path
            .as_deref()
            .and_then(|path| self.tab_index(path))
            .unwrap_or_default();
        let len = isize::try_from(self.tabs.len()).expect("tab count fits in isize");
        let index = (isize::try_from(current).expect("tab index fits in isize") + offset)
            .rem_euclid(len) as usize;
        self.activate_tab(self.tabs[index].path.clone(), cx);
        self.focus_active_file(window, cx);
    }

    pub(super) fn toggle_explorer(&mut self, cx: &mut Context<'_, Self>) {
        self.explorer_open = !self.explorer_open;
        if self.explorer_open && self.section == WorkbenchSection::Files {
            self.reveal_active_file(cx);
        }
        cx.notify();
    }

    pub(super) fn set_view_mode(
        &mut self,
        mode: WorkbenchViewMode,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(path) = self.active_path.as_deref() else {
            return;
        };
        let Some(index) = self.tab_index(path) else {
            return;
        };
        let tab = &mut self.tabs[index];
        if mode == WorkbenchViewMode::Diff
            && !tab.diff.as_ref().is_some_and(WorkbenchDiff::has_content)
        {
            return;
        }
        if mode == WorkbenchViewMode::Preview
            && (tab.preview.is_none() || tab.state != TabLoadState::Ready)
        {
            return;
        }
        if tab.mode != mode {
            tab.mode = mode;
            if mode == WorkbenchViewMode::File
                && tab.load_generation == 0
                && tab
                    .diff
                    .as_ref()
                    .is_some_and(|diff| diff.repository_area.is_some())
            {
                self.reload_tab(path.to_owned(), window, cx);
            }
            self.focus_active_file(window, cx);
            cx.notify();
        }
    }

    pub(super) fn toggle_view_mode(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.branch_review.has_preview() {
            return;
        }
        let Some(path) = self.active_path.as_deref() else {
            return;
        };
        let Some(index) = self.tab_index(path) else {
            return;
        };
        let tab = &self.tabs[index];
        let mode = match tab.mode {
            WorkbenchViewMode::File
                if !tab.diff.as_ref().is_some_and(WorkbenchDiff::has_content)
                    && tab.preview.is_some() =>
            {
                WorkbenchViewMode::Preview
            }
            WorkbenchViewMode::File => WorkbenchViewMode::Diff,
            WorkbenchViewMode::Diff | WorkbenchViewMode::Preview => WorkbenchViewMode::File,
        };
        self.set_view_mode(mode, window, cx);
    }

    pub(super) fn navigate_hunk(
        &mut self,
        direction: isize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.branch_review.has_preview() {
            return;
        }
        let Some(path) = self.active_path.as_deref() else {
            return;
        };
        let Some(index) = self.tab_index(path) else {
            return;
        };
        let tab = &mut self.tabs[index];
        let Some(diff) = tab.diff.as_mut() else {
            return;
        };
        if tab.mode != WorkbenchViewMode::Diff || diff.hunk_lines.is_empty() {
            return;
        }
        let next = if direction.is_positive() {
            diff.selected_hunk
                .checked_add(1)
                .filter(|next| *next < diff.hunk_lines.len())
        } else {
            diff.selected_hunk.checked_sub(1)
        };
        let Some(next) = next else {
            return;
        };
        let line = diff.hunk_lines[next];
        diff.selected_hunk = next;
        let Some(editor) = diff.editor.clone() else {
            return;
        };
        editor.update(cx, |editor, cx| {
            editor.set_cursor_position(
                Position {
                    line: u32::try_from(line).unwrap_or(u32::MAX),
                    character: 0,
                },
                window,
                cx,
            );
        });
        cx.notify();
    }
}

impl WorkbenchTab {
    pub(super) fn reveal_position(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, AgentWorkbench>,
    ) {
        let Some(position) = self.pending_position.take() else {
            return;
        };
        // The editor API also moves keyboard focus. A late file read must
        // never steal it back from another file, picker or conversation.
        if self.mode == WorkbenchViewMode::File {
            self.editor.update(cx, |editor, cx| {
                if editor.focus_handle(cx).is_focused(window) {
                    editor.set_cursor_position(position, window, cx);
                    if position.line > 8 && window.viewport_size().height >= px(760.) {
                        let row = editor
                            .line_height()
                            .unwrap_or_else(|| cx.theme().mono_font_size * 1.5);
                        if let Ok(index) = u16::try_from(position.line - 8) {
                            editor.set_scroll_offset(
                                gpui_kit::point(px(0.), -(row * f32::from(index))),
                                cx,
                            );
                        }
                    }
                }
            });
        }
    }
}
