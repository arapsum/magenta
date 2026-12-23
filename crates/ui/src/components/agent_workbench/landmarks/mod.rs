//! Named file positions live in the local profile, separate from saved messages.
mod render;

use super::*;
use gpui_kit::Focusable as _;
use magenta_core::{
    MAX_LANDMARK_NAME_CHARS, MAX_PROJECT_LANDMARKS, ProjectLandmark,
    ProjectLandmarkChange as Change, StorageErrorKind,
};

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
pub(super) struct CloseFileBookmarks;

pub(super) struct FileBookmarks {
    rows: Vec<ProjectLandmark>,
    target: Option<ProjectLandmark>,
    name: Entity<InputState>,
    pending: bool,
    error: Option<String>,
    _subscription: Subscription,
}

impl FileBookmarks {
    fn existing(&self) -> Option<&ProjectLandmark> {
        let target = self.target.as_ref()?;
        self.rows
            .iter()
            .find(|row| row.path == target.path && row.line == target.line)
    }

    fn draft(&self, cx: &App) -> Option<ProjectLandmark> {
        let mut mark = self.target.clone()?;
        mark.name = self.name.read(cx).value().trim().to_owned();
        Some(mark)
    }

    fn can_save(&self, cx: &App) -> bool {
        !self.pending
            && self
                .draft(cx)
                .is_some_and(|mark| mark.is_valid() && self.existing() != Some(&mark))
    }

    fn select(&mut self, mark: ProjectLandmark, window: &mut Window, cx: &mut App) {
        self.name.update(cx, |input, cx| {
            input.set_value(mark.name.clone(), window, cx);
            input.focus(window, cx);
            input.select_all(window, cx);
        });
        self.target = Some(mark);
        self.error = None;
    }
}

impl AgentWorkbench {
    pub(super) fn open_file_bookmarks(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.project.is_none() || !self.catalog.supports_landmarks() {
            return;
        }
        let target = self.file_location(cx).and_then(|(path, position)| {
            let index = self.tab_index(&path)?;
            (self.tabs[index].state == TabLoadState::Ready).then_some(ProjectLandmark {
                path,
                line: position.line,
                column: position.character,
                name: String::new(),
            })
        });
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Bookmark name"));
        let subscription = cx.subscribe_in(
            &name,
            window,
            |workbench, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => workbench.save_bookmark(window, cx),
                InputEvent::Change => cx.notify(),
                _ => {}
            },
        );
        if target.is_some() {
            name.read(cx).focus_handle(cx).focus(window, cx);
        } else {
            self.panel_focus.focus(window, cx);
        }
        self.bookmarks = Some(FileBookmarks {
            rows: Vec::new(),
            name,
            target,
            pending: false,
            error: None,
            _subscription: subscription,
        });
        self.request_bookmarks(None, window, cx);
    }

    fn close_file_bookmarks(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.bookmarks = None;
        if self.explorer_open && window.viewport_size().width < COMPACT_WIDTH {
            self.files_focus.focus(window, cx);
        } else {
            self.focus_active_file(window, cx);
        }
        cx.notify();
    }

    fn jump_to_bookmark(
        &mut self,
        mark: &ProjectLandmark,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(project) = self.project.as_ref() else {
            return;
        };
        if self.bookmarks.as_ref().is_none_or(|panel| panel.pending) {
            return;
        }
        if self.has_file_proposal(&mark.path) {
            if let Some(panel) = &mut self.bookmarks {
                panel.error =
                    Some("Close this file’s review tab before opening its bookmark.".into());
            }
            cx.notify();
            return;
        }
        let position = Position {
            line: mark.line,
            character: mark.column,
        };
        self.bookmarks = None;
        self.open_project_search_match(
            &project.root.clone(),
            mark.path.clone(),
            position,
            window,
            cx,
        );
    }

    fn save_bookmark(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(panel) = &self.bookmarks
            && panel.can_save(cx)
            && let Some(mark) = panel.draft(cx)
        {
            self.request_bookmarks(Some(Change::Save(mark)), window, cx);
        }
    }

    fn request_bookmarks(
        &mut self,
        change: Option<Change>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(project), Some(panel)) = (&self.project, &mut self.bookmarks) else {
            return;
        };
        if panel.pending {
            return;
        }
        panel.pending = true;
        panel.error = None;
        let input = panel.name.clone();
        let root = project.root.clone();
        let catalog = self.catalog.clone();
        cx.spawn_in(window, async move |view, window| {
            let loading = change.is_none();
            let remove = matches!(change, Some(Change::Remove { .. }));
            let result = match change {
                Some(edit) => catalog.update_project_landmark(root, edit).await,
                None => catalog.project_landmarks(root).await,
            };
            _ = view.update_in(window, |workbench, window, cx| {
                // Every opening gets a fresh input. Ignore a result for a closed
                // panel, even after switching away from a project and back.
                let Some(panel) = workbench.bookmarks.as_mut().filter(|panel| panel.name == input) else {
                    return;
                };
                panel.pending = false;
                match result {
                    Ok(rows) => {
                        let removed_target = remove && panel.existing().is_some();
                        panel.rows = rows;
                        if removed_target && panel.existing().is_none() {
                            panel.name.update(cx, |state, cx| state.set_value("", window, cx));
                        } else if loading && let Some(existing) = panel.existing()
                            && panel.name.read(cx).value().is_empty()
                        {
                            let name = existing.name.clone();
                            panel.name.update(cx, |state, cx| state.set_value(name, window, cx));
                        }
                    }
                    Err(error) => {
                        let message = match error.kind {
                            StorageErrorKind::NotFound => "Register this project to save file bookmarks.".into(),
                            StorageErrorKind::Conflict => format!("Remove a bookmark to stay within the limit of {MAX_PROJECT_LANDMARKS}."),
                            _ if loading => "Could not read bookmarks. Close this panel and try again.".into(),
                            _ => "Could not save changes. Try again.".into(),
                        };
                        panel.error = Some(message);
                    }
                }
                cx.notify();
            });
        }).detach();
        cx.notify();
    }
}
