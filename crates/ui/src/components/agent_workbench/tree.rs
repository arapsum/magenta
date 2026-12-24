use super::file_icons::file_icon;
use super::*;
use crate::components::visual::{self, tabbable_button};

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
        if self.directories.get("").is_some_and(Vec::is_empty) {
            return v_flex()
                .w_full()
                .p(px(16.))
                .gap(px(5.))
                .debug_selector(|| "workbench-empty-folder".into())
                .text_size(px(12.))
                .child("This folder is empty")
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child("Ask Magenta to create a file, or add one and refresh."),
                )
                .into_any_element();
        }
        let focused =
            window.last_input_was_keyboard() && self.files_focus.contains_focused(window, cx);
        let active = self.active_path.clone();
        let status = self.tree_status.clone();
        let entries = tree(&self.tree_state, move |index, entry, selected, _, cx| {
            let item = entry.item();
            let path = item.id.to_string();
            let current = active.as_deref() == Some(&path) && !entry.is_folder();
            let view = view.clone();
            ListItem::new(index)
                .w_full()
                .h(px(29.))
                .p_0()
                .pr(px(6.))
                .rounded(px(5.))
                .border_1()
                .border_color(if focused && selected {
                    cx.theme().ring
                } else {
                    cx.theme().transparent
                })
                .when(current, |row| row.bg(cx.theme().sidebar_accent))
                .child(Self::tree_row(entry, current, &status, cx))
                .when(!entry.is_folder() && !entry.is_disabled(), |row| {
                    row.on_click(move |_, window, cx| {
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
            .p(px(5.))
            .child(entries)
            .into_any_element()
    }

    fn tree_row(
        entry: &gpui_kit::component::tree::TreeEntry,
        current: bool,
        status: &explorer::TreeStatus,
        cx: &App,
    ) -> impl IntoElement {
        let item = entry.item();
        let path = &item.id;
        let muted = cx.theme().muted_foreground;
        let folder = entry.is_folder();
        let open = entry.is_expanded();
        let marker = if current {
            cx.theme().magenta
        } else {
            cx.theme().transparent
        };
        h_flex()
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .h(px(27.))
            .text_size(visual::LABEL_SIZE)
            .text_color(if current {
                cx.theme().sidebar_accent_foreground
            } else {
                cx.theme().sidebar_foreground
            })
            .child(
                div()
                    .flex_none()
                    .w(px(2.))
                    .h(px(15.))
                    .rounded_full()
                    .bg(marker)
                    .mr(px(4.)),
            )
            .children((0..entry.depth().min(6)).map(|_| {
                div().flex_none().w(px(15.)).pl(px(6.)).h_full().child(
                    div()
                        .h_full()
                        .border_l_1()
                        .border_color(cx.theme().foreground.opacity(0.12)),
                )
            }))
            .child(h_flex().flex_none().w(px(15.)).when(folder, |row| {
                row.child(
                    Icon::new(if open {
                        IconName::ChevronDown
                    } else {
                        IconName::ChevronRight
                    })
                    .size(px(12.))
                    .text_color(muted),
                )
            }))
            .when(folder, |row| {
                row.child(
                    Icon::new(if open {
                        IconName::FolderOpen
                    } else {
                        IconName::Folder
                    })
                    .size(px(15.))
                    .flex_none()
                    .text_color(if open {
                        cx.theme().foreground
                    } else {
                        muted
                    }),
                )
            })
            .when(!folder && !entry.is_disabled(), |row| {
                row.child(file_icon(path, cx))
            })
            .child(
                div()
                    .mx(px(7.))
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .when(folder, gpui_kit::component::StyledExt::font_medium)
                    .when(current, gpui_kit::component::StyledExt::font_semibold)
                    .when(entry.is_disabled(), |label| {
                        label.text_size(px(12.)).text_color(muted)
                    })
                    .child(item.label.clone()),
            )
            .when_some(status.markers(path, folder, cx), |row, badge| {
                row.child(badge)
            })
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
            // Keep the 36 px strip aligned with Files and Changes. Native
            // dock tabs supply selected fill, hover and overflow behaviour.
            .h(px(36.))
            .bg(cx.theme().tab_bar)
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
                    .text_size(visual::LABEL_SIZE)
                    .when(self.active_path.as_ref() == Some(&path), |tab| {
                        let mut shadows = visual::elevation(visual::Elevation::Control, cx);
                        shadows.push(
                            gpui_kit::component::box_shadow(0., -2., 0., 0., cx.theme().magenta)
                                .inset(),
                        );
                        tab.font_semibold().shadow(shadows)
                    })
                    .prefix(
                        h_flex()
                            // The dock variant pads the inner label by 12 px.
                            // Return 8 px on each side to the icon and close button.
                            .pl(px(6.))
                            .mr(px(-8.))
                            .gap(px(5.))
                            .child(file_icon(&path, cx))
                            .when(tab.pinned, |row| {
                                row.child(
                                    Icon::new(gpui_kit::assets::IconName::Pin)
                                        .size(px(12.))
                                        .text_color(cx.theme().magenta),
                                )
                            }),
                    )
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(path.clone()).build(window, cx)
                    })
                    .suffix(
                        h_flex()
                            .ml(px(-8.))
                            .pr(px(6.))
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
                                    .text_color(cx.theme().muted_foreground)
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
