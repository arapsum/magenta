use std::ops::Range;

use magenta_application::{TextFile, read_text_file};

use super::*;
use gpui_kit::component::input::InputContent;

pub(in crate::components::prompt_input) enum TextFilePicker {
    Choosing { _task: Task<()> },
    Preview(TextFilePreview),
}

pub(in crate::components::prompt_input) struct TextFilePreview {
    pub file: TextFile,
    pub input: Entity<TextareaState>,
    selection: InsertionPoint,
}

struct InsertionPoint {
    draft: InputContent,
    range: Range<usize>,
}

impl InsertionPoint {
    fn capture(composer: &PromptComposer, cx: &App) -> Self {
        Self {
            draft: composer.input.read(cx).content(),
            range: composer.prompt_selection(cx),
        }
    }

    fn matches(&self, composer: &PromptComposer, cx: &App) -> bool {
        self.draft == composer.input.read(cx).content()
            && self.range == composer.prompt_selection(cx)
    }
}

impl PromptComposer {
    pub(in crate::components::prompt_input) fn choose_text_file(
        &mut self,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.text_file_picker.is_some() {
            return;
        }
        let selection = InsertionPoint::capture(self, cx);
        self.inline_error = None;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose a text file".into()),
        });
        let task = cx.spawn_in(window, async move |composer, window| {
            let outcome = match picker.await {
                Ok(Ok(Some(paths))) => {
                    if let Some(path) = paths.into_iter().next() {
                        window
                            .background_executor()
                            .spawn(
                                async move { read_text_file(&path).map_err(|err| err.message()) },
                            )
                            .await
                            .map(Some)
                    } else {
                        Ok(None)
                    }
                }
                Ok(Err(_)) => Err("The file picker could not open. Try choosing a file again."),
                _ => Ok(None),
            };
            _ = composer.update_in(window, |composer, window, cx| {
                composer.clear_text_file_picker();
                match outcome {
                    Ok(Some(file)) if selection.matches(composer, cx) => {
                        composer.preview_text_file(file, selection, window, cx);
                    }
                    Ok(Some(_)) => composer.reject_stale_text_file(cx),
                    Ok(None) => composer.focus(window, cx),
                    Err(message) => {
                        composer.text_file_error("Couldn’t preview text file", message, cx);
                        composer.focus(window, cx);
                    }
                }
                cx.notify();
            });
        });
        self.text_file_picker = Some(TextFilePicker::Choosing { _task: task });
        cx.notify();
    }

    fn preview_text_file(
        &mut self,
        file: TextFile,
        selection: InsertionPoint,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let input = cx.new(|cx| {
            let mut input = TextareaState::new(window, cx).placeholder("Empty file");
            input.set_value(file.text().to_owned(), window, cx);
            input.set_readonly(true, cx);
            input
        });
        input.focus_handle(cx).focus(window, cx);
        self.text_file_picker = Some(TextFilePicker::Preview(TextFilePreview {
            file,
            input,
            selection,
        }));
    }

    pub(in crate::components::prompt_input) fn insert_text_file(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(TextFilePicker::Preview(preview)) = self.text_file_picker.take() else {
            return;
        };
        if preview.selection.matches(self, cx) {
            let InsertionPoint { draft, range } = preview.selection;
            let draft = draft.text();
            let insertion = preview
                .file
                .insertion(&draft[..range.start], &draft[range.end..]);
            self.insert_prompt(&insertion, window, cx);
        } else {
            self.reject_stale_text_file(cx);
            self.focus(window, cx);
        }
        cx.notify();
    }

    pub(in crate::components::prompt_input) fn cancel_text_file(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.clear_text_file_picker();
        self.focus(window, cx);
        cx.notify();
    }

    pub(super) fn clear_text_file_picker(&mut self) {
        self.text_file_picker.take();
    }

    fn reject_stale_text_file(&mut self, cx: &mut Context<'_, Self>) {
        self.text_file_error(
            "Insertion point changed",
            "Choose a text file again to insert it at the current selection.",
            cx,
        );
    }

    fn text_file_error(
        &mut self,
        title: &'static str,
        message: &'static str,
        cx: &mut Context<'_, Self>,
    ) {
        self.set_inline_error(
            ErrorPresentation {
                code: "MAG-TEXT-FILE",
                severity: crate::ErrorSeverity::Warning,
                title,
                message,
            },
            cx,
        );
    }
}
