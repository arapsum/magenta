use super::{render::button, *};
use crate::components::{MessageMarkdown, tabbable_button};
use gpui_kit::{assets::IconName as Glyph, component::Disableable as _};

pub(super) struct NotePreview {
    title: SharedString,
    body: Option<MessageMarkdown>,
}

impl NotePreview {
    fn new(value: NoteRevision, cx: &mut App) -> Self {
        Self {
            title: if value.title.is_empty() {
                "Untitled note".into()
            } else {
                value.title.into()
            },
            body: (!value.markdown.trim().is_empty())
                .then(|| MessageMarkdown::new(&value.markdown, cx)),
        }
    }

    pub(super) fn render(&self, cx: &App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .id("note-preview-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .id("note-preview-content")
                    .debug_selector(|| "note-preview-content".into())
                    .w_full()
                    .max_w(px(656.))
                    .mx_auto()
                    .px(px(20.))
                    .py(px(20.))
                    .gap(px(16.))
                    .child(
                        div()
                            .pb(px(12.))
                            .border_b_1()
                            .border_color(theme.border)
                            .font_semibold()
                            .text_size(px(26.))
                            .line_height(px(33.))
                            .child(self.title.clone()),
                    )
                    .child(self.body.as_ref().map_or_else(
                        || {
                            div()
                                .text_color(theme.muted_foreground)
                                .child("No Markdown to preview yet.")
                                .into_any_element()
                        },
                        |body| body.render(cx).into_any_element(),
                    )),
            )
    }
}

impl NotesPanel {
    pub(super) fn set_preview(
        &mut self,
        show: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Screen::Edit(editor) = &mut self.screen else {
            return;
        };
        if self.task.is_some() || show == editor.preview.is_some() {
            return;
        }
        editor.preview = show.then(|| NotePreview::new(editor.value(cx), cx));
        if show {
            editor.preview_focus.focus(window, cx);
        } else {
            editor.body.focus_handle(cx).focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn editor_modes(
        editor: &Editor,
        busy: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let previewing = editor.preview.is_some();
        let theme = cx.theme();
        h_flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(16.))
            .py(px(8.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(2.))
                    .p(px(2.))
                    .rounded(px(7.))
                    .bg(theme.muted)
                    .children(
                        [
                            ("note-edit-mode", "Edit", Glyph::Pencil, false),
                            ("note-preview-mode", "Preview", Glyph::Eye, true),
                        ]
                        .into_iter()
                        .map(|(id, label, icon, show)| {
                            tabbable_button(
                                button(id, label)
                                    .ghost()
                                    .icon(icon)
                                    .selected(previewing == show)
                                    .toggled(previewing == show)
                                    .disabled(busy)
                                    .on_click(cx.listener(move |panel, _, window, cx| {
                                        panel.set_preview(show, window, cx);
                                    })),
                                !busy,
                            )
                            .with_focus(show.then_some(&editor.preview_focus))
                        }),
                    ),
            )
            .when(previewing && editor.dirty(cx), |row| {
                row.child(
                    div()
                        .text_size(px(12.))
                        .text_right()
                        .text_color(theme.muted_foreground)
                        .child("Unsaved changes"),
                )
            })
    }
}
