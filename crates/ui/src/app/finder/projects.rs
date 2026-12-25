//! Local project navigation. A search scope never changes a draft's workspace.
use super::*;
use gpui_kit::{App, assets::IconName as Glyph};
use magenta_core::Project;
use std::path::Path;

pub(super) struct ProjectResult {
    project: Project,
    group: Option<String>,
    tab: Option<u64>,
}

impl ProjectResult {
    // The last components often distinguish otherwise identical folder names.
    // Keep the complete path in the tooltip and accessibility label.
    fn subtitle(&self, path: &str, compact: bool) -> String {
        let group = self
            .group
            .as_deref()
            .filter(|name| !compact && name.chars().count() <= 24)
            .unwrap_or_default();
        let budget: usize = if compact { 21 } else { 55 };
        let space = budget.saturating_sub(group.chars().count()).max(20);
        let short = path.char_indices().rev().nth(space).map_or_else(
            || path.to_owned(),
            |(start, _)| {
                let suffix = &path[start..];
                let suffix = suffix
                    .find(std::path::MAIN_SEPARATOR)
                    .filter(|index| *index < suffix.len() / 2)
                    .map_or(suffix, |index| &suffix[index..]);
                format!("…{suffix}")
            },
        );
        if group.is_empty() {
            short
        } else {
            format!("{group}  ·  {short}")
        }
    }
}

impl MainView {
    pub(super) fn project_results(&self, query: &str, cx: &App) -> Vec<ProjectResult> {
        let sidebar = self.sidebar.read(cx);
        let mut tabs = HashMap::new();
        for tab in self.open_tabs() {
            if let Some(root) = tab.composer.read(cx).workspace_root() {
                tabs.entry(root).or_insert_with(|| tab.key());
            }
        }
        if let Some(root) = self.tab.composer.read(cx).workspace_root() {
            tabs.insert(root, self.tab.key());
        }
        let query = query.to_lowercase();
        let mut rows = sidebar
            .registered_projects()
            .into_iter()
            .filter_map(|project| {
                let group = sidebar.project_group(&project.root);
                let text = format!(
                    "{} {} {}",
                    project.name,
                    group.unwrap_or_default(),
                    project.root.display()
                )
                .to_lowercase();
                query
                    .split_whitespace()
                    .all(|word| text.contains(word))
                    .then(|| ProjectResult {
                        group: group.map(str::to_owned),
                        tab: tabs.get(&project.root).copied(),
                        project,
                    })
            })
            .collect::<Vec<_>>();
        if !query.is_empty() {
            rows.sort_by_key(|row| {
                let name = row.project.name.to_lowercase();
                (name != query, !name.starts_with(&query))
            });
        }
        rows
    }

    pub(super) fn confirm_project(
        &mut self,
        history: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let query = self.finder_input.read(cx).value();
        if let Some(row) = self
            .project_results(query.trim(), cx)
            .get(self.finder_selected)
        {
            if history {
                self.search_project_chats(row.project.clone(), window, cx);
            } else {
                self.switch_project(row, window, cx);
            }
        }
    }

    fn switch_project(
        &mut self,
        row: &ProjectResult,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(key) = row.tab {
            if !self.open_tabs().any(|tab| {
                tab.key() == key
                    && tab.composer.read(cx).workspace_root().as_ref() == Some(&row.project.root)
            }) {
                return;
            }
            self.close_finder(window, cx);
            if self.tab.key() == key {
                if !self.leave_configuration(cx) {
                    return;
                }
                self.fold_agents(window, cx);
                self.park_tools(cx);
                self.reveal_chat(window, cx);
                self.focus_conversation_input(window, cx);
            } else {
                self.start_navigation(history::Navigation::SelectTab(key), window, cx);
            }
        } else if crate::settings::active_backend(cx).supports_projects() {
            self.close_finder(window, cx);
            self.open_project_chat(row.project.clone(), window, cx);
        } else {
            self.search_project_chats(row.project.clone(), window, cx);
        }
    }

    pub(in crate::app) fn search_project_chats(
        &mut self,
        project: Project,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.open_finder(window, cx);
        if self.finder_open.is_open() {
            self.finder_filter.workspace_root = Some(project.root);
            self.schedule_finder_search(window, cx);
        }
    }

    pub(super) fn history_project_chip(
        &self,
        root: &Path,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let name = self.project_for_history(root.to_owned(), cx).name;
        let color = self
            .sidebar
            .read(cx)
            .project_color(root)
            .unwrap_or(cx.theme().magenta);
        h_flex()
            .id("project-history-scope")
            .debug_selector(|| "project-history-scope".into())
            .items_center()
            .h(px(36.))
            .gap(px(7.))
            .flex_none()
            .px(px(13.))
            .bg(color.opacity(0.045))
            .child(Icon::new(Glyph::Folder).size(px(14.)).text_color(color))
            .child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child("In"),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .font_medium()
                    .child(name),
            )
            .child(
                Button::new("clear-project-history")
                    .debug_selector(|| "clear-project-history".into())
                    .small()
                    .ghost()
                    .compact()
                    .label("All projects")
                    .tooltip(format!("Remove project filter · {}", root.display()))
                    .accessibility_label("Remove project filter")
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.finder_filter.workspace_root = None;
                        main.finder_selected = 0;
                        main.schedule_finder_search(window, cx);
                        main.finder_input
                            .read(cx)
                            .focus_handle(cx)
                            .focus(window, cx);
                    })),
            )
    }

    fn project_row(
        &self,
        index: usize,
        row: ProjectResult,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let selected = self.finder_selected == index;
        let project = row.project.clone();
        let path = project.root.display().to_string();
        let current = row.tab == Some(self.tab.key());
        let hint = if current {
            "Current"
        } else if row.tab.is_some() {
            "Open tab"
        } else if crate::settings::active_backend(cx).supports_projects() {
            "New chat"
        } else {
            "History"
        };
        let name = project.name.clone();
        let subtitle = row.subtitle(&path, compact);
        let group = row.group.as_deref().unwrap_or_default();
        let button = Button::new(("finder-project", index))
            .debug_selector(move || format!("finder-project-{index}"))
            .role(Role::ListBoxOption)
            .accessibility_label(format!("{name} {group}, {path}, {hint}"))
            .tooltip(path)
            .flex_1()
            .min_w_0()
            .h(px(54.))
            .ghost()
            .small()
            .selected(selected)
            .rounded(px(8.))
            .px(px(10.))
            .when(selected, |b| {
                b.bg(cx.theme().accent)
                    .text_color(cx.theme().accent_foreground)
            })
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        Icon::new(if current {
                            Glyph::FolderOpen
                        } else {
                            Glyph::Folder
                        })
                        .size(px(16.))
                        .text_color(
                            self.sidebar
                                .read(cx)
                                .project_color(&project.root)
                                .unwrap_or(if current {
                                    cx.theme().magenta
                                } else {
                                    cx.theme().muted_foreground
                                }),
                        ),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(13.))
                                    .font_medium()
                                    .child(name),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(subtitle),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(cx.theme().muted_foreground)
                            .child(hint),
                    ),
            )
            .on_click(
                cx.listener(move |main, _, window, cx| main.switch_project(&row, window, cx)),
            );
        Self::project_actions(index, project, button, cx)
    }

    fn project_actions(
        index: usize,
        project: Project,
        button: impl IntoElement,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let history = project.clone();
        h_flex()
            .w_full()
            .flex_none()
            .min_w_0()
            .gap(px(3.))
            .items_center()
            .child(button)
            .child(
                Button::new(("finder-project-history", index))
                    .debug_selector(move || format!("finder-project-history-{index}"))
                    .ghost()
                    .small()
                    .compact()
                    .flex_none()
                    .icon(Icon::new(Glyph::Search).size(px(15.)))
                    .accessibility_label("Search chats in this project")
                    .tooltip("Search chats in this project")
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.search_project_chats(history.clone(), window, cx);
                    })),
            )
            .when(
                crate::settings::active_backend(cx).supports_projects(),
                |line| {
                    line.child(
                        Button::new(("finder-project-chat", index))
                            .debug_selector(move || format!("finder-project-chat-{index}"))
                            .ghost()
                            .small()
                            .compact()
                            .flex_none()
                            .icon(Icon::new(Glyph::MessageSquarePlus).size(px(15.)))
                            .accessibility_label("New chat in this project")
                            .tooltip("New chat in this project")
                            .on_click(cx.listener(move |main, _, window, cx| {
                                main.close_finder(window, cx);
                                main.open_project_chat(project.clone(), window, cx);
                            })),
                    )
                },
            )
            .into_any_element()
    }

    pub(super) fn project_rows(
        &self,
        rows: Vec<ProjectResult>,
        query: &str,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let empty = rows.is_empty();
        self.finder_list()
            .children(
                rows.into_iter()
                    .enumerate()
                    .map(|(index, row)| self.project_row(index, row, compact, cx)),
            )
            .when(empty, |list| {
                let (title, hint) = if query.is_empty() {
                    (
                        "No projects yet",
                        "Attach a folder to a chat to see it here.",
                    )
                } else {
                    (
                        "No matching projects",
                        "Try a project name, group or part of its path.",
                    )
                };
                list.child(crate::components::visual::empty_state(
                    Glyph::Folder,
                    title,
                    hint,
                    cx,
                ))
            })
            .into_any_element()
    }
}
