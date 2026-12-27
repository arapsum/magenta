use super::{render::button, *};
use crate::components::{MessageMarkdown, tabbable_button, visual};
use gpui_kit::{assets::IconName as Glyph, component::Disableable as _};

pub(super) struct NotePreview {
    title: SharedString,
    body: Option<MessageMarkdown>,
    scroll: ScrollHandle,
}

impl NotePreview {
    fn new(value: NoteRevision, cx: &mut App) -> Self {
        Self {
            scroll: ScrollHandle::new(),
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
        let scroll = self.scroll.clone();
        let heading = visual::heading_size(1, visual::body_size(cx));
        div()
            .id("note-preview-scroll")
            .flex_1()
            .min_h_0()
            .mx(px(14.))
            .my(px(10.))
            .rounded(px(14.))
            .bg(if theme.is_dark() {
                theme.secondary
            } else {
                gpui_kit::Hsla::white()
            })
            .shadow(visual::elevation(visual::Elevation::Bubble, cx))
            .border_1()
            .border_color(theme.border)
            .track_scroll(&self.scroll)
            .focusable()
            .tab_stop(true)
            .aria_label("Note preview")
            .focus_visible(|style| style.border_color(theme.ring))
            .on_key_down(move |event, _, cx| visual::page_scroll(event, &scroll, cx))
            .overflow_y_scroll()
            .child(
                v_flex()
                    .id("note-preview-content")
                    .debug_selector(|| "note-preview-content".into())
                    .w_full()
                    .max_w(px(704.))
                    .mx_auto()
                    .px(px(24.))
                    .py(px(24.))
                    .gap(px(16.))
                    .child(
                        div()
                            .font_semibold()
                            .text_size(heading)
                            .line_height((heading * 1.25).round())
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
            .vertical_scrollbar(&self.scroll)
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
        &self,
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
            .when_some(editor.note, |row, index| {
                let enabled = !busy && !editor.dirty(cx);
                row.child(
                    h_flex()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(theme.muted_foreground)
                                .child(format!("Revision {}", self.notes[index].revisions.len())),
                        )
                        .child(tabbable_button(
                            button("note-source", "View source")
                                .ghost()
                                .disabled(!enabled)
                                .on_click(cx.listener(move |panel, _, window, cx| {
                                    panel.open_source(index, window, cx);
                                })),
                            enabled,
                        )),
                )
            })
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(2.))
                    .p(px(2.))
                    .rounded(px(7.))
                    .bg(theme.tab_bar_segmented)
                    .shadow(visual::inset(cx))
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
                                    .when(
                                        previewing == show,
                                        gpui_kit::component::button::ButtonVariants::primary,
                                    )
                                    .toggled(previewing == show)
                                    .disabled(busy)
                                    .on_click(cx.listener(move |panel, _, window, cx| {
                                        panel.set_preview(show, window, cx);
                                    })),
                                !busy,
                            )
                            .raised(previewing == show)
                            .with_focus(show.then_some(&editor.preview_focus))
                        }),
                    ),
            )
            .flex_wrap()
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
