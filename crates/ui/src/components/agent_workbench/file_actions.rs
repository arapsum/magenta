use super::*;
use crate::components::visual::tabbable_button;
use gpui_kit::assets::IconName as Glyph;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};

impl AgentWorkbench {
    pub(crate) fn has_file_proposal(&self, path: &str) -> bool {
        self.tab_index(path)
            .and_then(|index| self.tabs[index].diff.as_ref())
            .is_some_and(|diff| diff.repository_area.is_none())
    }

    pub(super) fn project_actions(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .flex_none()
            .gap(px(2.))
            .child(
                Button::new("workbench-project-tasks")
                    .debug_selector(|| "workbench-project-tasks".into())
                    .ghost()
                    .with_size(self.header_button_size())
                    .icon(Icon::new(Glyph::ListTodo))
                    .when(self.panel_width == header::PaneWidth::Wide, |button| {
                        button.label("Tasks")
                    })
                    .accessibility_label("Project tasks")
                    .tooltip("Plan and review work with agents")
                    .on_click(cx.listener(|workbench, _, _, cx| {
                        if let Some(project) = &workbench.project {
                            cx.emit(AgentWorkbenchEvent::ProjectTasks(project.root.clone()));
                        }
                    }))
                    .map(|button| tabbable_button(button, true)),
            )
            .when(self.catalog.supports_landmarks(), |row| {
                row.child(
                    Button::new("workbench-file-bookmarks")
                        .debug_selector(|| "workbench-file-bookmarks".into())
                        .ghost()
                        .with_size(self.header_button_size())
                        .icon(Icon::new(Glyph::BookMarked))
                        .accessibility_label("File bookmarks")
                        .tooltip("Bookmark this line or open saved locations")
                        .on_click(cx.listener(|workbench, _, window, cx| {
                            workbench.open_file_bookmarks(window, cx);
                        }))
                        .map(|button| tabbable_button(button, true)),
                )
            })
            .child(
                Button::new("workbench-project-search")
                    .debug_selector(|| "workbench-project-search".into())
                    .ghost()
                    .with_size(self.header_button_size())
                    .icon(IconName::Search)
                    .accessibility_label("Search in project")
                    .tooltip("Search in project with selected text")
                    .on_click(cx.listener(|workbench, _, _, cx| workbench.search_project(cx)))
                    .map(|button| tabbable_button(button, true)),
            )
            .child(
                Button::new("workbench-project-history")
                    .debug_selector(|| "workbench-project-history".into())
                    .ghost()
                    .with_size(self.header_button_size())
                    .icon(Icon::new(Glyph::GitCommitHorizontal))
                    .accessibility_label("View commit history")
                    .tooltip("View commit history")
                    .on_click(cx.listener(|workbench, _, _, cx| workbench.show_history(None, cx)))
                    .map(|button| tabbable_button(button, true)),
            )
    }

    pub(super) fn search_project(&self, cx: &mut Context<'_, Self>) {
        if let Some(project) = &self.project {
            cx.emit(AgentWorkbenchEvent::SearchProject {
                root: project.root.clone(),
                selection: self.selected_code(None, cx),
            });
        }
    }

    fn show_history(&self, path: Option<String>, cx: &mut Context<'_, Self>) {
        if let Some(project) = &self.project {
            cx.emit(AgentWorkbenchEvent::ProjectCommits {
                root: project.root.clone(),
                path,
            });
        }
    }

    pub(super) fn toggle_file_pin(&mut self, path: &str, cx: &mut Context<'_, Self>) {
        let Some(index) = self.tab_index(path) else {
            return;
        };
        let mut tab = self.tabs.remove(index);
        tab.pinned = !tab.pinned;
        // Pinned files form a stable prefix, also used by keyboard traversal.
        let boundary = self.tabs.partition_point(|tab| tab.pinned);
        self.tabs.insert(boundary, tab);
        self.reveal_active_tab();
        cx.notify();
    }

    fn other_files(&self) -> impl Iterator<Item = &String> {
        self.tabs
            .iter()
            .filter(|tab| {
                !tab.pinned && tab.diff.is_none() && self.active_path.as_ref() != Some(&tab.path)
            })
            .map(|tab| &tab.path)
    }

    pub(super) fn close_other_files(&mut self, cx: &mut Context<'_, Self>) {
        // Only ordinary files are eligible. Keep all review and proposal tabs.
        let paths: Vec<_> = self.other_files().cloned().collect();
        for path in paths {
            self.close_tab(&path, cx);
        }
    }

    pub(super) fn file_actions(&self, view: Entity<Self>) -> AnyElement {
        let Some(path) = self.active_path.clone() else {
            return div().into_any_element();
        };
        Button::new("workbench-file-actions")
            .debug_selector(|| "workbench-file-actions".into())
            .ghost()
            .xsmall()
            .compact()
            .icon(IconName::Ellipsis)
            .accessibility_label("File actions")
            .tooltip("File actions")
            .track_focus(&self.actions_focus)
            .dropdown_menu(move |menu, window, cx| {
                let history_path = path.clone();
                let workbench = view.read(cx);
                let has_selection = workbench.selected_code(None, cx).is_some();
                let pin_path = path.clone();
                let pinned = workbench
                    .tab_index(&path)
                    .is_some_and(|index| workbench.tabs[index].pinned);
                menu.scrollable(true)
                    .item(
                        PopupMenuItem::new(if pinned { "Unpin file" } else { "Pin file" })
                            .icon(Icon::new(if pinned { Glyph::PinOff } else { Glyph::Pin }))
                            .on_click(window.listener_for(&view, move |workbench, _, _, cx| {
                                workbench.toggle_file_pin(&pin_path, cx);
                            })),
                    )
                    .item(
                        PopupMenuItem::new("Close other unpinned files")
                            .icon(Icon::new(IconName::Close))
                            .disabled(workbench.other_files().next().is_none())
                            .on_click(window.listener_for(&view, |workbench, _, _, cx| {
                                workbench.close_other_files(cx);
                            })),
                    )
                    .separator()
                    .item(
                        PopupMenuItem::new("View file history")
                            .icon(Icon::new(Glyph::Clock))
                            .on_click(window.listener_for(&view, move |_, _, window, cx| {
                                let path = history_path.clone();
                                cx.defer_in(window, move |workbench, _, cx| {
                                    workbench.show_history(Some(path), cx);
                                });
                            })),
                    )
                    .item(
                        PopupMenuItem::new("Search selection in project")
                            .disabled(!has_selection)
                            .icon(Icon::new(IconName::Search))
                            .on_click(window.listener_for(&view, |_, _, window, cx| {
                                cx.defer_in(window, |workbench, _, cx| {
                                    workbench.search_project(cx);
                                });
                            })),
                    )
            })
            .into_any_element()
    }
}
