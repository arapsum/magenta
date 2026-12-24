mod delimited;
mod markdown;
mod table;

use std::ops::Range;

use gpui_kit::{FocusHandle, WeakEntity};

use super::*;
use crate::components::visual::tabbable_button;

const MAX_MARKDOWN_BYTES: usize = 256 * 1024;
const MAX_DATA_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy)]
pub(super) enum PreviewKind {
    Markdown,
    Table(char),
}

impl PreviewKind {
    pub(super) fn for_path(path: &str) -> Option<Self> {
        let extension = Path::new(path).extension()?.to_str()?;
        if extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown") {
            Some(Self::Markdown)
        } else if extension.eq_ignore_ascii_case("csv") {
            Some(Self::Table(','))
        } else if extension.eq_ignore_ascii_case("tsv") {
            Some(Self::Table('\t'))
        } else {
            None
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Markdown => "Preview",
            Self::Table(_) => "Table",
        }
    }

    pub(super) fn prepare(self, source: &str) -> PreparedPreview {
        match self {
            Self::Markdown if source.len() > MAX_MARKDOWN_BYTES => PreparedPreview::Unavailable(
                "Markdown previews support files up to 256 KiB. Open Source to read this document.",
            ),
            Self::Markdown => PreparedPreview::Markdown,
            Self::Table(_) if source.len() > MAX_DATA_BYTES => {
                PreparedPreview::Unavailable("Table previews support files up to 1 MiB.")
            }
            Self::Table(delimiter) => PreparedPreview::Table(delimited::parse(source, delimiter)),
        }
    }
}

pub(super) enum PreparedPreview {
    Markdown,
    Table(Result<delimited::DelimitedTable, delimited::TableError>),
    Unavailable(&'static str),
}

pub(super) enum FilePreview {
    Markdown(Entity<markdown::MarkdownViewer>),
    Table(Entity<table::DataViewer>),
    Unavailable(&'static str),
}

impl FilePreview {
    pub(super) fn render(&self, cx: &App) -> AnyElement {
        match self {
            Self::Markdown(markdown) => markdown.clone().into_any_element(),
            Self::Table(table) => table.clone().into_any_element(),
            Self::Unavailable(message) => notice(*message, cx),
        }
    }

    pub(super) fn focus(&self, cx: &App) -> Option<FocusHandle> {
        match self {
            Self::Markdown(markdown) => Some(markdown.read(cx).focus(cx)),
            Self::Table(table) => Some(table.read(cx).focus().clone()),
            Self::Unavailable(_) => None,
        }
    }
}

impl WorkbenchTab {
    pub(super) fn install_document(
        &mut self,
        document: &WorkspaceDocument,
        preview: Option<PreparedPreview>,
        window: &mut Window,
        cx: &mut Context<'_, AgentWorkbench>,
    ) {
        apply_document(&self.editor, document, window, cx);
        if let Some(prepared) = preview {
            self.set_preview(prepared, &document.content, cx.entity().downgrade(), cx);
        }
    }

    fn set_preview(
        &mut self,
        prepared: PreparedPreview,
        source: &str,
        workbench: WeakEntity<AgentWorkbench>,
        cx: &mut Context<'_, AgentWorkbench>,
    ) {
        self.preview =
            Some(match (prepared, self.preview.take()) {
                (PreparedPreview::Markdown, Some(FilePreview::Markdown(markdown))) => {
                    markdown.update(cx, |markdown, cx| markdown.replace_source(source, cx));
                    FilePreview::Markdown(markdown)
                }
                (PreparedPreview::Markdown, _) => FilePreview::Markdown(cx.new(|cx| {
                    markdown::MarkdownViewer::new(workbench, self.path.clone(), source, cx)
                })),
                (PreparedPreview::Table(data), Some(FilePreview::Table(table))) => {
                    table.update(cx, |table, cx| {
                        table.update_table(data);
                        cx.notify();
                    });
                    FilePreview::Table(table)
                }
                (PreparedPreview::Table(data), _) => {
                    FilePreview::Table(cx.new(|cx| table::DataViewer::new(data, cx)))
                }
                (PreparedPreview::Unavailable(message), _) => FilePreview::Unavailable(message),
            });
    }

    pub(super) fn preview_button(&self, view: &Entity<AgentWorkbench>) -> Option<impl IntoElement> {
        if self.state != TabLoadState::Ready || self.preview.is_none() {
            return None;
        }
        let kind = PreviewKind::for_path(&self.path)?;
        let source = self.mode == WorkbenchViewMode::Preview;
        let (label, next) = if source {
            ("Source", WorkbenchViewMode::File)
        } else {
            (kind.label(), WorkbenchViewMode::Preview)
        };
        let view = view.clone();
        let path = self.path.clone();
        Some(tabbable_button(
            Button::new("toggle-file-preview")
                .debug_selector(|| "toggle-file-preview".into())
                .secondary()
                .xsmall()
                .label(label)
                .tooltip(if source {
                    "Show file source"
                } else {
                    "Show rendered file preview"
                })
                .on_click(move |_, window, cx| {
                    view.update(cx, |workbench, cx| {
                        if workbench.active_path.as_ref() == Some(&path) {
                            workbench.set_view_mode(next, window, cx);
                        }
                    });
                }),
            true,
        ))
    }
}

fn notice(message: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .id("file-preview-notice")
        .debug_selector(|| "file-preview-notice".into())
        .role(gpui_kit::Role::Status)
        .p(px(12.))
        .text_size(px(13.))
        .text_color(cx.theme().muted_foreground)
        .child(message.into())
        .into_any_element()
}
