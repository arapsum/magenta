use gpui_kit::{
    ClipboardItem,
    component::{Selectable as _, scroll::ScrollableElement as _},
};
use magenta_core::{RepositoryBranchFile, RepositoryChangeKind};

use super::super::{CommitDetails, FileDiff};
use super::*;

impl CommitDetails {
    pub(super) fn render(&self, padding: Pixels, cx: &Context<'_, MainView>) -> AnyElement {
        if let Some(diff) = &self.diff {
            return diff.render(&self.commit, padding, cx);
        }
        let theme = cx.theme();
        let changes = self.changes.ready();
        v_flex()
            .id("commit-details")
            .debug_selector(|| "commit-details".into())
            .key_context("CommitFileList")
            .track_focus(&self.focus)
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .p(padding)
            .child(self.commit_summary(cx))
            .child(
                h_flex()
                    .flex_none()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.))
                    .h(px(43.))
                    .child(div().flex_none().font_semibold().child("Changed files"))
                    .when_some(changes, |row, changes| {
                        row.child(
                            div()
                                .flex_none()
                                .text_size(px(12.))
                                .text_color(theme.muted_foreground)
                                .child(changes.files.len().to_string()),
                        )
                        .child(div().flex_1())
                        .child(
                            div()
                                .id("commit-first-parent")
                                .debug_selector(|| "commit-first-parent".into())
                                .truncate()
                                .text_size(px(12.))
                                .text_color(theme.muted_foreground)
                                .child(changes.parent_oid.as_deref().map_or_else(
                                    || "Initial commit".to_owned(),
                                    |oid| format!("First parent {}", short_oid(oid)),
                                )),
                        )
                    }),
            )
            .map(|list| match &self.changes {
                Load::Pending => list.child(notice(
                    "commit-files-loading",
                    "Reading changed files…",
                    false,
                    cx,
                )),
                Load::Failed(message) => {
                    list.child(notice("commit-files-error", message, true, cx))
                }
                Load::Ready(changes) if changes.files.is_empty() => list.child(notice(
                    "commit-files-empty",
                    "This commit changed no files.",
                    false,
                    cx,
                )),
                Load::Ready(changes) => list.children(
                    changes
                        .files
                        .iter()
                        .enumerate()
                        .map(|(index, file)| file_row(file, index, self.selected == index, cx)),
                ),
            })
            .vertical_scrollbar(&self.scroll)
            .into_any_element()
    }

    fn commit_summary(&self, cx: &Context<'_, MainView>) -> impl IntoElement {
        let theme = cx.theme();
        let oid = self.commit.oid.clone();
        let message = self
            .commit
            .message
            .split_once("\n\n")
            .map(|(_, body)| body.trim())
            .filter(|body| !body.is_empty());
        let authored = date(self.commit.authored_at);
        let author = author(&self.commit);
        v_flex()
            .flex_none()
            .min_w_0()
            .p(px(14.))
            .gap(px(8.))
            .rounded(px(9.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.background.opacity(0.65))
            .child(
                div()
                    .text_size(px(18.))
                    .font_semibold()
                    .child(subject(&self.commit).to_owned()),
            )
            .child(
                h_flex()
                    .min_w_0()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(div().truncate().child(author.to_owned()))
                    .when(!authored.is_empty(), |row| {
                        row.child(div().flex_none().child("·"))
                            .child(div().flex_none().child(authored))
                    }),
            )
            .when_some(message, |summary, message| {
                summary.child(
                    div()
                        .text_color(theme.secondary_foreground)
                        .child(message.to_owned()),
                )
            })
            .child(
                h_flex()
                    .min_w_0()
                    .gap(px(7.))
                    .child(
                        mono(oid.clone(), cx)
                            .truncate()
                            .text_color(theme.muted_foreground),
                    )
                    .child(tabbable_button(
                        icon_button("copy-commit-sha", "Copy commit SHA", IconName::Copy, cx)
                            .on_click(move |_, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(oid.clone()));
                            }),
                        true,
                    )),
            )
    }
}

impl FileDiff {
    fn render(
        &self,
        commit: &RepositoryCommitSummary,
        padding: Pixels,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let theme = cx.theme();
        v_flex()
            .id("commit-file-diff")
            .debug_selector(|| "commit-file-diff".into())
            .flex_1()
            .min_h_0()
            .min_w_0()
            .p(padding)
            .child(
                v_flex()
                    .flex_none()
                    .min_w_0()
                    .gap(px(8.))
                    .pb(px(12.))
                    .child(
                        h_flex()
                            .min_w_0()
                            .gap(px(8.))
                            .child(change_badge(self.file.kind, cx))
                            .child(file_path(&self.file, cx)),
                    )
                    .child(
                        h_flex()
                            .min_w_0()
                            .gap(px(8.))
                            .justify_between()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(
                                h_flex()
                                    .min_w_0()
                                    .gap(px(6.))
                                    .child(mono(short_oid(&commit.oid).to_owned(), cx).flex_none())
                                    .child(
                                        div()
                                            .min_w_0()
                                            .truncate()
                                            .child(subject(commit).to_owned()),
                                    ),
                            )
                            .child(div().flex_none().child("Read-only")),
                    ),
            )
            .child(
                v_flex()
                    .id("commit-patch")
                    .debug_selector(|| "commit-patch".into())
                    .aria_label("Read-only committed diff")
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .rounded(px(8.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background)
                    .child(match &self.preview {
                        Load::Pending => {
                            notice("commit-diff-loading", "Reading committed diff…", false, cx)
                                .into_any_element()
                        }
                        Load::Failed(message) => {
                            notice("commit-diff-error", message, true, cx).into_any_element()
                        }
                        Load::Ready(preview) => preview.render(cx),
                    }),
            )
            .into_any_element()
    }
}

fn file_row(
    file: &RepositoryBranchFile,
    index: usize,
    selected: bool,
    cx: &Context<'_, MainView>,
) -> impl IntoElement {
    let theme = cx.theme();
    let (_, description, _) = change_style(file.kind, cx);
    Button::new(("commit-file", index))
        .debug_selector(move || format!("commit-file-{index}"))
        .accessibility_label(format!("{description} {}", display_path(&file.path)))
        .tooltip(display_path(&file.path))
        .selected(selected)
        .ghost()
        .w_full()
        .h(px(if file.original_path.is_some() {
            48.
        } else {
            37.
        }))
        .flex_none()
        .px(px(8.))
        .rounded(px(7.))
        .when(selected, |row| row.bg(theme.accent))
        .child(
            h_flex()
                .w_full()
                .gap(px(9.))
                .child(change_badge(file.kind, cx))
                .child(file_path(file, cx))
                .child(
                    Icon::new(IconName::ChevronRight)
                        .size(px(14.))
                        .flex_none()
                        .text_color(theme.muted_foreground),
                ),
        )
        .on_click(cx.listener(move |main, _, window, cx| {
            main.open_commit_file(index, window, cx);
        }))
        .map(|button| tabbable_button(button, selected))
}

fn file_path(file: &RepositoryBranchFile, cx: &App) -> impl IntoElement {
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(2.))
        .child(
            mono(display_path(&file.path), cx)
                .truncate()
                .text_color(cx.theme().foreground),
        )
        .when_some(file.original_path.as_deref(), |path, original| {
            path.child(
                mono(format!("from {}", display_path(original)), cx)
                    .truncate()
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground),
            )
        })
}

fn change_badge(kind: RepositoryChangeKind, cx: &App) -> impl IntoElement {
    let (letter, _, color) = change_style(kind, cx);
    h_flex()
        .size(px(21.))
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .bg(color.opacity(0.13))
        .text_color(color)
        .font_family(cx.theme().mono_font_family.clone())
        .text_size(px(11.))
        .font_medium()
        .child(letter)
}

fn change_style(
    kind: RepositoryChangeKind,
    cx: &App,
) -> (&'static str, &'static str, gpui_kit::Hsla) {
    let theme = cx.theme();
    match kind {
        RepositoryChangeKind::Added | RepositoryChangeKind::Untracked => {
            ("A", "Added", theme.success)
        }
        RepositoryChangeKind::Modified => ("M", "Modified", theme.warning),
        RepositoryChangeKind::Deleted => ("D", "Deleted", theme.danger),
        RepositoryChangeKind::Renamed => ("R", "Renamed", theme.primary),
        RepositoryChangeKind::Conflicted => ("U", "Conflicted", theme.danger),
    }
}
