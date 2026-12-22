mod render;

use super::*;
use crate::{ErrorPresentation, MagentaError, notification_for_error};
use gpui_kit::{
    ClipboardItem,
    component::{WindowExt as _, notification::Notification},
};
use magenta_application::{ExportError, TranscriptFormat};

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
pub(super) struct OpenExport;

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct DismissExport;

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
struct SelectFormat(TranscriptFormat);

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    #[cfg(target_os = "macos")]
    let shortcut = "cmd-shift-s";
    #[cfg(not(target_os = "macos"))]
    let shortcut = "ctrl-shift-s";
    cx.bind_keys([
        KeyBinding::new(shortcut, OpenExport, None),
        KeyBinding::new("escape", DismissExport, Some("ExportDialog")),
        KeyBinding::new(
            "left",
            SelectFormat(TranscriptFormat::Markdown),
            Some("ExportFormat"),
        ),
        KeyBinding::new(
            "right",
            SelectFormat(TranscriptFormat::Json),
            Some("ExportFormat"),
        ),
    ]);
}

pub(super) struct ExportDialog {
    id: ConversationId,
    title: String,
    format: TranscriptFormat,
    focus: FocusHandle,
    format_focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    task: Option<Task<()>>,
    error: Option<ErrorPresentation>,
}

#[derive(Clone, Copy)]
enum Destination {
    Clipboard,
    File,
}

enum Outcome {
    Copied(String),
    Saved,
    Canceled,
}

impl MainView {
    pub(super) fn open_export(
        &mut self,
        id: ConversationId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.export.is_some()
            || self.library.is_some()
            || self.has_review_or_notes()
            || self.comparison.is_some()
            || self.pending_deletion.is_some()
            || self.finder_open.is_open()
            || !self.can_edit_history()
        {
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
        let return_focus = window.focused(cx);
        let format_focus = cx.focus_handle().tab_index(0).tab_stop(true);
        format_focus.focus(window, cx);
        self.export = Some(ExportDialog {
            id,
            title,
            format: TranscriptFormat::Markdown,
            focus: cx.focus_handle(),
            format_focus,
            return_focus,
            task: None,
            error: None,
        });
        cx.notify();
    }

    fn set_export_format(
        &mut self,
        format: TranscriptFormat,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(dialog) = &mut self.export
            && dialog.task.is_none()
        {
            dialog.format = format;
            dialog.format_focus.focus(window, cx);
            dialog.error = None;
            cx.notify();
        }
    }

    fn dismiss_export(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self
            .export
            .as_ref()
            .is_some_and(|dialog| dialog.task.is_some())
        {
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

    fn export_to(&mut self, destination: Destination, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(dialog) = &mut self.export else {
            return;
        };
        if dialog.task.is_some() {
            return;
        }
        let id = dialog.id;
        if self.response_runs.has_unfinalized_for(Some(id)) {
            dialog.error = Some(
                MagentaError::Export {
                    source: ExportError::Pending,
                }
                .presentation(),
            );
            cx.notify();
            return;
        }
        let format = dialog.format;
        let picker = matches!(destination, Destination::File).then(|| {
            let name = format!("magenta-chat-{}.{}", id.0, format.extension());
            let folder = std::env::home_dir().unwrap_or_default();
            cx.prompt_for_new_path(&folder, Some(&name))
        });
        let history = self.history.clone();
        dialog.error = None;
        dialog.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = async {
                let path = if let Some(picker) = picker {
                    match picker.await {
                        Ok(Ok(Some(path))) => Some(path),
                        Ok(Ok(None)) | Err(_) => return Ok(Outcome::Canceled),
                        Ok(Err(source)) => return Err(MagentaError::ExportPicker { source }),
                    }
                } else {
                    None
                };
                window
                    .background_executor()
                    .spawn(async move {
                        let transcript = history.transcript(id).await?;
                        path.map_or_else(
                            || format.render(&transcript).map(Outcome::Copied),
                            |path| format.save(&transcript, &path).map(|()| Outcome::Saved),
                        )
                    })
                    .await
                    .map_err(|source| MagentaError::Export { source })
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
        result: Result<Outcome, MagentaError>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(dialog) = &mut self.export else {
            return;
        };
        dialog.task = None;
        // Wayland can silently discard a write after the window loses focus.
        // Avoid overwriting clipboard changes made in another app, too.
        let result = match result {
            Ok(Outcome::Copied(_)) if !window.is_window_active() => Err(MagentaError::ExportFocus),
            other => other,
        };
        let title = match result {
            Ok(Outcome::Copied(text)) => {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                "Transcript copied"
            }
            Ok(Outcome::Saved) => "Transcript saved",
            outcome => {
                dialog.error = outcome.err().map(|error| error.presentation());
                dialog.format_focus.focus(window, cx);
                cx.notify();
                return;
            }
        };
        self.dismiss_export(window, cx);
        window.push_notification(Notification::new().title(title).autohide(true), cx);
    }
}
