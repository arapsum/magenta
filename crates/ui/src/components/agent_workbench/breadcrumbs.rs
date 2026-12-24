use super::header::PaneWidth;
use super::*;
use crate::components::visual::tabbable_button;

/// Keep the extension and the beginning of the filename in small panes.
/// The tooltip and reveal action always use the complete project-relative path.
fn abbreviate(name: &str, max: usize) -> String {
    let count = name.chars().count();
    if count <= max {
        return name.to_owned();
    }
    let tail = (max / 2).min(10);
    name.chars()
        .take(max - tail - 1)
        .chain(['…'])
        .chain(name.chars().skip(count - tail))
        .collect()
}

impl AgentWorkbench {
    fn reveal_path(
        &mut self,
        path: &str,
        folder: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.show_section(WorkbenchSection::Files, window, cx);
        if folder {
            self.pending_folder = Some(path.to_owned().into());
            self.expand_ancestors(&format!("{path}/"), cx);
            self.tree_state.update(cx, |tree, cx| {
                if let Some(index) = self
                    .pending_folder
                    .as_ref()
                    .and_then(|id| tree.index_of(id))
                {
                    tree.set_selected_index(Some(index), cx);
                    tree.scroll_to_item(index, gpui_kit::ScrollStrategy::Nearest);
                    self.pending_folder = None;
                }
            });
        } else {
            self.reveal_active_file(cx);
        }
        self.files_focus.focus(window, cx);
    }

    pub(super) fn breadcrumbs(
        &self,
        view: &Entity<Self>,
        path: &str,
        review: bool,
        cx: &App,
    ) -> impl IntoElement {
        let (max_folders, limit) = match (self.editor_width, review) {
            (PaneWidth::Tiny, _) => (0, 13),
            (PaneWidth::Narrow, true) => (0, 16),
            (PaneWidth::Narrow, false) => (1, 19),
            (PaneWidth::Regular, true) => (1, 20),
            (PaneWidth::Regular, false) | (PaneWidth::Wide, true) => (2, 26),
            (PaneWidth::Wide, false) => (3, 34),
        };
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
        let filename = abbreviate(name, limit);
        let mut remaining = (limit + 12_usize).saturating_sub(filename.chars().count());
        let mut folders = Vec::new();
        let mut current = parent;
        while !current.is_empty() && folders.len() < max_folders && remaining >= 7 {
            let (prev, part) = current.rsplit_once('/').unwrap_or(("", current));
            let label = abbreviate(part, (remaining - 3).min(16));
            remaining = remaining.saturating_sub(label.chars().count() + 3);
            folders.push((label, current));
            current = prev;
        }
        if !current.is_empty() && max_folders > 0 && remaining >= 4 {
            folders.push(("…".to_owned(), current));
        }
        h_flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .children(folders.into_iter().rev().map(|(label, folder)| {
                h_flex()
                    .min_w_0()
                    .flex_shrink_1()
                    .overflow_hidden()
                    .child(Self::path_button(label, folder, true, view, cx))
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .size(px(11.))
                            .text_color(cx.theme().muted_foreground),
                    )
            }))
            .child(Self::path_button(filename, path, false, view, cx))
    }

    fn path_button(
        label: String,
        path: &str,
        folder: bool,
        view: &Entity<Self>,
        cx: &App,
    ) -> impl IntoElement {
        let id = format!("workbench-path-{path}");
        let target = path.to_owned();
        let view = view.clone();
        let button = Button::new(id.clone())
            .debug_selector(move || id)
            .ghost()
            .xsmall()
            .h(px(24.))
            .px(px(4.))
            .min_w_0()
            .when(!folder, gpui_kit::Styled::flex_none)
            .text_color(if folder {
                cx.theme().muted_foreground
            } else {
                cx.theme().foreground
            })
            .accessibility_label(format!("Reveal {path} in Files"))
            .tooltip(format!("{path} · Reveal in Files"))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .when(!folder, gpui_kit::component::StyledExt::font_semibold)
                    .child(label),
            )
            .on_click(move |_, window, cx| {
                view.update(cx, |workbench, cx| {
                    workbench.reveal_path(&target, folder, window, cx);
                });
            });
        tabbable_button(button, true)
    }
}

#[cfg(test)]
mod tests {
    use super::abbreviate;

    #[test]
    fn shortening_a_unicode_name_keeps_the_extension() {
        assert_eq!(abbreviate("app.js", 13), "app.js");
        let short = abbreviate("écran-🖥-configuration.test.tsx", 14);
        assert!(short.starts_with("écran-…"));
        assert_eq!(short, "écran-…est.tsx");
        assert_eq!(short.chars().count(), 14);
    }
}
