use gpui_kit::component::{Selectable as _, input::Input, scroll::ScrollableElement as _};
use magenta_core::RepositoryCommitHistory;

use super::*;

impl CommitPanel {
    pub(super) fn browse(
        &self,
        padding: Pixels,
        compact: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let content = match &self.history {
            Load::Pending => {
                notice("commits-loading", "Reading Git history…", false, cx).into_any_element()
            }
            Load::Failed(message) => notice("commits-error", message, true, cx).into_any_element(),
            Load::Ready(history) => self.history_rows(history, padding, compact, cx),
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(
                div()
                    .id("commit-search")
                    .debug_selector(|| "commit-search".into())
                    .key_context("CommitSearch")
                    .flex_none()
                    .px(padding)
                    .pt(padding)
                    .pb(px(9.))
                    .child(
                        Input::new(&self.search)
                            .cleanable(true)
                            .prefix(
                                Icon::new(IconName::Search)
                                    .size(px(16.))
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .aria_label("Search commits by message, author or SHA")
                            .w_full(),
                    ),
            )
            .child(content)
            .when_some(self.history.ready(), |browser, history| {
                browser.child(self.browse_footer(history, padding, cx))
            })
            .into_any_element()
    }

    fn history_rows(
        &self,
        history: &RepositoryCommitHistory,
        padding: Pixels,
        compact: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        if self.results.is_empty() {
            let message = if history.head_oid.is_none() {
                "This checkout has no commits yet."
            } else if history.commits.is_empty() {
                "This file has no commits in the current history."
            } else {
                "No matching commits."
            };
            return notice("commits-empty", message, false, cx).into_any_element();
        }
        v_flex()
            .id("commit-history-results")
            .role(Role::ListBox)
            .aria_label("Recent commits")
            .flex_1()
            .min_h_0()
            .min_w_0()
            .track_scroll(&self.scroll)
            .overflow_y_scroll()
            .px(padding)
            .pb(px(9.))
            .children(self.results.iter().enumerate().map(|(position, &index)| {
                let commit = &history.commits[index];
                let is_head = history.head_oid.as_ref() == Some(&commit.oid);
                self.commit_row(commit, position, is_head, compact, cx)
            }))
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn commit_row(
        &self,
        commit: &RepositoryCommitSummary,
        position: usize,
        is_head: bool,
        compact: bool,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let selected = self.selected == position;
        let authored = date(commit.authored_at);
        let name = author(commit);
        let commit_title = subject(commit);
        let metadata = if compact && !authored.is_empty() {
            format!("{name} · {authored}")
        } else {
            name.to_owned()
        };
        Button::new(("commit-entry", position))
            .debug_selector(move || format!("commit-entry-{position}"))
            .accessibility_label(format!(
                "{commit_title}, {name}, {authored}, {}",
                commit.oid
            ))
            .role(Role::ListBoxOption)
            .selected(selected)
            .ghost()
            .rounded(px(8.))
            .w_full()
            .h(px(52.))
            .flex_none()
            .pr(px(11.))
            .pl(px(8.))
            .py_0()
            .when(selected, |row| row.bg(theme.accent))
            .child(
                h_flex()
                    .size_full()
                    .items_center()
                    .gap(px(10.))
                    .child(timeline_marker(position, self.results.len(), selected, cx))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .truncate()
                                    .font_medium()
                                    .text_size(px(13.))
                                    .text_color(theme.foreground)
                                    .child(commit_title.to_owned()),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(theme.muted_foreground)
                                    .child(metadata),
                            ),
                    )
                    .when(is_head && !compact, |row| {
                        row.child(
                            mono("HEAD", cx)
                                .flex_none()
                                .text_size(px(11.))
                                .text_color(theme.magenta),
                        )
                    })
                    .when(!compact, |row| {
                        row.child(
                            div()
                                .flex_none()
                                .text_size(px(12.))
                                .text_color(theme.muted_foreground)
                                .child(authored),
                        )
                    })
                    .child(
                        mono(short_oid(&commit.oid).to_owned(), cx)
                            .flex_none()
                            .rounded(px(4.))
                            .bg(theme.background.opacity(0.7))
                            .px(px(5.))
                            .py(px(2.))
                            .text_size(px(11.))
                            .text_color(theme.muted_foreground),
                    )
                    .child(
                        Icon::new(IconName::ChevronRight)
                            .size(px(13.))
                            .flex_none()
                            .text_color(theme.muted_foreground),
                    ),
            )
            .on_click(cx.listener(move |main, _, window, cx| {
                main.open_commit_details(position, window, cx);
            }))
    }

    fn browse_footer(
        &self,
        history: &RepositoryCommitHistory,
        padding: Pixels,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let count = history.commits.len();
        let label = match (self.results.len(), count, history.has_more) {
            (matches, _, _) if matches != count => format!("{matches} of {count} recent commits"),
            (_, 1, _) => "1 commit".to_owned(),
            (_, _, true) => format!("{count} most recent commits"),
            _ => format!("{count} commits"),
        };
        h_flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(7.))
            .h(px(39.))
            .px(padding)
            .border_t_1()
            .border_color(theme.border)
            .bg(theme.muted.opacity(0.35))
            .text_size(px(11.))
            .text_color(theme.muted_foreground)
            .child(div().min_w_0().truncate().child(label))
            .when(!self.results.is_empty(), |footer| {
                footer.child(
                    h_flex()
                        .flex_none()
                        .gap(px(11.))
                        .child(hint("↑ ↓", "Move", cx))
                        .child(hint("↵", "Open commit", cx)),
                )
            })
    }
}

fn timeline_marker(position: usize, count: usize, selected: bool, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let stem = |visible| {
        div()
            .flex_1()
            .w(px(1.))
            .when(visible, |stem| stem.bg(theme.border))
    };
    let color = if selected {
        theme.magenta
    } else {
        theme.muted_foreground.opacity(0.68)
    };
    v_flex()
        .w(px(20.))
        .h_full()
        .flex_none()
        .items_center()
        .child(stem(position > 0))
        .child(
            div()
                .size(px(8.))
                .flex_none()
                .rounded_full()
                .border_1()
                .border_color(color)
                .bg(color.opacity(if selected { 0.8 } else { 0.13 })),
        )
        .child(stem(position + 1 < count))
}

fn hint(key: &'static str, label: &'static str, cx: &App) -> impl IntoElement {
    h_flex()
        .items_center()
        .gap(px(5.))
        .child(
            div()
                .rounded(px(4.))
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .px(px(4.))
                .py(px(1.))
                .child(key),
        )
        .child(label)
}
