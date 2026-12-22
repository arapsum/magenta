use super::*;
use gpui_kit::component::Disableable as _;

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
                            NotesAction::Save => notes.save_editor(window, cx),
                            NotesAction::Open => {}
                        },
                    ))
                    .w_full()
                    .max_w(px(780.))
                    .h_full()
                    .max_h(px(640.))
                    .overflow_hidden()
                    .rounded(px(14.))
                    .border_1()
                    .border_color(theme.border)
                    .shadow_lg()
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
                        Screen::Browse => self.browser(cx),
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
            .child(div().font_semibold().child(label))
            .child(
                button(
                    "notes-back",
                    if discard {
                        "Discard edits"
                    } else if go_back {
                        "Back"
                    } else {
                        "Close"
                    },
                )
                .ghost()
                .disabled(busy)
                .on_click(cx.listener(|panel, _, window, cx| panel.back(true, window, cx))),
            )
    }

    fn browser(&self, cx: &Context<'_, Self>) -> AnyElement {
        let mut rows = v_flex()
            .id("notes-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            .gap(px(4.))
            .p(px(12.));
        if self.notes.is_empty() {
            rows = rows.child(
                div()
                    .px(px(4.))
                    .text_color(cx.theme().muted_foreground)
                    .child("Use Create note on a saved response to start a working note."),
            );
        }
        rows.children(
            self.notes
                .iter()
                .enumerate()
                .rev()
                .filter_map(|(index, note)| {
                    let title = note.revisions.last()?.title.clone();
                    let id = note.id;
                    Some(
                        Button::new(("open-note", id))
                            .debug_selector(move || format!("open-note-{id}"))
                            .accessibility_id(format!("open-note-{id}"))
                            .label(title)
                            .ghost()
                            .w_full()
                            .justify_start()
                            .on_click(cx.listener(move |panel, _, window, cx| {
                                panel.open_note(index, window, cx);
                            })),
                    )
                }),
        )
        .into_any_element()
    }

    fn editor(&self, editor: &Editor, busy: bool, cx: &Context<'_, Self>) -> AnyElement {
        let clean = !editor.dirty(cx);
        let picking = self
            .promotion
            .as_ref()
            .filter(|draft| !draft.code_blocks.is_empty());
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                v_flex()
                    .id("note-editor-scroll")
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scrollbar()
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
                    ),
            )
            .child(
                footer(cx)
                    .when_some(editor.note, |controls, index| {
                        controls
                            .child(
                                button("note-source", "View source")
                                    .outline()
                                    .disabled(busy || !clean)
                                    .on_click(cx.listener(move |panel, _, window, cx| {
                                        panel.open_source(index, window, cx);
                                    })),
                            )
                            .child(
                                button("note-compare", "Compare revisions")
                                    .outline()
                                    .disabled(
                                        busy || !clean || self.notes[index].revisions.len() < 2,
                                    )
                                    .on_click(cx.listener(move |panel, _, window, cx| {
                                        panel.compare(index, window, cx);
                                    })),
                            )
                            .child(
                                button("note-save-as", "Save Markdown as…")
                                    .outline()
                                    .disabled(busy || !clean)
                                    .on_click(cx.listener(move |panel, _, window, cx| {
                                        panel.save_as(index, window, cx);
                                    })),
                            )
                    })
                    .child(
                        button("note-save", if busy { "Working…" } else { "Save revision" })
                            .primary()
                            .disabled(busy || clean)
                            .on_click(
                                cx.listener(|panel, _, window, cx| panel.save_editor(window, cx)),
                            ),
                    ),
            )
            .into_any_element()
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

fn button(id: &'static str, label: &'static str) -> Button {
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
