use std::fmt::Write as _;

use gpui_kit::{
    FocusHandle, Focusable as _, WeakEntity,
    component::{
        Selectable as _,
        clipboard::Clipboard,
        input::{Textarea, TextareaState},
        text::{RangeHighlight, SelectionFormat, TextView, TextViewState},
    },
};

use super::*;

const MAX_ANNOTATIONS: usize = 8;
const MAX_PASSAGE_BYTES: usize = 2 * 1024;
const MAX_NOTE_BYTES: usize = 1024;

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct AnnotatePlanSelection;

#[derive(Clone)]
struct Passage {
    range: Range<usize>,
    first_line: usize,
    last_line: usize,
    revision: u64,
    quote: String,
}

impl Passage {
    fn from_selection(source: &str, range: Range<usize>, revision: u64) -> Option<Self> {
        let quote = source.get(range.clone())?;
        if quote.trim().is_empty() || quote.len() > MAX_PASSAGE_BYTES {
            return None;
        }
        let line_at = |offset| {
            source.as_bytes()[..offset]
                .iter()
                .enumerate()
                .filter(|(index, byte)| {
                    **byte == b'\n'
                        || (**byte == b'\r' && source.as_bytes().get(index + 1) != Some(&b'\n'))
                })
                .count()
                + 1
        };
        Some(Self {
            first_line: line_at(range.start),
            last_line: line_at(range.end - 1),
            range,
            revision,
            quote: quote.to_owned(),
        })
    }

    fn location(&self) -> String {
        if self.first_line == self.last_line {
            format!("Line {}", self.first_line)
        } else {
            format!("Lines {}–{}", self.first_line, self.last_line)
        }
    }
}

struct Annotation {
    passage: Passage,
    note: String,
}

struct AnnotationEditor {
    passage: Passage,
    editing: Option<usize>,
    input: Entity<TextareaState>,
    _subscription: Subscription,
}

pub(in crate::components::agent_workbench) struct MarkdownViewer {
    workbench: WeakEntity<AgentWorkbench>,
    path: String,
    may_annotate: bool,
    source: SharedString,
    revision: u64,
    text: Entity<TextViewState>,
    annotations: Vec<Annotation>,
    show_notes: bool,
    editor: Option<AnnotationEditor>,
    hovered_selection: Option<Range<usize>>,
    status: Option<&'static str>,
}

impl MarkdownViewer {
    pub(super) fn new(
        workbench: WeakEntity<AgentWorkbench>,
        path: String,
        source: &str,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        struct AnnotationKeysBound;
        impl gpui_kit::Global for AnnotationKeysBound {}
        if !cx.has_global::<AnnotationKeysBound>() {
            cx.set_global(AnnotationKeysBound);
            cx.bind_keys([gpui_kit::KeyBinding::new(
                if cfg!(target_os = "macos") {
                    "cmd-alt-m"
                } else {
                    "ctrl-alt-m"
                },
                AnnotatePlanSelection,
                Some("ProjectMarkdown"),
            )]);
        }
        Self {
            workbench,
            may_annotate: safe_annotation_path(&path),
            path,
            source: source.to_owned().into(),
            revision: 0,
            text: cx.new(|cx| TextViewState::markdown(source, cx)),
            annotations: Vec::new(),
            show_notes: false,
            editor: None,
            hovered_selection: None,
            status: None,
        }
    }

    pub(super) fn replace_source(&mut self, source: &str, cx: &mut Context<'_, Self>) {
        if self.source.as_ref() == source {
            return;
        }
        self.source = source.to_owned().into();
        self.revision = self.revision.wrapping_add(1);
        self.hovered_selection = None;
        self.status = None;
        self.text.update(cx, |text, cx| {
            text.clear_range_highlights(cx);
            text.set_text(source, cx);
        });
        cx.notify();
    }

    pub(super) fn focus(&self, cx: &App) -> FocusHandle {
        if let Some(editor) = &self.editor {
            return editor.input.read(cx).focus_handle(cx);
        }
        self.text.read(cx).focus_handle().clone()
    }

    fn selected_range(&self, cx: &App) -> Option<Range<usize>> {
        let text = self.text.read(cx);
        // The asynchronous renderer may still be displaying a previous parse.
        (text.rendered_text().source() == self.source.as_ref())
            .then(|| text.selected_source_range())
            .flatten()
    }

    fn add_selection(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.may_annotate || self.editor.is_some() || self.annotations.len() >= MAX_ANNOTATIONS
        {
            return;
        }
        let Some(range) = self
            .selected_range(cx)
            .or_else(|| self.hovered_selection.take())
        else {
            self.status = Some("Select a passage in the preview first.");
            cx.notify();
            return;
        };
        let Some(passage) = Passage::from_selection(&self.source, range, self.revision) else {
            self.status = Some("Select a passage of up to 2 KiB.");
            cx.notify();
            return;
        };
        self.open_editor(passage, None, String::new(), window, cx);
    }

    fn open_editor(
        &mut self,
        passage: Passage,
        editing: Option<usize>,
        note: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(2)
                .placeholder("What should change in this passage?")
                .default_value(note)
        });
        let subscription = cx.subscribe(&input, |_, _, _: &InputEvent, cx| cx.notify());
        input.read(cx).focus_handle(cx).focus(window, cx);
        self.editor = Some(AnnotationEditor {
            passage,
            editing,
            input,
            _subscription: subscription,
        });
        self.hovered_selection = None;
        self.status = None;
        self.show_notes = false;
        self.text.update(cx, |text, cx| text.clear_selection(cx));
        self.highlight_notes(cx);
        cx.notify();
    }

    fn save_note(&mut self, cx: &mut Context<'_, Self>) {
        let Some(editor) = &self.editor else {
            return;
        };
        let value = editor.input.read(cx).value();
        let note = value.trim();
        if note.is_empty() || note.len() > MAX_NOTE_BYTES || note.contains('\0') {
            return;
        }
        let Some(editor) = self.editor.take() else {
            return;
        };
        let annotation = Annotation {
            passage: editor.passage,
            note: note.to_owned(),
        };
        if let Some(index) = editor.editing {
            self.annotations[index] = annotation;
        } else {
            self.annotations.push(annotation);
        }
        self.highlight_notes(cx);
        self.show_notes = true;
        cx.notify();
    }

    fn highlight_notes(&self, cx: &mut Context<'_, Self>) {
        let highlight = cx.theme().primary.opacity(0.26);
        let rendered = self.text.read(cx).rendered_text();
        if rendered.source() != self.source.as_ref() {
            return;
        }
        let highlights = self
            .annotations
            .iter()
            .map(|annotation| &annotation.passage)
            .chain(self.editor.iter().map(|editor| &editor.passage))
            .filter(|passage| passage.revision == self.revision)
            .filter_map(|passage| rendered.range_for_source(passage.range.clone()))
            .map(|range| RangeHighlight::new(range, highlight));
        self.text.update(cx, |text, cx| {
            _ = text.set_range_highlights(highlights, cx);
        });
    }

    fn prepare_draft(&self, cx: &mut Context<'_, Self>) {
        if self.annotations.is_empty() || self.editor.is_some() || !self.may_annotate {
            return;
        }
        let prompt = format_draft(&self.path, &self.annotations, self.revision);
        let viewer = cx.entity();
        _ = self.workbench.update(cx, |workbench, cx| {
            let Some(tab) = workbench
                .active_path
                .as_deref()
                .and_then(|path| workbench.tab_index(path))
                .map(|index| &workbench.tabs[index])
            else {
                return;
            };
            if tab.mode == WorkbenchViewMode::Preview
                && tab.state == TabLoadState::Ready
                && matches!(&tab.preview, Some(FilePreview::Markdown(active)) if *active == viewer)
                && let Some(project) = &workbench.project
            {
                cx.emit(AgentWorkbenchEvent::PrepareDraft {
                    root: project.root.clone(),
                    prompt,
                });
            }
        });
    }

    fn controls(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let annotate =
            self.may_annotate && self.editor.is_none() && self.annotations.len() < MAX_ANNOTATIONS;
        let notes_available = self.editor.is_none() && !self.annotations.is_empty();
        let hover = cx.entity();
        h_flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .px(px(9.))
            .py(px(5.))
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.7))
            .child(
                div()
                    .id("annotate-selection-control")
                    .on_hover(move |inside, _, cx| {
                        hover.update(cx, |viewer, cx| {
                            viewer.hovered_selection = if *inside {
                                viewer.selected_range(cx)
                            } else {
                                None
                            };
                        });
                    })
                    .child(tabbable_button(
                        Button::new("annotate-plan-selection")
                            .debug_selector(|| "annotate-plan-selection".into())
                            .secondary()
                            .xsmall()
                            .label("Annotate selection")
                            .disabled(!annotate)
                            .tooltip(if annotate {
                                "Select a passage before annotating it"
                            } else if !self.may_annotate {
                                "This path cannot be included in a chat draft"
                            } else if self.editor.is_some() {
                                "Finish your current annotation"
                            } else {
                                "Remove an annotation to add another"
                            })
                            .on_click(cx.listener(|viewer, _, window, cx| {
                                viewer.add_selection(window, cx);
                            })),
                        annotate,
                    )),
            )
            .when(notes_available, |bar| {
                bar.child(tabbable_button(
                    Button::new("toggle-plan-annotations")
                        .debug_selector(|| "toggle-plan-annotations".into())
                        .ghost()
                        .xsmall()
                        .selected(self.show_notes)
                        .label(format!("Annotations ({})", self.annotations.len()))
                        .on_click(cx.listener(|viewer, _, _, cx| {
                            viewer.show_notes = !viewer.show_notes;
                            cx.notify();
                        })),
                    true,
                ))
                .child(tabbable_button(
                    Button::new("prepare-plan-draft")
                        .debug_selector(|| "prepare-plan-draft".into())
                        .outline()
                        .xsmall()
                        .label("Add to draft")
                        .tooltip("Add all annotations to the editable chat draft")
                        .on_click(cx.listener(|viewer, _, _, cx| viewer.prepare_draft(cx))),
                    true,
                ))
            })
    }

    fn editor_panel(&self, editor: &AnnotationEditor, cx: &Context<'_, Self>) -> AnyElement {
        let value = editor.input.read(cx).value();
        let valid = !value.trim().is_empty()
            && value.trim().len() <= MAX_NOTE_BYTES
            && !value.contains('\0');
        v_flex()
            .flex_none()
            .gap(px(6.))
            .p(px(8.))
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .text_size(px(11.))
                    .font_medium()
                    .child(editor.passage.location()),
            )
            .child(
                div().truncate().text_size(px(12.)).child(
                    editor
                        .passage
                        .quote
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" "),
                ),
            )
            .child(
                div()
                    .debug_selector(|| "plan-annotation-note".into())
                    .child(
                        Textarea::new(&editor.input)
                            .w_full()
                            .aria_label("Annotation"),
                    ),
            )
            .when(value.trim().len() > MAX_NOTE_BYTES, |panel| {
                panel.child(
                    div()
                        .text_size(px(11.))
                        .text_color(cx.theme().danger)
                        .child("Shorten the annotation to 1 KiB."),
                )
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap(px(6.))
                    .child(tabbable_button(
                        Button::new("cancel-plan-annotation")
                            .ghost()
                            .xsmall()
                            .label("Cancel")
                            .on_click(cx.listener(|viewer, _, window, cx| {
                                viewer.editor = None;
                                viewer.highlight_notes(cx);
                                viewer.focus(cx).focus(window, cx);
                                cx.notify();
                            })),
                        true,
                    ))
                    .child(tabbable_button(
                        Button::new("save-plan-annotation")
                            .debug_selector(|| "save-plan-annotation".into())
                            .primary()
                            .xsmall()
                            .label("Save annotation")
                            .disabled(!valid)
                            .on_click(cx.listener(|viewer, _, window, cx| {
                                viewer.save_note(cx);
                                viewer.focus(cx).focus(window, cx);
                            })),
                        valid,
                    )),
            )
            .into_any_element()
    }

    fn notes_panel(&self, cx: &Context<'_, Self>) -> AnyElement {
        div()
            .id("plan-annotation-list")
            .debug_selector(|| "plan-annotation-list".into())
            .flex_none()
            .max_h(px(182.))
            .w_full()
            .border_t_1()
            .border_color(cx.theme().border)
            .overflow_y_scrollbar()
            .child(
                v_flex().w_full().gap(px(7.)).p(px(8.)).children(
                    self.annotations
                        .iter()
                        .enumerate()
                        .map(|(index, annotation)| self.annotation_row(index, annotation, cx)),
                ),
            )
            .into_any_element()
    }

    fn annotation_row(
        &self,
        index: usize,
        annotation: &Annotation,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        h_flex()
            .id(("plan-annotation", index))
            .items_start()
            .w_full()
            .min_w_0()
            .gap(px(5.))
            .p(px(7.))
            .rounded(px(5.))
            .bg(cx.theme().muted.opacity(0.45))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_medium()
                            .text_color(cx.theme().muted_foreground)
                            .child(if annotation.passage.revision == self.revision {
                                annotation.passage.location()
                            } else {
                                format!("{} · Earlier file version", annotation.passage.location())
                            }),
                    )
                    .child(div().text_size(px(12.)).child(annotation.note.clone())),
            )
            .child(tabbable_button(
                Button::new("edit-note")
                    .ghost()
                    .compact()
                    .xsmall()
                    .label("Edit")
                    .on_click(cx.listener(move |viewer, _, window, cx| {
                        if let Some(note) = viewer.annotations.get(index) {
                            viewer.open_editor(
                                note.passage.clone(),
                                Some(index),
                                note.note.clone(),
                                window,
                                cx,
                            );
                        }
                    })),
                true,
            ))
            .child(tabbable_button(
                Button::new("remove-note")
                    .ghost()
                    .compact()
                    .xsmall()
                    .icon(IconName::Close)
                    .accessibility_label("Remove annotation")
                    .tooltip("Remove annotation")
                    .on_click(cx.listener(move |viewer, _, _, cx| {
                        if index < viewer.annotations.len() {
                            viewer.annotations.remove(index);
                            viewer.highlight_notes(cx);
                            cx.notify();
                        }
                    })),
                true,
            ))
    }
}

impl Render for MarkdownViewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .id("markdown-preview")
            .debug_selector(|| "markdown-preview".into())
            .key_context("ProjectMarkdown")
            .size_full()
            .min_h_0()
            .min_w_0()
            .on_action(
                cx.listener(|viewer, _: &AnnotatePlanSelection, window, cx| {
                    viewer.add_selection(window, cx);
                }),
            )
            .child(self.controls(cx))
            .children(self.status.map(|status| {
                div()
                    .id("plan-annotation-status")
                    .px(px(10.))
                    .pt(px(5.))
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground)
                    .role(gpui_kit::Role::Status)
                    .child(status)
            }))
            .child(
                div()
                    .debug_selector(|| "markdown-preview-text".into())
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(
                        TextView::new(&self.text)
                            .scrollable(true)
                            .selectable(true)
                            .selection_format(SelectionFormat::Source)
                            .image_source(|_| crate::components::markdown::IMAGE_PLACEHOLDER.into())
                            .on_link_click(|_, _, _, _| {})
                            .code_block_actions(|block, _, _| {
                                Clipboard::new("copy-preview-code")
                                    .value(block.code())
                                    .tooltip("Copy code")
                            })
                            .p(px(14.))
                            .text_size(px(14.))
                            .line_height(px(22.)),
                    ),
            )
            .children(
                self.editor
                    .as_ref()
                    .map(|editor| self.editor_panel(editor, cx)),
            )
            .when(self.show_notes && !self.annotations.is_empty(), |pane| {
                pane.child(self.notes_panel(cx))
            })
    }
}

fn safe_annotation_path(path: &str) -> bool {
    use std::path::Component;
    !path.is_empty()
        && !path.chars().any(|character| {
            character.is_control()
                || matches!(character, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        && Path::new(path)
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        && !magenta_application::protected_text_path(Path::new(path))
}

fn format_draft(path: &str, annotations: &[Annotation], revision: u64) -> String {
    let mut draft = format!("Please address these annotations in {path}.\n");
    for annotation in annotations {
        let passage = &annotation.passage;
        _ = writeln!(draft, "\n{}", passage.location());
        if passage.revision != revision {
            draft.push_str("Earlier file version. Verify the location against the current file.\n");
        }
        draft.push('\n');
        for line in passage.quote.lines() {
            _ = writeln!(draft, "> {line}");
        }
        _ = writeln!(draft, "\n{}", annotation.note);
    }
    draft
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn annotation_draft_keeps_exact_unicode_passages_and_marks_older_locations() {
        let source = "écho\r\n## Same\r\n\r\n## Same\r\nnext";
        let first = source.find("Same").unwrap();
        let repeated = source.rfind("Same").unwrap();
        let range = repeated..repeated + "Same\r\nnext".len();
        let passage = Passage::from_selection(source, range, 0).unwrap();
        assert_eq!(passage.location(), "Lines 4–5");
        let draft = format_draft(
            "docs/plan.md",
            &[
                Annotation {
                    passage: Passage::from_selection(source, first..first + 4, 1).unwrap(),
                    note: "Explain how to verify this.".into(),
                },
                Annotation {
                    passage,
                    note: "Use a simpler approach.".into(),
                },
            ],
            1,
        );
        assert!(draft.contains("docs/plan.md"));
        assert!(draft.contains("Line 2\n\n> Same\n\nExplain how to verify this."));
        assert!(draft.contains("Lines 4–5"));
        assert!(draft.contains("Earlier file version"));
        assert!(draft.contains("> Same\n> next\n\nUse a simpler approach."));
        assert!(!draft.contains("écho"));
    }

    #[test]
    fn rejects_protected_paths_invalid_ranges_and_oversized_passages() {
        for path in [
            ".env.notes.md",
            ".ssh/notes.md",
            "../plan.md",
            "/plan.md",
            "a\nb.md",
            "",
        ] {
            assert!(!safe_annotation_path(path));
        }
        assert!(safe_annotation_path("docs/run book.md"));
        assert!(Passage::from_selection("écho", 1..2, 0).is_none());
        assert!(
            Passage::from_selection(
                &"x".repeat(MAX_PASSAGE_BYTES + 1),
                0..MAX_PASSAGE_BYTES + 1,
                0
            )
            .is_none()
        );
    }
}
