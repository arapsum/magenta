use super::*;
use gpui_kit::{assets::IconName as Glyph, component::Disableable as _};

fn excerpt(revision: &NoteRevision) -> String {
    let line = revision
        .markdown
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("```") && !line.starts_with("~~~"))
        .map(|line| {
            line.trim_start_matches('#')
                .strip_prefix(' ')
                .unwrap_or(line)
                .trim_start()
        })
        .find(|line| !line.is_empty() && *line != revision.title.trim())
        .unwrap_or("No additional text");
    line.chars().take(140).collect()
}

impl Render for NotesPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let theme = cx.theme();
        let busy = self.task.is_some();
        let compact = window.viewport_size().width < px(680.);
        let go_back = matches!(self.screen, Screen::Edit(_) | Screen::Compare { .. });
        let label = match &self.screen {
            Screen::Edit(editor) if editor.note.is_none() => "Create note",
            Screen::Edit(_) => "Edit note",
            Screen::Compare { .. } => "Compare revisions",
            _ => "Working notes",
        };
        div()
            .id("notes-overlay")
            .absolute()
            .inset_0()
            .flex()
            .justify_center()
            .items_center()
            .occlude()
            .p(px(12.))
            .bg(theme.background.opacity(0.72))
            .child(
                v_flex()
                    .id("working-notes")
                    .debug_selector(|| "working-notes".into())
                    .key_context("WorkingNotes")
                    .track_focus(&self.focus)
                    .focus_trap("working-notes-focus", &self.focus)
                    .role(Role::Dialog)
                    .aria_label(label)
                    .on_action(cx.listener(
                        |notes, action: &NotesAction, window, cx| match action {
                            NotesAction::Back => notes.back(false, window, cx),
                            NotesAction::Save => notes.save_or_open_draft(window, cx),
                            NotesAction::Previous => notes.move_selection(false, cx),
                            NotesAction::Next => notes.move_selection(true, cx),
                            NotesAction::Open => {}
                        },
                    ))
                    .w_full()
                    .max_w(px(if go_back { 780. } else { 620. }))
                    .h_full()
                    .max_h(px(if go_back { 640. } else { 508. }))
                    .overflow_hidden()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(theme.border)
                    .shadow(crate::components::visual::floating_shadow(cx))
                    .bg(theme.popover)
                    .child(self.header(label, go_back, busy, cx))
                    .when_some(self.error.as_ref(), |dialog, error| {
                        dialog.child(
                            div()
                                .id("notes-error")
                                .role(Role::Alert)
                                .px(px(16.))
                                .py(px(6.))
                                .text_color(theme.danger)
                                .child(error.clone()),
                        )
                    })
                    .when_some(self.status, |dialog, status| {
                        dialog.child(
                            div()
                                .px(px(16.))
                                .py(px(6.))
                                .text_color(theme.muted_foreground)
                                .child(status),
                        )
                    })
                    .child(match &self.screen {
                        Screen::Loading => {
                            div().p(px(16.)).child("Opening notes…").into_any_element()
                        }
                        Screen::Failed => div()
                            .p(px(16.))
                            .child(button("notes-retry", "Retry").on_click(
                                cx.listener(|panel, _, window, cx| panel.load(window, cx)),
                            ))
                            .into_any_element(),
                        Screen::Browse => self.browser(window.viewport_size().width < px(480.), cx),
                        Screen::Edit(editor) => self.editor(editor, busy, cx),
                        Screen::Compare { note, earlier } => {
                            self.comparison(*note, *earlier, compact, busy, cx)
                        }
                    }),
            )
    }
}

impl NotesPanel {
    fn header(
        &self,
        label: &'static str,
        go_back: bool,
        busy: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let discard = matches!(&self.screen, Screen::Edit(editor) if editor.dirty(cx));
        h_flex()
            .flex_none()
            .justify_between()
            .items_center()
            .gap(px(8.))
            .px(px(16.))
            .py(px(10.))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(9.))
                    .child(
                        Icon::new(Glyph::NotebookPen)
                            .size(px(17.))
                            .text_color(cx.theme().magenta),
                    )
                    .child(div().font_semibold().text_size(px(16.)).child(label)),
            )
            .child(
                if go_back {
                    button("notes-back", if discard { "Discard edits" } else { "Back" })
                } else {
                    Button::new("notes-back")
                        .debug_selector(|| "notes-back".into())
                        .accessibility_id("notes-back")
                        .accessibility_label("Close working notes")
                        .tooltip("Close working notes")
                        .small()
                        .icon(IconName::Close)
                }
                .ghost()
                .when(discard, |button| button.text_color(cx.theme().danger))
                .disabled(busy)
                .on_click(cx.listener(|panel, _, window, cx| panel.back(true, window, cx))),
            )
    }

    fn empty_notes(&self, cx: &App) -> impl IntoElement {
        let (icon, title, detail) = if self.notes.is_empty() {
            (
                Glyph::NotebookPen,
                "Keep a reply as a note",
                "Under a saved reply, choose … → Create note. Edit it here and keep a link to the conversation.",
            )
        } else {
            (
                Glyph::Search,
                "No matching notes",
                "Try a title or a phrase from the latest revision.",
            )
        };
        crate::components::visual::empty_state(icon, title, detail, cx)
            .id("notes-empty-results")
            .debug_selector(|| "notes-empty-results".into())
    }

    fn browser(&self, compact: bool, cx: &Context<'_, Self>) -> AnyElement {
        let rows = v_flex()
            .id("notes-list")
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(4.))
            .p(px(12.))
            .when(self.results.is_empty(), |rows| {
                rows.child(self.empty_notes(cx))
            })
            .children(self.results.iter().enumerate().map(|(position, &index)| {
                self.note_row(index, self.selected == position, compact, cx)
            }))
            .vertical_scrollbar(&self.scroll);
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("notes-search")
                    .debug_selector(|| "notes-search".into())
                    .key_context("NoteSearch")
                    .flex_none()
                    .px(px(12.))
                    .pt(px(12.))
                    .child(
                        Input::new(&self.search)
                            .cleanable(true)
                            .prefix(IconName::Search)
                            .w_full()
                            .aria_label("Search note titles and Markdown"),
                    ),
            )
            .child(rows)
            .when(!self.results.is_empty(), |panel| {
                panel.child(
                    h_flex()
                        .flex_none()
                        .items_center()
                        .justify_between()
                        .h(px(40.))
                        .px(px(15.))
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(if self.results.len() == 1 {
                            "1 note".to_owned()
                        } else {
                            format!("{} notes", self.results.len())
                        })
                        .child(if compact {
                            "↵ Edit"
                        } else if cfg!(target_os = "macos") {
                            "↵ Edit     ⌘ ↵ Open as draft"
                        } else {
                            "↵ Edit     Ctrl ↵ Open as draft"
                        }),
                )
            })
            .into_any_element()
    }

    fn note_row(
        &self,
        index: usize,
        selected: bool,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let note = &self.notes[index];
        let id = note.id;
        // Filtering only returns notes that have a current revision.
        let Some(revision) = note.revisions.last() else {
            return div().into_any_element();
        };
        let title = &revision.title;
        let count = note.revisions.len();
        let versions = if count == 1 {
            "1 revision".to_owned()
        } else {
            format!("{count} revisions")
        };
        let theme = cx.theme();
        h_flex()
            .id(("note-row", id))
            .w_full()
            .min_w_0()
            .gap(px(4.))
            .items_center()
            .flex_none()
            .pr(px(6.))
            .rounded(px(8.))
            .when(selected, |row| row.bg(theme.magenta.opacity(0.10)))
            .child(
                Button::new(("open-note", id))
                    .debug_selector(move || format!("open-note-{id}"))
                    .accessibility_id(format!("open-note-{id}"))
                    .accessibility_label(format!("Edit note {title}, {versions}"))
                    .ghost()
                    .small()
                    .flex_1()
                    .min_w_0()
                    .justify_start()
                    .h(px(62.))
                    .px(px(9.))
                    .child(note_preview(note, revision, &versions, selected, cx))
                    .on_click(
                        cx.listener(move |panel, _, window, cx| panel.open_note(index, window, cx)),
                    ),
            )
            .child(
                Button::new(("note-open-draft", id))
                    .debug_selector(move || format!("note-open-draft-{id}"))
                    .accessibility_label(format!("Open {title} as a draft in a new tab"))
                    .tooltip(if cfg!(target_os = "macos") {
                        "Open as draft in a new tab (⌘ Enter on selected note)"
                    } else {
                        "Open as draft in a new tab (Ctrl+Enter on selected note)"
                    })
                    .ghost()
                    .small()
                    .flex_none()
                    .label(if compact { "Draft" } else { "Open as draft" })
                    .on_click(cx.listener(move |panel, _, _, cx| panel.open_draft(index, cx))),
            )
            .into_any_element()
    }

    fn editor(&self, editor: &Editor, busy: bool, cx: &Context<'_, Self>) -> AnyElement {
        let picking = self
            .promotion
            .as_ref()
            .filter(|draft| !draft.code_blocks.is_empty());
        v_flex()
            .flex_1()
            .min_h_0()
            .child(self.editor_modes(editor, busy, cx))
            .child(if let Some(preview) = &editor.preview {
                preview.render(cx).into_any_element()
            } else {
                v_flex()
                    .id("note-editor-scroll")
                    .min_h_0()
                    .flex_1()
                    .track_scroll(&editor.scroll)
                    .overflow_y_scroll()
                    .p(px(16.))
                    .gap(px(10.))
                    .child(div().font_medium().child("Title"))
                    .child(
                        div()
                            .id("note-title")
                            .debug_selector(|| "note-title".into())
                            .child(
                                Input::new(&editor.title)
                                    .w_full()
                                    .disabled(busy)
                                    .aria_label("Note title"),
                            ),
                    )
                    .when_some(picking, |body, draft| {
                        body.child(
                            button("note-choose-block", "Choose code block…")
                                .outline()
                                .disabled(busy)
                                .on_click(cx.listener(|panel, _, _, cx| {
                                    if let Screen::Edit(editor) = &mut panel.screen {
                                        editor.show_blocks = !editor.show_blocks;
                                        cx.notify();
                                    }
                                })),
                        )
                        .when(editor.show_blocks, |body| {
                            body.child(Self::block_picker(draft, cx))
                        })
                    })
                    .child(div().font_medium().child("Markdown"))
                    .child(
                        div()
                            .id("note-body")
                            .debug_selector(|| "note-body".into())
                            .child(
                                Textarea::new(&editor.body)
                                    .w_full()
                                    .disabled(busy)
                                    .aria_label("Note Markdown"),
                            ),
                    )
                    .vertical_scrollbar(&editor.scroll)
                    .into_any_element()
            })
            .child(self.editor_footer(editor, busy, cx))
            .into_any_element()
    }

    fn editor_footer(
        &self,
        editor: &Editor,
        busy: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let clean = !editor.dirty(cx);
        let disable_saved_actions = busy || !clean;
        footer(cx)
            .when_some(editor.note, |controls, index| {
                controls
                    .child(
                        button("note-source", "View source")
                            .outline()
                            .disabled(disable_saved_actions)
                            .on_click(cx.listener(move |panel, _, window, cx| {
                                panel.open_source(index, window, cx);
                            })),
                    )
                    .child(
                        button("note-compare", "Compare revisions")
                            .outline()
                            .disabled(
                                disable_saved_actions || self.notes[index].revisions.len() < 2,
                            )
                            .on_click(cx.listener(move |panel, _, window, cx| {
                                panel.compare(index, window, cx);
                            })),
                    )
                    .child(
                        button("note-save-as", "Save Markdown as…")
                            .outline()
                            .disabled(disable_saved_actions)
                            .on_click(cx.listener(move |panel, _, window, cx| {
                                panel.save_as(index, window, cx);
                            })),
                    )
                    .child(
                        button("note-editor-open-draft", "Open as draft")
                            .outline()
                            .tooltip("Open the saved Markdown as an editable draft in a new tab")
                            .disabled(disable_saved_actions)
                            .on_click(cx.listener(move |panel, _, _, cx| {
                                panel.open_draft(index, cx);
                            })),
                    )
            })
            .child(
                button("note-save", if busy { "Working…" } else { "Save revision" })
                    .primary()
                    .disabled(busy || clean)
                    .on_click(cx.listener(|panel, _, window, cx| panel.save_editor(window, cx))),
            )
    }

    fn block_picker(draft: &NoteDraft, cx: &Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .gap(px(4.))
            .children(draft.code_blocks.iter().enumerate().map(|(index, range)| {
                let label = draft.revision.markdown[range.clone()]
                    .lines()
                    .next()
                    .unwrap_or_default()
                    .trim()
                    .trim_start_matches(['`', '~'])
                    .trim();
                let title = if label.is_empty() {
                    format!("Code block {}", index + 1)
                } else {
                    format!(
                        "Code block {} · {}",
                        index + 1,
                        label.chars().take(30).collect::<String>()
                    )
                };
                Button::new(("note-block", index))
                    .debug_selector(move || format!("note-block-{index}"))
                    .label(title)
                    .outline()
                    .w_full()
                    .on_click(cx.listener(move |panel, _, window, cx| {
                        panel.select_block(index, window, cx);
                    }))
            }))
    }

    fn comparison(
        &self,
        note: usize,
        earlier: usize,
        compact: bool,
        busy: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let revisions = &self.notes[note].revisions;
        let current = revisions.len() - 1;
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("note-revisions")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .flex()
                            .when(compact, gpui_kit::Styled::flex_col)
                            .gap(px(12.))
                            .p(px(16.))
                            .child(revision(
                                &revisions[earlier],
                                format!("Revision {}", earlier + 1),
                                cx,
                            ))
                            .child(revision(
                                &revisions[current],
                                format!("Current · revision {}", current + 1),
                                cx,
                            )),
                    ),
            )
            .child(
                footer(cx)
                    .child(
                        button("note-older-revision", "Older")
                            .outline()
                            .disabled(busy || earlier == 0)
                            .on_click(cx.listener(|panel, _, _, cx| panel.step_revision(-1, cx))),
                    )
                    .child(
                        button("note-newer-revision", "Newer")
                            .outline()
                            .disabled(busy || earlier + 1 >= current)
                            .on_click(cx.listener(|panel, _, _, cx| panel.step_revision(1, cx))),
                    )
                    .child(
                        button("note-restore", "Restore earlier revision")
                            .primary()
                            .disabled(busy)
                            .on_click(cx.listener(move |panel, _, window, cx| {
                                panel.restore(note, earlier, window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}

fn note_preview(
    note: &WorkingNote,
    revision: &NoteRevision,
    versions: &str,
    selected: bool,
    cx: &App,
) -> impl IntoElement {
    let id = note.id;
    let count = note.revisions.len();
    let title = &revision.title;
    let theme = cx.theme();
    h_flex()
        .flex_1()
        .min_w_0()
        .items_center()
        .gap(px(10.))
        .child(
            Icon::new(Glyph::FileText)
                .size(px(16.))
                .text_color(if selected {
                    theme.magenta
                } else {
                    theme.muted_foreground
                }),
        )
        .child(
            v_flex()
                .min_w_0()
                .flex_1()
                .gap(px(4.))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_medium()
                                .text_size(px(13.))
                                .child(title.clone()),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(11.))
                                .text_color(theme.muted_foreground)
                                .child(format!("·  {versions}")),
                        ),
                )
                .child(
                    div()
                        .id(("note-snippet", id))
                        .debug_selector(move || format!("note-snippet-{id}-{count}"))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(excerpt(revision)),
                ),
        )
}

pub(super) fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .label(label)
        .small()
        .debug_selector(move || id.into())
        .accessibility_id(id)
}

fn footer(cx: &Context<'_, NotesPanel>) -> gpui_kit::Div {
    h_flex()
        .flex_none()
        .flex_wrap()
        .justify_end()
        .gap(px(6.))
        .px(px(16.))
        .py(px(10.))
        .border_t_1()
        .border_color(cx.theme().border)
}

fn revision(value: &NoteRevision, label: String, cx: &Context<'_, NotesPanel>) -> impl IntoElement {
    let theme = cx.theme();
    v_flex()
        .flex_1()
        .min_w_0()
        .gap(px(6.))
        .p(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .child(
            div()
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(div().font_medium().child(value.title.clone()))
        .child(div().text_size(px(13.)).child(value.markdown.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excerpts_skip_a_duplicate_heading_and_code_fence() {
        let mut revision = NoteRevision {
            title: "Snippet".into(),
            markdown: "## Snippet\n\n```rust\nfn example() {}\n```".into(),
        };
        assert_eq!(excerpt(&revision), "fn example() {}");
        revision.markdown = "#include <stdio.h>".into();
        assert_eq!(excerpt(&revision), "#include <stdio.h>");
        revision.markdown = "é".repeat(300);
        assert_eq!(excerpt(&revision), "é".repeat(140));
    }
}
