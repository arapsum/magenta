use super::*;
use gpui_kit::Focusable as _;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use magenta_core::RepositoryChangeKind;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(in crate::components::agent_workbench) enum ChangeFilter {
    #[default]
    All,
    Area(RepositoryDiffArea),
    Kind(RepositoryChangeKind),
}

impl ChangeFilter {
    const BRANCH: [Self; 5] = [
        Self::All,
        Self::Kind(RepositoryChangeKind::Added),
        Self::Kind(RepositoryChangeKind::Modified),
        Self::Kind(RepositoryChangeKind::Deleted),
        Self::Kind(RepositoryChangeKind::Renamed),
    ];
    const WORKTREE: [Self; 9] = [
        Self::All,
        Self::Area(RepositoryDiffArea::Staged),
        Self::Area(RepositoryDiffArea::Unstaged),
        Self::Kind(RepositoryChangeKind::Added),
        Self::Kind(RepositoryChangeKind::Modified),
        Self::Kind(RepositoryChangeKind::Deleted),
        Self::Kind(RepositoryChangeKind::Renamed),
        Self::Kind(RepositoryChangeKind::Untracked),
        Self::Kind(RepositoryChangeKind::Conflicted),
    ];

    const fn label(self) -> &'static str {
        match self {
            Self::All => "All statuses",
            Self::Area(RepositoryDiffArea::Staged) => "Staged",
            Self::Area(RepositoryDiffArea::Unstaged) => "Unstaged",
            Self::Kind(kind) => kind_label(kind),
        }
    }

    pub(super) fn matches(
        self,
        area: Option<RepositoryDiffArea>,
        kind: RepositoryChangeKind,
    ) -> bool {
        match self {
            Self::All => true,
            Self::Area(filter) => area == Some(filter),
            Self::Kind(filter) => kind == filter,
        }
    }
}

pub(super) fn path_matches(path: &str, original_path: Option<&str>, query: &str) -> bool {
    query.is_empty()
        || path.to_lowercase().contains(query)
        || original_path.is_some_and(|original| original.to_lowercase().contains(query))
}

pub(in crate::components::agent_workbench) const fn kind_label(
    kind: RepositoryChangeKind,
) -> &'static str {
    match kind {
        RepositoryChangeKind::Added => "Added",
        RepositoryChangeKind::Modified => "Modified",
        RepositoryChangeKind::Deleted => "Deleted",
        RepositoryChangeKind::Renamed => "Renamed",
        RepositoryChangeKind::Untracked => "Untracked",
        RepositoryChangeKind::Conflicted => "Conflicted",
    }
}

pub(in crate::components::agent_workbench) fn status_marker(
    kind: RepositoryChangeKind,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let (symbol, color) = match kind {
        RepositoryChangeKind::Added => ("A", theme.success),
        RepositoryChangeKind::Modified => ("M", theme.warning),
        RepositoryChangeKind::Deleted => ("D", theme.danger),
        RepositoryChangeKind::Renamed => ("R", theme.primary),
        RepositoryChangeKind::Untracked => ("?", theme.muted_foreground),
        RepositoryChangeKind::Conflicted => ("!", theme.danger),
    };
    div()
        .flex_none()
        .w(px(16.))
        .h(px(16.))
        .rounded(px(4.))
        .bg(color.opacity(0.12))
        .text_center()
        .text_size(px(10.))
        .font_semibold()
        .text_color(color)
        .child(symbol)
}

impl AgentWorkbench {
    pub(super) fn change_query(&self, cx: &App) -> String {
        self.change_path_input
            .read(cx)
            .value()
            .trim()
            .to_lowercase()
    }

    pub(super) fn render_change_filters(
        &self,
        view: Entity<Self>,
        count: usize,
        total: usize,
        cx: &App,
    ) -> impl IntoElement {
        let branch = self.changes_view == ChangesView::Branch;
        let (selection, options) = if branch {
            (self.branch_filter, ChangeFilter::BRANCH.as_slice())
        } else {
            (self.worktree_filter, ChangeFilter::WORKTREE.as_slice())
        };
        let has_filters = selection != ChangeFilter::All
            || !self.change_path_input.read(cx).value().trim().is_empty();
        let clear = view.clone();

        v_flex()
            .flex_none()
            .gap(px(5.))
            .child(
                div().debug_selector(|| "changes-path-filter".into()).child(
                    Input::new(&self.change_path_input)
                        .small()
                        .aria_label("Filter changed files by path")
                        .prefix(
                            Icon::new(IconName::Search)
                                .xsmall()
                                .text_color(cx.theme().muted_foreground),
                        ),
                ),
            )
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        Button::new("changes-status-filter")
                            .track_focus(&self.change_status_focus)
                            .debug_selector(|| "changes-status-filter".into())
                            .ghost()
                            .xsmall()
                            .compact()
                            .label(selection.label())
                            .accessibility_label(format!("Filter by status, {}", selection.label()))
                            .dropdown_caret(true)
                            .dropdown_menu(move |mut menu, _, _| {
                                for &filter in options {
                                    let view = view.clone();
                                    menu = menu.item(
                                        PopupMenuItem::new(filter.label())
                                            .checked(filter == selection)
                                            .on_click(move |_, _, cx| {
                                                view.update(cx, |workbench, cx| {
                                                    if branch {
                                                        workbench.branch_filter = filter;
                                                    } else {
                                                        workbench.worktree_filter = filter;
                                                    }
                                                    cx.notify();
                                                });
                                            }),
                                    );
                                }
                                menu
                            }),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(10.))
                            .text_right()
                            .text_color(cx.theme().muted_foreground)
                            .whitespace_nowrap()
                            .child(match (count, total) {
                                (1, 1) => "1 file".into(),
                                (count, total) if count == total => format!("{total} files"),
                                _ => format!("{count} of {total}"),
                            }),
                    )
                    .when(has_filters, |row| {
                        row.child(Self::clear_change_filters_button(clear, branch))
                    }),
            )
    }

    fn clear_change_filters_button(view: Entity<Self>, branch: bool) -> impl IntoElement {
        Button::new("clear-change-filters")
            .debug_selector(|| "clear-change-filters".into())
            .ghost()
            .xsmall()
            .compact()
            .icon(IconName::Close)
            .accessibility_label("Clear change filters")
            .tooltip("Clear change filters")
            .on_click(move |_, window, cx| {
                view.update(cx, |workbench, cx| {
                    if branch {
                        workbench.branch_filter = ChangeFilter::All;
                    } else {
                        workbench.worktree_filter = ChangeFilter::All;
                    }
                    workbench.change_path_input.update(cx, |input, cx| {
                        input.set_value("", window, cx);
                        input.focus_handle(cx).focus(window, cx);
                    });
                    cx.notify();
                });
            })
            .map(|button| tabbable_button(button, true))
    }
}
