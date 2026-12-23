use super::file_icons::file_icon;
use super::*;
use crate::components::visual::tabbable_button;

impl AgentWorkbench {
    pub(super) fn render_tree(&self, view: Entity<Self>, window: &Window, cx: &App) -> AnyElement {
        if let Some((_, error)) = self.tree_error.clone() {
            let retry_view = view;
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .px(px(14.))
                .text_center()
                .id("workbench-tree-error")
                .role(gpui_kit::Role::Alert)
                .aria_label(error.clone())
                .child(Icon::new(IconName::CircleX).small())
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(error),
                )
                .child(
                    Button::new("retry-workbench-tree")
                        .ghost()
                        .small()
                        .label("Retry")
                        .on_click(move |_, _, cx| {
                            retry_view.update(cx, Self::retry_tree);
                        }),
                )
                .into_any_element();
        }
        if !self.directories.contains_key("") {
            return Self::render_loading_lines(cx, 5);
        }
        let tree_state = self.tree_state.clone();
        let focused = self.files_focus.contains_focused(window, cx);
        let entries = tree(&tree_state, move |index, entry, selected, _window, cx| {
            let item = entry.item();
            let path = item.id.to_string();
            let depth = entry.depth();
            let is_folder = entry.is_folder();
            let icon = if is_folder {
                Icon::new(if entry.is_expanded() {
                    IconName::FolderOpen
                } else {
                    IconName::Folder
                })
                .size(px(14.))
                .flex_none()
                .text_color(cx.theme().muted_foreground)
                .into_any_element()
            } else {
                file_icon(&path, cx)
            };
            let view = view.clone();
            ListItem::new(index)
                .w_full()
                .px(px(8.))
                .pl(px(8.) + px(14.) * depth)
                .rounded(px(5.))
                .when(selected, |this| this.bg(cx.theme().sidebar_accent))
                .child(
                    h_flex().min_w_0().gap(px(7.)).child(icon).child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(item.label.clone()),
                    ),
                )
                .when(!is_folder && !entry.is_disabled(), |this| {
                    this.on_click(move |_, window, cx| {
                        view.update(cx, |workbench, cx| {
                            workbench.open_entry(path.clone(), window, cx);
                        });
                    })
                })
        });
        div()
            .id("workbench-file-tree")
            .role(gpui_kit::Role::Group)
            .aria_label("Project files")
            .track_focus(&self.files_focus)
            .tab_index(0)
            .flex_1()
            .min_h_0()
            .border_1()
            .border_color(if focused {
                cx.theme().ring
            } else {
                cx.theme().transparent
            })
            .child(entries)
            .into_any_element()
    }

    pub(super) fn confirm_file(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let selected = self
            .tree_state
            .read(cx)
            .selected_entry()
            .filter(|entry| !entry.is_disabled());
        if let Some(entry) = selected {
            if entry.is_folder() {
                window.dispatch_action(
                    Box::new(gpui_kit::base::actions::Confirm { secondary: false }),
                    cx,
                );
            } else {
                let path = entry.item().id.to_string();
                self.open_entry(path, window, cx);
            }
        }
    }

    pub(super) fn render_tab_bar(&self, view: &Entity<Self>, cx: &App) -> AnyElement {
        let active_index = self
            .active_path
            .as_deref()
            .and_then(|path| self.tab_index(path));
        let paths = self
            .tabs
            .iter()
            .map(|tab| tab.path.clone())
            .collect::<Vec<_>>();
        let tab_view = view.clone();
        TabBar::new("workbench-tabs")
            .track_scroll(&self.tab_scroll)
            .w_full()
            .underline()
            .with_size(gpui_kit::component::Size::Medium)
            .max_width(px(212.))
            .menu(true)
            .when_some(active_index, TabBar::selected_index)
            .on_click(move |index: &usize, window, cx| {
                if let Some(path) = paths.get(*index) {
                    tab_view.update(cx, |workbench, cx| {
                        workbench.activate_tab(path.clone(), cx);
                        workbench.focus_active_file(window, cx);
                    });
                }
            })
            .children(self.tabs.iter().map(|tab| {
                let path = tab.path.clone();
                let close_path = path.clone();
                let close_view = view.clone();
                let accessible_label = self.tab_accessibility_label(&path);
                let status = tab
                    .diff
                    .as_ref()
                    .map(|diff| (diff.status_icon(), diff.status_color(cx)));
                Tab::new()
                    .label(self.tab_label(&path))
                    .aria_label(accessible_label)
                    .text_size(px(13.))
                    .when(self.active_path.as_ref() == Some(&path), |tab| {
                        tab.font_semibold()
                    })
                    .prefix(h_flex().gap(px(5.)).child(file_icon(&path, cx)).when(
                        tab.pinned,
                        |row| {
                            row.child(
                                Icon::new(gpui_kit::assets::IconName::Pin)
                                    .size(px(12.))
                                    .text_color(cx.theme().magenta),
                            )
                        },
                    ))
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(path.clone()).build(window, cx)
                    })
                    .suffix(
                        h_flex()
                            .gap(px(4.))
                            .when_some(status, |row, (icon, color)| {
                                row.child(Icon::new(icon).xsmall().text_color(color))
                            })
                            .child(
                                Button::new(format!("close-workbench-tab-{close_path}"))
                                    .ghost()
                                    .xsmall()
                                    .size(px(20.))
                                    .p_0()
                                    .icon(IconName::Close)
                                    .accessibility_label(format!("Close file {close_path}"))
                                    .tooltip("Close file")
                                    .on_click(move |_, window, cx| {
                                        cx.stop_propagation();
                                        close_view.update(cx, |workbench, cx| {
                                            let active =
                                                workbench.active_path.as_ref() == Some(&close_path);
                                            workbench.close_tab(&close_path, cx);
                                            if active {
                                                workbench.focus_active_file(window, cx);
                                            }
                                        });
                                    })
                                    .map(|button| tabbable_button(button, true)),
                            ),
                    )
            }))
            .into_any_element()
    }

    fn tab_label(&self, path: &str) -> String {
        let paths = self
            .tabs
            .iter()
            .map(|tab| tab.path.as_str())
            .collect::<Vec<_>>();
        shortest_unique_suffix(path, &paths)
    }

    fn tab_accessibility_label(&self, path: &str) -> String {
        let mut label = self.tab_label(path);
        if self
            .tab_index(path)
            .is_some_and(|index| self.tabs[index].pinned)
        {
            label.push_str(", pinned");
        }
        self.tab_index(path)
            .and_then(|index| self.tabs[index].diff.as_ref())
            .map_or_else(
                || label.clone(),
                |diff| format!("{label}, {}", diff.status_label()),
            )
    }
}
