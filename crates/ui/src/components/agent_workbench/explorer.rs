use super::*;
use crate::components::visual::tabbable_button;
use gpui_kit::assets::IconName as Glyph;
use magenta_core::RepositoryChangeKind;

/// Built only when Git's snapshot changes. Looking up a visible row should
/// never require scanning the repository or even the whole list of changes.
#[derive(Default)]
pub(super) struct TreeStatus {
    files: HashMap<String, [Option<RepositoryChangeKind>; 2]>,
    folders: HashSet<String>,
}

impl TreeStatus {
    pub(super) fn new(status: &RepositoryStatus) -> Self {
        let mut badges = Self::default();
        for change in &status.changes {
            badges
                .files
                .insert(change.path.clone(), [change.staged, change.unstaged]);
            for path in std::iter::once(&change.path).chain(&change.original_path) {
                badges.folders.extend(ancestors(path).map(str::to_owned));
            }
        }
        badges
    }

    pub(super) fn markers(&self, path: &str, folder: bool, cx: &App) -> Option<AnyElement> {
        if folder {
            return self.folders.contains(path).then(|| {
                div()
                    .id("changed-folder")
                    .aria_label("Contains changes")
                    .size(px(6.))
                    .mx(px(5.))
                    .rounded_full()
                    .bg(cx.theme().warning)
                    .into_any_element()
            });
        }
        let kinds = self.files.get(path)?;
        Some(
            h_flex()
                .flex_none()
                .gap(px(2.))
                .children(kinds.iter().zip(["Staged", "Working tree"]).filter_map(
                    |(&kind, area)| {
                        let kind = kind?;
                        let label = format!("{area} · {}", changes::kind_label(kind));
                        Some(
                            div()
                                .id(area)
                                .aria_label(label.clone())
                                .child(changes::status_marker(kind, cx))
                                .tooltip(move |window, cx| {
                                    gpui_kit::component::tooltip::Tooltip::new(label.clone())
                                        .build(window, cx)
                                }),
                        )
                    },
                ))
                .into_any_element(),
        )
    }
}

fn ancestors(path: &str) -> impl Iterator<Item = &str> {
    path.match_indices('/').map(|(index, _)| &path[..index])
}

impl AgentWorkbench {
    pub(super) fn rebuild_tree(&mut self, cx: &mut Context<'_, Self>) {
        let items = self
            .directories
            .get("")
            .into_iter()
            .flatten()
            .map(|entry| self.tree_item(entry))
            .collect::<Vec<_>>();
        self.tree_state.update(cx, |state, cx| {
            // A folder may finish loading while the user is exploring with the arrow keys.
            let selection = state
                .selected_item()
                .map(|item| item.id.clone())
                .or_else(|| self.active_path.clone().map(Into::into));
            state.set_items(items, cx);
            let requested = self
                .pending_folder
                .as_ref()
                .and_then(|id| state.index_of(id));
            if requested.is_some() {
                self.pending_folder = None;
            }
            if let Some(index) =
                requested.or_else(|| selection.and_then(|path| state.index_of(&path)))
            {
                state.set_selected_index(Some(index), cx);
                state.scroll_to_item(index, gpui_kit::ScrollStrategy::Nearest);
            }
        });
    }

    fn tree_item(&self, entry: &WorkspaceEntry) -> TreeItem {
        let mut item = TreeItem::new(entry.path.clone(), entry.name.clone())
            .expanded(self.expanded.contains(&entry.path));
        if entry.kind == WorkspaceEntryKind::Directory {
            let children = self.directories.get(&entry.path);
            if let Some(children) = children.filter(|entries| !entries.is_empty()) {
                item = item.children(children.iter().map(|child| self.tree_item(child)));
            } else {
                let label = if children.is_some() {
                    "Empty folder"
                } else {
                    "Loading…"
                };
                // A trailing slash cannot collide with an actual file id.
                item = item.child(TreeItem::new(format!("{}/", entry.path), label).disabled(true));
            }
        }
        item
    }

    pub(super) fn expand_ancestors(&mut self, path: &str, cx: &mut Context<'_, Self>) {
        let mut changed = false;
        let mut parent = "";
        for folder in ancestors(path) {
            changed |= self.expanded.insert(folder.to_owned());
            // Follow only children returned by the project catalog. Pending
            // directory loads pick up deeper expanded paths as they complete.
            if self.directories.get(parent).is_some_and(|entries| {
                entries.iter().any(|entry| {
                    entry.path == folder && entry.kind == WorkspaceEntryKind::Directory
                })
            }) {
                self.load_directory(folder.to_owned(), cx);
            }
            parent = folder;
        }
        if changed {
            self.rebuild_tree(cx);
        }
    }

    pub(super) fn reveal_active_file(&mut self, cx: &mut Context<'_, Self>) {
        self.pending_folder = None;
        if let Some(path) = self.active_path.clone() {
            self.expand_ancestors(&path, cx);
            self.sync_tree_selection(cx);
            cx.notify();
        }
    }

    fn collapse_folders(&mut self, cx: &mut Context<'_, Self>) {
        let root = self
            .tree_state
            .read(cx)
            .selected_item()
            .and_then(|item| item.id.split('/').next())
            .map(|name| SharedString::from(name.to_owned()));
        self.pending_folder = None;
        self.expanded.clear();
        self.rebuild_tree(cx);
        self.tree_state.update(cx, |state, cx| {
            if let Some(index) = root.and_then(|id| state.index_of(&id)) {
                state.set_selected_index(Some(index), cx);
                state.scroll_to_item(index, gpui_kit::ScrollStrategy::Nearest);
            }
        });
        cx.notify();
    }

    fn explorer_tools(&self, view: &Entity<Self>, cx: &App) -> impl IntoElement {
        let tools = [
            (
                "workbench-reveal",
                "Reveal active file",
                Glyph::Locate,
                self.active_path.is_some(),
            ),
            (
                "workbench-collapse",
                "Collapse all folders",
                Glyph::ChevronsDownUp,
                !self.expanded.is_empty(),
            ),
            (
                "workbench-refresh",
                "Refresh files and Git status",
                Glyph::RefreshCw,
                self.project.is_some(),
            ),
        ];
        h_flex()
            .flex_none()
            .h(px(34.))
            .gap(px(2.))
            .pl(px(13.))
            .pr(px(7.))
            .bg(cx.theme().title_bar)
            .border_b_1()
            .border_color(cx.theme().border)
            .text_color(cx.theme().muted_foreground)
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_size(px(11.))
                    .font_medium()
                    .child("Explorer"),
            )
            .children(tools.into_iter().map(|(id, label, icon, enabled)| {
                let view = view.clone();
                let button = Button::new(id)
                    .debug_selector(move || id.into())
                    .ghost()
                    .xsmall()
                    .p_0()
                    .size(px(24.))
                    .icon(Icon::new(icon).size(px(14.)))
                    .disabled(!enabled)
                    .accessibility_label(label)
                    .tooltip(label)
                    .on_click(move |_, _, cx| {
                        view.update(cx, |workbench, cx| match icon {
                            Glyph::Locate => workbench.reveal_active_file(cx),
                            Glyph::ChevronsDownUp => workbench.collapse_folders(cx),
                            _ => workbench.refresh_tree(cx),
                        });
                    });
                tabbable_button(button, enabled)
            }))
    }

    fn section_button(
        &self,
        section: WorkbenchSection,
        view: Entity<Self>,
        cx: &App,
    ) -> impl IntoElement {
        let (id, label, count) = match section {
            WorkbenchSection::Files => ("workbench-files", "Files", None),
            WorkbenchSection::Changes => (
                "workbench-changes",
                "Changes",
                self.repository_status
                    .as_ref()
                    .map(|status| status.changes.len()),
            ),
        };
        let selected = self.section == section;
        let name = count.map_or_else(|| label.to_owned(), |n| format!("{label}, {n}"));
        let button = Button::new(id)
            .debug_selector(move || id.into())
            .ghost()
            .xsmall()
            .h(px(32.))
            .px(px(10.))
            .accessibility_label(name)
            .text_color(if selected {
                cx.theme().foreground
            } else {
                cx.theme().muted_foreground
            })
            .child(
                h_flex()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .when(selected, gpui_kit::component::StyledExt::font_semibold)
                    .child(label)
                    .when_some(count, |row, n| {
                        row.child(
                            div()
                                .text_size(px(11.))
                                .px(px(5.))
                                .rounded(px(5.))
                                .bg(cx.theme().foreground.opacity(0.08))
                                .child(n.to_string()),
                        )
                    }),
            )
            .on_click(move |_, window, cx| {
                view.update(cx, |workbench, cx| {
                    workbench.show_section(section, window, cx);
                });
            });
        div()
            .h_full()
            .pt(px(1.))
            .border_b_2()
            .border_color(if selected {
                cx.theme().primary
            } else {
                cx.theme().transparent
            })
            .child(tabbable_button(button, true))
    }

    pub(super) fn render_explorer(
        &self,
        view: Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        v_flex()
            .size_full()
            .min_h_0()
            .when(matches!(self.placement, Placement::Standalone), |panel| {
                panel.child(
                    h_flex()
                        .w_full()
                        .flex_none()
                        .h(px(36.))
                        .pl(px(5.))
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(
                            h_flex()
                                .h_full()
                                .debug_selector(|| "workbench-section-selector".into())
                                .child(self.section_button(
                                    WorkbenchSection::Files,
                                    view.clone(),
                                    cx,
                                ))
                                .child(self.section_button(
                                    WorkbenchSection::Changes,
                                    view.clone(),
                                    cx,
                                )),
                        ),
                )
            })
            .child(if self.section == WorkbenchSection::Files {
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .child(self.explorer_tools(&view, cx))
                    .child(self.render_tree(view, window, cx))
                    .into_any_element()
            } else {
                self.render_changes(&view, cx)
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use magenta_core::RepositoryChange;

    #[test]
    fn renamed_files_mark_both_folders_and_preserve_partial_staging() {
        let staged = Some(RepositoryChangeKind::Renamed);
        let unstaged = Some(RepositoryChangeKind::Modified);
        let badges = TreeStatus::new(&RepositoryStatus {
            branch: None,
            detached: true,
            unborn: false,
            changes: vec![RepositoryChange {
                path: "src/api/server.js".into(),
                original_path: Some("lib/server.js".into()),
                staged,
                unstaged,
            }],
        });
        assert_eq!(badges.files.len(), 1);
        assert_eq!(badges.files["src/api/server.js"], [staged, unstaged]);
        assert_eq!(
            badges.folders,
            HashSet::from(["src".into(), "src/api".into(), "lib".into()])
        );
    }
}
