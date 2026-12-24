use gpui_kit::{
    AnyElement, App, AppContext as _, Context, Entity, Focusable as _, Window,
    component::{
        ActiveTheme as _,
        diff::{Diff, DiffFile, DiffState},
        input::{Editor, EditorState},
    },
    prelude::*,
};
use magenta_core::RepositoryBranchDiff;

use super::render::notice;

pub(in crate::app) enum PatchPreview {
    Unified(Entity<DiffState>),
    Raw(Entity<EditorState>),
    Notice(&'static str),
}

impl PatchPreview {
    pub(in crate::app) fn new<V: 'static>(
        patch: RepositoryBranchDiff,
        window: &mut Window,
        cx: &mut Context<'_, V>,
    ) -> Self {
        let text = match patch {
            RepositoryBranchDiff::Binary => return Self::Notice("This file has binary changes."),
            RepositoryBranchDiff::Oversized => {
                return Self::Notice("This diff exceeds the 1 MiB preview limit.");
            }
            RepositoryBranchDiff::Text(text) if text.is_empty() => {
                return Self::Notice("This file has no textual changes.");
            }
            RepositoryBranchDiff::Text(text) => text,
        };
        if text.lines().any(|line| line.starts_with("@@ "))
            && let Ok(files) = DiffFile::parse(&text)
            && files.len() == 1
        {
            let state = cx.new(|cx| DiffState::new(files, cx));
            state.read(cx).focus_handle(cx).focus(window, cx);
            return Self::Unified(state);
        }
        // Raw mode preserves metadata-only changes and patches with two
        // sections for the same path, as in a file type change.
        let editor = cx.new(|cx| {
            let mut editor = EditorState::new(window, cx)
                .language("diff")
                .soft_wrap(true);
            editor.set_readonly(true, cx);
            editor.set_value(text, window, cx);
            editor
        });
        editor.read(cx).focus_handle(cx).focus(window, cx);
        Self::Raw(editor)
    }

    pub(in crate::app) fn render(&self, cx: &App) -> AnyElement {
        match self {
            Self::Unified(state) => Diff::new(state)
                .header_visible(false)
                .soft_wrap(true)
                .syntax_highlight(false)
                .size_full()
                .into_any_element(),
            Self::Raw(editor) => Editor::new(editor)
                .readonly(true)
                .bordered(false)
                .size_full()
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(cx.theme().mono_font_size)
                .aria_label("Read-only committed diff")
                .into_any_element(),
            Self::Notice(message) => {
                notice("commit-diff-unavailable", message, false, cx).into_any_element()
            }
        }
    }
}
