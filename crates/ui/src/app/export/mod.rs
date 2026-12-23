mod render;
mod selection;

use super::*;
use crate::{ErrorPresentation, MagentaError, notification_for_error};
use gpui_kit::{
    ClipboardItem,
    component::{WindowExt as _, input::EditorState, notification::Notification},
};
use magenta_application::{ExportError, TranscriptFormat, write_transcript};
use magenta_core::{ConversationTranscript, MessageStatus};
use selection::MessageSelection;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
pub(super) struct OpenExport;

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct DismissExport;

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
enum CycleFormat {
    Previous,
    Next,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    #[cfg(target_os = "macos")]
    let shortcut = "cmd-shift-s";
    #[cfg(not(target_os = "macos"))]
    let shortcut = "ctrl-shift-s";
    cx.bind_keys([
        KeyBinding::new(shortcut, OpenExport, None),
        KeyBinding::new("escape", DismissExport, Some("ExportDialog")),
        KeyBinding::new("left", CycleFormat::Previous, Some("ExportFormat")),
        KeyBinding::new("right", CycleFormat::Next, Some("ExportFormat")),
    ]);
    selection::bind_keys(cx);
}

pub(super) struct ExportDialog {
    id: ConversationId,
    title: String,
    format: TranscriptFormat,
    transcript: Option<Arc<ConversationTranscript>>,
    selected: Option<BTreeSet<usize>>,
    screen: Screen,
    focus: FocusHandle,
    format_focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    task: Option<Task<()>>,
    error: Option<ErrorPresentation>,
}

enum Screen {
    Options,
    Selection(MessageSelection),
    Preview(ExportPreview),
}

struct ExportPreview {
    source: SharedString,
    editor: Entity<EditorState>,
}

impl ExportDialog {
    fn suggested_filename(&self) -> String {
        let extension = self.format.extension();
        if self.selected.is_some() {
            format!("magenta-excerpt.{extension}")
        } else {
            format!("magenta-chat-{}.{extension}", self.id.0)
        }
    }

    const fn saving(&self) -> bool {
        matches!(&self.screen, Screen::Preview(_)) && self.task.is_some()
    }

    fn message_count(&self) -> usize {
        self.transcript
            .as_ref()
            .map_or(0, |chat| chat.messages.len())
    }

    fn scope_label(&self) -> String {
        let total = self.message_count();
        self.selected.as_ref().map_or_else(
            || match total {
                1 => "1 saved message".to_owned(),
                _ => format!("{total} saved messages"),
            },
            |selected| format!("{} of {total} saved messages", selected.len()),
        )
    }
}

#[derive(Clone, Copy)]
enum Destination {
    Clipboard,
    File,
}

impl MainView {
    pub(super) fn open_export(
        &mut self,
        id: ConversationId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_open_dialog(cx) || !self.can_edit_history() {
            return;
        }
        if self.response_runs.has_unfinalized_for(Some(id)) {
            window.push_notification(
                notification_for_error(&MagentaError::Export {
                    source: ExportError::Pending,
                }),
                cx,
            );
            return;
        }
        let title = self.sidebar.read(cx).title_for(id).or_else(|| {
            self.tab_for_conversation(id)?
                .conversation
                .read(cx)
                .conversation_details()
                .map(|chat| chat.title)
        });
        let Some(title) = title else {
            return;
        };
        self.export = Some(ExportDialog {
            id,
            title,
            format: TranscriptFormat::Markdown,
            transcript: None,
            selected: None,
            screen: Screen::Options,
            focus: cx.focus_handle(),
            format_focus: cx.focus_handle().tab_index(0).tab_stop(true),
            return_focus: window.focused(cx),
            task: None,
            error: None,
        });
        self.load_export(window, cx);
    }

    fn load_export(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(dialog) = &mut self.export else {
            return;
        };
        if dialog.task.is_some() || dialog.transcript.is_some() {
            return;
        }
        let id = dialog.id;
        let history = self.history.clone();
        dialog.error = None;
        dialog.format_focus.focus(window, cx);
        dialog.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = window
                .background_executor()
                .spawn(async move {
                    let chat = history.transcript(id).await?;
                    if chat
                        .messages
                        .iter()
                        .any(|m| m.status == MessageStatus::Streaming)
                    {
                        return Err(ExportError::Pending);
                    }
                    Ok(chat)
                })
                .await;
            _ = view.update_in(window, |main, _, cx| {
                if let Some(dialog) = &mut main.export {
                    dialog.task = None;
                    match result {
                        Ok(chat) => {
                            dialog.title.clone_from(&chat.title);
                            dialog.transcript = Some(Arc::new(chat));
                        }
                        Err(source) => {
                            dialog.error = Some(MagentaError::Export { source }.presentation());
                        }
                    }
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn cycle_export_format(
        &mut self,
        step: CycleFormat,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        use CycleFormat::{Next, Previous};
        use TranscriptFormat::{Html, Json, Markdown};

        let Some(dialog) = &self.export else {
            return;
        };
        let format = match (dialog.format, step) {
            (Markdown, Next) | (Html, Previous) => Json,
            (Json, Next) | (Markdown, Previous) => Html,
            (Html, Next) | (Json, Previous) => Markdown,
        };
        self.set_export_format(format, window, cx);
    }

    fn set_export_format(
        &mut self,
        format: TranscriptFormat,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(dialog) = &mut self.export
            && matches!(dialog.screen, Screen::Options)
            && (dialog.task.is_none() || dialog.transcript.is_none())
        {
            dialog.format = format;
            dialog.format_focus.focus(window, cx);
            cx.notify();
        }
    }

    fn dismiss_export(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.export.as_ref().is_some_and(ExportDialog::saving) {
            return;
        }
        if let Some(dialog) = self.export.take() {
            dialog
                .return_focus
                .as_ref()
                .unwrap_or(&self.focus_handle)
                .focus(window, cx);
            cx.notify();
        }
    }

    fn export_options(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(dialog) = &mut self.export
            && dialog.task.is_none()
        {
            dialog.screen = Screen::Options;
            dialog.error = None;
            dialog.format_focus.focus(window, cx);
            cx.notify();
        }
    }

    fn preview_export(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(dialog) = &mut self.export else {
            return;
        };
        let Some(chat) = dialog.transcript.clone() else {
            return;
        };
        if !matches!(dialog.screen, Screen::Options) || dialog.task.is_some() {
            return;
        }
        if self.response_runs.has_unfinalized_for(Some(dialog.id)) {
            dialog.error = Some(pending_error());
            cx.notify();
            return;
        }
        let format = dialog.format;
        let selected = dialog.selected.clone();
        dialog.error = None;
        dialog.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = window
                .background_executor()
                .spawn(async move {
                    selected.map_or_else(
                        || format.render(&chat),
                        |selected| {
                            // Positions refer to this same, immutable transcript.
                            let messages = selected
                                .iter()
                                .map(|&index| &chat.messages[index])
                                .collect::<Vec<_>>();
                            format.render_excerpt(&messages)
                        },
                    )
                })
                .await;
            _ = view.update_in(window, |main, window, cx| {
                if let Some(dialog) = &mut main.export {
                    dialog.task = None;
                    match result {
                        Ok(text) => {
                            let source = SharedString::from(text);
                            let editor = cx.new(|cx| {
                                let mut editor = EditorState::new(window, cx)
                                    .folding(false)
                                    .default_value(source.clone());
                                editor.set_readonly(true, cx);
                                editor
                            });
                            editor.read(cx).focus_handle(cx).focus(window, cx);
                            dialog.screen = Screen::Preview(ExportPreview { source, editor });
                        }
                        Err(source) => {
                            dialog.error = Some(MagentaError::Export { source }.presentation());
                            dialog.format_focus.focus(window, cx);
                        }
                    }
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn export_to(
        &mut self,
        destination: Destination,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(dialog) = &mut self.export else {
            return;
        };
        let Screen::Preview(preview) = &dialog.screen else {
            return;
        };
        if dialog.task.is_some() {
            return;
        }
        if self.response_runs.has_unfinalized_for(Some(dialog.id)) {
            dialog.error = Some(pending_error());
            cx.notify();
            return;
        }
        let source = preview.source.clone();
        if matches!(destination, Destination::Clipboard) {
            // Wayland can silently discard a clipboard write if focus is lost.
            let result = if window.is_window_active() {
                cx.write_to_clipboard(ClipboardItem::new_string(source.to_string()));
                Ok(Some("Transcript copied"))
            } else {
                Err(MagentaError::ExportFocus)
            };
            self.finish_export(result, window, cx);
            return;
        }
        let name = dialog.suggested_filename();
        let folder = std::env::home_dir().unwrap_or_default();
        let picker = cx.prompt_for_new_path(&folder, Some(&name));
        dialog.error = None;
        dialog.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = async {
                let path = match picker.await {
                    Ok(Ok(Some(path))) => path,
                    Ok(Ok(None)) | Err(_) => return Ok(None),
                    Ok(Err(source)) => return Err(MagentaError::ExportPicker { source }),
                };
                window
                    .background_executor()
                    .spawn(async move { write_transcript(&path, &source) })
                    .await
                    .map_err(|source| MagentaError::Export { source })?;
                Ok(Some("Transcript saved"))
            }
            .await;
            _ = view.update_in(window, |main, window, cx| {
                main.finish_export(result, window, cx);
            });
        }));
        cx.notify();
    }

    fn finish_export(
        &mut self,
        result: Result<Option<&'static str>, MagentaError>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(dialog) = &mut self.export else {
            return;
        };
        dialog.task = None;
        match result {
            Ok(Some(title)) => {
                self.dismiss_export(window, cx);
                window.push_notification(Notification::new().title(title).autohide(true), cx);
            }
            outcome => {
                dialog.error = outcome.err().map(|error| error.presentation());
                if let Screen::Preview(preview) = &dialog.screen {
                    preview.editor.read(cx).focus_handle(cx).focus(window, cx);
                }
                cx.notify();
            }
        }
    }
}

const fn pending_error() -> ErrorPresentation {
    MagentaError::Export {
        source: ExportError::Pending,
    }
    .presentation()
}
