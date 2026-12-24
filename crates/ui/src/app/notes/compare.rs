use gpui_kit::component::{
    Disableable as _,
    diff::{Diff, DiffFile, DiffHunkSeparator, DiffState},
};

use super::{
    render::{button, footer},
    *,
};
use crate::components::tabbable_button;

const MAX_DIFF_BYTES: usize = 512 * 1024;
const MAX_DIFF_LINES: usize = 8_000;
const MAX_DIFF_CELLS: usize = 1_000_000;
const TOO_LARGE: &str = "These revisions are too large to compare line by line.";
const UNCHANGED: &str = "No changes to the Markdown body.";
const DIFF_FAILED: &str = "Could not display the Markdown changes.";

pub(super) struct Comparison {
    pub(super) note: usize,
    earlier: usize,
    diff: MarkdownChanges,
}

enum MarkdownChanges {
    Loading,
    Unchanged,
    Ready(Entity<DiffState>),
    Unavailable(&'static str),
}

impl NotesPanel {
    pub(super) fn compare(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Screen::Edit(editor) = &self.screen else {
            return;
        };
        if self.task.is_some() || editor.note != Some(index) || editor.dirty(cx) {
            return;
        }
        if let Some(earlier) = self.notes[index].revisions.len().checked_sub(2) {
            self.show_comparison(index, earlier, window, cx);
            self.focus.focus(window, cx);
        }
    }

    fn step_revision(&mut self, offset: isize, window: &Window, cx: &mut Context<'_, Self>) {
        let Screen::Compare(comparison) = &self.screen else {
            return;
        };
        if self.task.is_some() {
            return;
        }
        let earlier = comparison
            .earlier
            .saturating_add_signed(offset)
            .min(self.notes[comparison.note].revisions.len() - 2);
        if earlier != comparison.earlier {
            self.show_comparison(comparison.note, earlier, window, cx);
        }
    }

    fn show_comparison(
        &mut self,
        note: usize,
        earlier: usize,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.clear_feedback();
        let revisions = &self.notes[note].revisions;
        let old = &revisions[earlier].markdown;
        let new = &revisions.last().unwrap().markdown;
        let diff = if old == new {
            MarkdownChanges::Unchanged
        } else if old.len().saturating_add(new.len()) > MAX_DIFF_BYTES {
            MarkdownChanges::Unavailable(TOO_LARGE)
        } else {
            let (old, new) = (old.clone(), new.clone());
            self.task = Some(cx.spawn_in(window, async move |panel, window| {
                let result = window
                    .background_executor()
                    .spawn(async move { line_diff(&old, &new) })
                    .await;
                _ = panel.update_in(window, |panel, _, cx| {
                    panel.task = None;
                    if let Screen::Compare(comparison) = &mut panel.screen {
                        comparison.diff = match result {
                            Ok(file) => MarkdownChanges::Ready(
                                cx.new(|cx| DiffState::new([file], cx).with_inline_unit(None)),
                            ),
                            Err(error) => MarkdownChanges::Unavailable(error),
                        };
                    }
                    cx.notify();
                });
            }));
            MarkdownChanges::Loading
        };
        self.screen = Screen::Compare(Comparison {
            note,
            earlier,
            diff,
        });
        cx.notify();
    }

    pub(super) fn comparison(
        &self,
        comparison: &Comparison,
        compact: bool,
        busy: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let note = comparison.note;
        let earlier = comparison.earlier;
        let revisions = &self.notes[note].revisions;
        let current = revisions.len() - 1;
        let (old_title, new_title) = (&revisions[earlier].title, &revisions[current].title);
        let renamed = old_title != new_title;
        let theme = cx.theme();
        let (removed, added) = match &comparison.diff {
            MarkdownChanges::Ready(diff) => {
                let file = &diff.read(cx).files()[0];
                (Some(file.deletions()), Some(file.additions()))
            }
            _ => (None, None),
        };
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_none()
                    .when(compact, gpui_kit::Styled::flex_col)
                    .gap(px(8.))
                    .px(px(16.))
                    .pt(px(14.))
                    .child(revision_header(
                        format!("Earlier · revision {}", earlier + 1),
                        old_title,
                        renamed,
                        removed.map(|count| format!("−{count}")),
                        theme.danger,
                        cx,
                    ))
                    .child(revision_header(
                        format!("Current · revision {}", current + 1),
                        new_title,
                        renamed,
                        added.map(|count| format!("+{count}")),
                        theme.success,
                        cx,
                    )),
            )
            .child(comparison.diff.render(cx))
            .child(
                footer(cx)
                    .justify_between()
                    .child(
                        h_flex()
                            .gap(px(6.))
                            .child(revision_step(
                                "note-older-revision",
                                "Older",
                                -1,
                                busy || earlier == 0,
                                cx,
                            ))
                            .child(revision_step(
                                "note-newer-revision",
                                "Newer",
                                1,
                                busy || earlier + 1 >= current,
                                cx,
                            )),
                    )
                    .child(tabbable_button(
                        button("note-restore", "Restore earlier revision")
                            .primary()
                            .disabled(busy)
                            .on_click(cx.listener(move |panel, _, window, cx| {
                                panel.restore(note, earlier, window, cx);
                            })),
                        !busy,
                    )),
            )
    }
}

impl MarkdownChanges {
    fn render(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        let content = match self {
            Self::Ready(diff) => Diff::new(diff)
                .header_visible(false)
                .hunk_separator(DiffHunkSeparator::Simple)
                .syntax_highlight(false)
                .soft_wrap(true)
                // Keep the grid inset while the rounded wrapper draws the frame.
                .border_0()
                .p(px(1.))
                .bg(theme.transparent)
                .size_full()
                .into_any_element(),
            Self::Unchanged => diff_notice("note-diff-unchanged", UNCHANGED, cx).into_any_element(),
            Self::Unavailable(error) => {
                diff_notice("note-diff-unavailable", error, cx).into_any_element()
            }
            Self::Loading => {
                diff_notice("note-diff-loading", "Comparing Markdown…", cx).into_any_element()
            }
        };
        div()
            .id("note-revision-diff")
            .debug_selector(|| "note-revision-diff".into())
            .flex_1()
            .min_h_0()
            .mx(px(16.))
            .my(px(12.))
            .rounded(px(8.))
            .overflow_hidden()
            .border_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(content)
    }
}

fn revision_header(
    version: String,
    title: &str,
    renamed: bool,
    count: Option<String>,
    change_color: gpui_kit::Hsla,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .flex_1()
        .min_w_0()
        .px(px(12.))
        .py(px(9.))
        .gap(px(3.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .child(
            h_flex()
                .gap(px(8.))
                .justify_between()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(version)
                .when_some(count, |row, count| {
                    row.child(div().font_medium().text_color(change_color).child(count))
                }),
        )
        .child(
            div()
                .min_w_0()
                .text_size(px(14.))
                .font_semibold()
                .when(renamed, |title| title.text_color(change_color))
                .child(title.to_owned()),
        )
}

fn diff_notice(id: &'static str, message: &'static str, cx: &App) -> impl IntoElement {
    v_flex()
        .id(id)
        .debug_selector(move || id.into())
        .size_full()
        .items_center()
        .justify_center()
        .p(px(12.))
        .text_center()
        .text_size(px(13.))
        .text_color(cx.theme().muted_foreground)
        .child(message)
}

fn revision_step(
    id: &'static str,
    label: &'static str,
    offset: isize,
    disabled: bool,
    cx: &Context<'_, NotesPanel>,
) -> impl IntoElement {
    tabbable_button(
        button(id, label)
            .outline()
            .disabled(disabled)
            .on_click(cx.listener(move |panel, _, window, cx| {
                panel.step_revision(offset, window, cx);
            })),
        !disabled,
    )
}

fn line_diff(old: &str, new: &str) -> Result<DiffFile, &'static str> {
    let old: Vec<_> = old.split_inclusive('\n').take(MAX_DIFF_LINES + 1).collect();
    let new: Vec<_> = new.split_inclusive('\n').take(MAX_DIFF_LINES + 1).collect();
    if old.len() + new.len() > MAX_DIFF_LINES {
        return Err(TOO_LARGE);
    }

    // Keep unchanged ends out of the quadratic step, even when the note is long.
    let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let mut patch = format!(
        "--- a/Note.md\n+++ b/Note.md\n@@ -{},{} +{},{} @@\n",
        usize::from(!old.is_empty()),
        old.len(),
        usize::from(!new.is_empty()),
        new.len()
    );
    for line in &old[..prefix] {
        patch_line(&mut patch, ' ', line);
    }
    changed_lines(
        &old[prefix..old.len() - suffix],
        &new[prefix..new.len() - suffix],
        &mut patch,
    )?;
    for line in &old[old.len() - suffix..] {
        patch_line(&mut patch, ' ', line);
    }

    DiffFile::parse(&patch)
        .map_err(|_| DIFF_FAILED)?
        .into_iter()
        .next()
        .map(|file| file.with_language("text"))
        .ok_or(DIFF_FAILED)
}

fn changed_lines(old: &[&str], new: &[&str], patch: &mut String) -> Result<(), &'static str> {
    let width = new.len() + 1;
    let cells = (old.len() + 1) * width;
    if cells > MAX_DIFF_CELLS {
        return Err(TOO_LARGE);
    }
    // Compare line IDs inside the longest common subsequence grid so that
    // long lines don't multiply the cost of each comparison.
    let mut ids = HashMap::new();
    let lines: Vec<_> = old
        .iter()
        .chain(new)
        .map(|line| {
            let next = ids.len();
            *ids.entry(*line).or_insert(next)
        })
        .collect();
    let (original, modified) = lines.split_at(old.len());
    let mut common = vec![0_u16; cells];
    for (i, a) in original.iter().enumerate().rev() {
        for (j, b) in modified.iter().enumerate().rev() {
            let at = i * width + j;
            common[at] = if a == b {
                1 + common[at + width + 1]
            } else {
                common[at + width].max(common[at + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < old.len() && j < new.len() {
        let at = i * width + j;
        if original[i] == modified[j] {
            patch_line(patch, ' ', old[i]);
            i += 1;
            j += 1;
        } else if common[at + width] >= common[at + 1] {
            patch_line(patch, '-', old[i]);
            i += 1;
        } else {
            patch_line(patch, '+', new[j]);
            j += 1;
        }
    }
    for line in &old[i..] {
        patch_line(patch, '-', line);
    }
    for line in &new[j..] {
        patch_line(patch, '+', line);
    }
    Ok(())
}

fn patch_line(patch: &mut String, marker: char, line: &str) {
    patch.push(marker);
    patch.push_str(line);
    if !line.ends_with('\n') {
        patch.push_str("\n\\ No newline at end of file\n");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_line_diff_aligns_insertions_and_preserves_newline_changes() {
        let old = "# Café\r\n--- context\r\nretire this\r\ntail";
        let new = "# Café\r\n+++ outline\r\n--- context\r\ntail\r\n";
        let file = line_diff(old, new).unwrap();
        assert_eq!((file.deletions(), file.additions()), (2, 2));
        let insertion = line_diff("", new).unwrap();
        assert_eq!((insertion.deletions(), insertion.additions()), (0, 4));
        let deletion = line_diff(old, "").unwrap();
        assert_eq!((deletion.deletions(), deletion.additions()), (4, 0));
    }

    #[test]
    fn note_line_diff_bounds_the_grid_after_removing_unchanged_ends() {
        let before = "context\n".repeat(1_100);
        let after = "tail\n".repeat(1_100);
        let old = format!("{before}before\n{after}");
        let new = format!("{before}after\n{after}");
        let file = line_diff(&old, &new).unwrap();
        assert_eq!((file.deletions(), file.additions()), (1, 1));

        let old = "old\n".repeat(1_100);
        let new = "new\n".repeat(1_100);
        assert!(matches!(line_diff(&old, &new), Err(TOO_LARGE)));
        assert!(matches!(
            line_diff(&"\n".repeat(MAX_DIFF_LINES + 1), ""),
            Err(TOO_LARGE)
        ));
    }
}
