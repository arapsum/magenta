use gpui_kit::component::kbd::Kbd;

use super::file_icons::file_icon;
use super::*;
use crate::app::FinderAction;
use crate::components::visual::{SurfaceLevel, surface, tabbable_button};

impl AgentWorkbench {
    pub(super) fn render_empty_editor(
        &self,
        view: &Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let has_project = self.project.is_some();
        v_flex()
            .id("workbench-empty-editor")
            .debug_selector(|| "workbench-empty-editor".into())
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .flex_none()
                    .min_h(relative(1.))
                    .w_full()
                    .justify_center()
                    .items_center()
                    .px(px(14.))
                    .py(px(22.))
                    .child(
                        v_flex()
                            .w_full()
                            .max_w(px(318.))
                            .gap(px(20.))
                            .child(self.empty_editor_heading(cx))
                            .when(has_project, |column| {
                                column.child(self.start_actions(view, window, cx))
                            })
                            .when(!self.closed_files.is_empty(), |column| {
                                column.child(self.render_recently_closed(view, cx))
                            }),
                    ),
            )
            .into_any_element()
    }

    fn empty_editor_heading(&self, cx: &App) -> gpui_kit::Div {
        let name = self
            .project
            .as_ref()
            .map_or_else(|| "No project".to_owned(), |project| project.name.clone());
        v_flex()
            .gap(px(7.))
            .items_center()
            .text_center()
            .child(
                Icon::new(IconName::FolderOpen)
                    .size(px(30.))
                    .text_color(cx.theme().magenta),
            )
            .child(
                div()
                    .max_w_full()
                    .truncate()
                    .text_size(px(21.))
                    .line_height(px(27.))
                    .font_semibold()
                    .child(name),
            )
            .when(self.project.is_none(), |column| {
                column.child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child("Attach a project to browse its files."),
                )
            })
    }

    fn start_actions(&self, view: &Entity<Self>, window: &Window, cx: &App) -> impl IntoElement {
        let search = view.clone();
        let changes = view.clone();
        let readme = self.directories.get("").and_then(|entries| {
            entries.iter().find(|entry| {
                entry.kind == WorkspaceEntryKind::File
                    && entry.name.eq_ignore_ascii_case("README.md")
                    && !self
                        .closed_files
                        .iter()
                        .rev()
                        .take(3)
                        .any(|(path, _)| path == &entry.path)
            })
        });
        let review_label = match self
            .repository_status
            .as_ref()
            .map(|status| status.changes.len())
        {
            Some(1) => "Review 1 change".to_owned(),
            Some(n) if n > 1 => format!("Review {n} changes"),
            _ => "View changes".to_owned(),
        };
        v_flex()
            .gap(px(2.))
            .w_full()
            .child(Self::start_row(
                self.quick_open_button("workbench-quick-open"),
                Icon::new(gpui_kit::assets::IconName::Files),
                "Quick Open".into(),
                Kbd::global_binding_for_action(&FinderAction::Files, window),
                cx,
            ))
            .child(Self::start_row(
                Button::new("workbench-start-search")
                    .debug_selector(|| "workbench-start-search".into())
                    .on_click(move |_, _, cx| {
                        search.update(cx, |workbench, cx| workbench.search_project(cx));
                    }),
                Icon::new(IconName::Search),
                "Search in project".into(),
                Kbd::global_binding_for_action(&FinderAction::Code, window),
                cx,
            ))
            .when(self.repository_status.is_some(), |column| {
                column.child(Self::start_row(
                    Button::new("workbench-start-changes")
                        .debug_selector(|| "workbench-start-changes".into())
                        .on_click(move |_, window, cx| {
                            changes.update(cx, |workbench, cx| {
                                workbench.show_section(WorkbenchSection::Changes, window, cx);
                            });
                        }),
                    Icon::new(gpui_kit::assets::IconName::GitCompare),
                    review_label,
                    None,
                    cx,
                ))
            })
            .when_some(readme, |column, entry| {
                let view = view.clone();
                let path = entry.path.clone();
                column.child(Self::start_row(
                    Button::new("workbench-start-readme")
                        .debug_selector(|| "workbench-start-readme".into())
                        .on_click(move |_, window, cx| {
                            view.update(cx, |workbench, cx| {
                                if let Some(root) = workbench
                                    .project
                                    .as_ref()
                                    .map(|project| project.root.clone())
                                {
                                    workbench.quick_open(&root, path.clone(), None, window, cx);
                                }
                            });
                        }),
                    Icon::new(gpui_kit::assets::IconName::BookOpen),
                    "Open README".into(),
                    None,
                    cx,
                ))
            })
    }

    fn start_row(
        button: Button,
        icon: Icon,
        label: String,
        key: Option<Kbd>,
        cx: &App,
    ) -> impl IntoElement {
        let row = h_flex()
            .w_full()
            .min_w_0()
            .gap(px(10.))
            .child(
                icon.size(px(15.))
                    .flex_none()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .child(label.clone()),
            )
            .when_some(key, |row, key| {
                row.child(
                    key.outline()
                        .rounded(px(4.))
                        .border_color(cx.theme().border)
                        .bg(surface(SurfaceLevel::Raised, cx))
                        .text_color(cx.theme().muted_foreground)
                        .text_size(px(11.)),
                )
            });
        tabbable_button(
            button
                .ghost()
                .w_full()
                .h(px(36.))
                .px(px(10.))
                .rounded(px(6.))
                .accessibility_label(label)
                .child(row),
            true,
        )
    }

    pub(super) fn quick_open_button(&self, id: &'static str) -> Button {
        let panel_focus = self.panel_focus.clone();
        Button::new(id)
            .debug_selector(move || id.to_owned())
            .accessibility_label("Quick Open")
            .on_click(move |_, window, cx| {
                // A compact workbench can cover the focused composer.
                panel_focus.dispatch_action(&FinderAction::Files, window, cx);
            })
    }

    fn render_recently_closed(&self, view: &Entity<Self>, cx: &App) -> AnyElement {
        v_flex()
            .id("workbench-recently-closed")
            .role(gpui_kit::Role::Group)
            .aria_label("Recently closed")
            .min_w_0()
            .gap(px(6.))
            .child(
                div()
                    .px(px(2.))
                    .text_size(px(11.))
                    .font_medium()
                    .text_color(cx.theme().muted_foreground)
                    .child("Recently closed"),
            )
            .child(
                v_flex()
                    .gap(px(2.))
                    .p(px(4.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(surface(SurfaceLevel::Raised, cx))
                    .children(
                        self.closed_files
                            .iter()
                            .rev()
                            .take(3)
                            .enumerate()
                            .map(|(index, (path, _))| Self::recent_file_row(index, path, view, cx)),
                    ),
            )
            .into_any_element()
    }

    fn recent_file_row(
        index: usize,
        path: &str,
        view: &Entity<Self>,
        cx: &App,
    ) -> impl IntoElement {
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
        let display_parent = (!parent.is_empty()).then_some(parent);
        let reopen_path = path.to_owned();
        let view = view.clone();
        tabbable_button(
            Button::new(format!("recently-closed-{path}"))
                .debug_selector(move || format!("recently-closed-file-{index}"))
                .ghost()
                .w_full()
                .h(px(39.))
                .px(px(8.))
                .rounded(px(6.))
                .accessibility_label(format!("Reopen {path}"))
                .tooltip(path.to_owned())
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .gap(px(8.))
                        .child(file_icon(path, cx))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .text_left()
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_medium()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .child(name.to_owned()),
                                )
                                .when_some(display_parent, |label, parent| {
                                    label.child(
                                        div()
                                            .text_size(px(10.))
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(parent.to_owned()),
                                    )
                                }),
                        )
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .xsmall()
                                .flex_none()
                                .text_color(cx.theme().muted_foreground),
                        ),
                )
                .on_click(move |_, window, cx| {
                    view.update(cx, |workbench, cx| {
                        workbench.reopen_closed_file(reopen_path.clone(), window, cx);
                    });
                }),
            true,
        )
    }
}
