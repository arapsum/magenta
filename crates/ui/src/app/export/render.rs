use super::*;
use crate::components::tabbable_button;
use gpui_kit::{
    assets::IconName as Glyph,
    component::{Disableable as _, input::Editor},
};

impl ExportDialog {
    pub(in crate::app) fn render(
        &self,
        height: gpui_kit::Pixels,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let theme = cx.theme();
        let expanded = !matches!(self.screen, Screen::Options);
        let dialog = v_flex()
            .id("export-dialog")
            .debug_selector(|| "export-dialog".into())
            .track_focus(&self.focus)
            .key_context("ExportDialog")
            .focus_trap("export-trap", &self.focus)
            .on_action(cx.listener(|main, _: &DismissExport, window, cx| {
                main.dismiss_export(window, cx);
            }))
            .on_action(cx.listener(|main, step: &CycleFormat, window, cx| {
                main.cycle_export_format(*step, window, cx);
            }))
            .role(Role::Dialog)
            .aria_label(self.heading())
            .w_full()
            .min_w_0()
            .max_h_full()
            .max_w(px(480.))
            .when(expanded, |dialog| {
                dialog.h_full().max_h(px(532.)).max_w(px(640.))
            })
            .rounded(px(14.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .shadow(crate::components::visual::floating_shadow(cx))
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.header(cx))
            .when_some(self.error, |dialog, error| {
                dialog.child(
                    v_flex()
                        .id("export-error")
                        .debug_selector(|| "export-error".into())
                        .role(Role::Alert)
                        .flex_none()
                        .mx(px(16.))
                        .my(px(4.))
                        .p(px(8.))
                        .rounded(px(7.))
                        .bg(theme.danger.opacity(0.07))
                        .gap(px(3.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(theme.danger)
                        .child(div().font_medium().child(error.title))
                        .child(format!("{} ({})", error.message, error.code)),
                )
            })
            .child(match &self.screen {
                Screen::Options => self.options(height < px(410.), cx),
                Screen::Selection(selection) => {
                    let chat = self
                        .transcript
                        .as_ref()
                        .expect("selection uses a loaded transcript");
                    selection.render(chat, cx)
                }
                Screen::Preview(preview) => self.preview(preview, cx),
            })
            .child(self.actions(cx));
        div()
            .id("export-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(12.))
            .occlude()
            .bg(theme.background.opacity(0.72))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|main, _, window, cx| main.dismiss_export(window, cx)),
            )
            .child(dialog)
            .into_any_element()
    }

    const fn heading(&self) -> &'static str {
        match self.screen {
            Screen::Options => "Export conversation",
            Screen::Selection(_) => "Choose messages",
            Screen::Preview(_) => "Review export",
        }
    }

    fn header(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let (icon, subtitle) = match &self.screen {
            Screen::Options => (Glyph::FileDown, self.title.clone()),
            Screen::Selection(selection) => (
                Glyph::ListChecks,
                format!(
                    "{} of {} saved messages selected",
                    selection.selected.len(),
                    self.message_count()
                ),
            ),
            Screen::Preview(_) => (
                Glyph::Eye,
                format!("{} · {}", format_label(self.format), self.scope_label()),
            ),
        };
        h_flex()
            .gap(px(10.))
            .px(px(16.))
            .py(px(11.))
            .flex_none()
            .items_center()
            .child(
                h_flex()
                    .size(px(36.))
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(px(9.))
                    .bg(theme.magenta.opacity(0.09))
                    .child(Icon::new(icon).size(px(18.)).text_color(theme.magenta)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_semibold()
                            .child(self.heading()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .child(subtitle),
                    ),
            )
            .when(!matches!(self.screen, Screen::Options), |row| {
                row.child(tabbable_button(
                    Button::new("close-export")
                        .ghost()
                        .small()
                        .icon(IconName::Close)
                        .accessibility_label("Close export")
                        .disabled(self.saving())
                        .on_click(
                            cx.listener(|main, _, window, cx| main.dismiss_export(window, cx)),
                        ),
                    !self.saving(),
                ))
            })
            .into_any_element()
    }

    fn options(&self, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let filename = self.suggested_filename();
        let name_selector = format!("export-name-{filename}");
        v_flex()
            .id("export-options")
            .min_h_0()
            .overflow_y_scrollbar()
            .px(px(16.))
            .pb(px(10.))
            .gap(px(10.))
            .child(
                h_flex()
                    .id("export-format")
                    .key_context("ExportFormat")
                    .role(Role::RadioGroup)
                    .aria_label("Format")
                    .gap(px(7.))
                    .flex_none()
                    .items_stretch()
                    .children(
                        [
                            TranscriptFormat::Markdown,
                            TranscriptFormat::Json,
                            TranscriptFormat::Html,
                        ]
                        .map(|format| self.format_button(format, compact, cx)),
                    ),
            )
            .child(self.scope_options(cx))
            .child(
                v_flex()
                    .flex_none()
                    .gap(px(4.))
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(theme.muted_foreground)
                    .child(
                        div()
                            .id("export-filename")
                            .debug_selector(move || name_selector)
                            .truncate()
                            .font_family(theme.mono_font_family.clone())
                            .child(filename),
                    )
                    .child(
                        div()
                            .id("export-data-detail")
                            .debug_selector(|| "export-data-detail".into())
                            .child("Images appear as counts."),
                    ),
            )
            .into_any_element()
    }

    fn scope_options(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let busy = self.task.is_some();
        let selectable = !busy && self.message_count() > 0;
        let selected = self.selected.is_some();
        let (heading, action, title) = if selected {
            ("Selected messages", "Edit selection", "Generic title")
        } else {
            ("Entire conversation", "Choose messages", "Includes title")
        };
        let detail = if self.transcript.is_some() {
            format!("{} · {title}", self.scope_label())
        } else if busy {
            "Loading saved messages…".to_owned()
        } else {
            "Saved messages unavailable".to_owned()
        };
        h_flex()
            .id("export-scope")
            .debug_selector(|| "export-scope".into())
            .flex_none()
            .justify_between()
            .gap(px(7.))
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border)
            .px(px(10.))
            .py(px(8.))
            .child(
                v_flex()
                    .min_w_0()
                    .gap(px(3.))
                    .child(div().text_size(px(13.)).font_medium().child(heading))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(theme.muted_foreground)
                            .child(detail),
                    ),
            )
            .child(tabbable_button(
                action_button("choose-export-messages", action)
                    .outline()
                    .disabled(!selectable)
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.choose_export_messages(window, cx);
                    })),
                selectable,
            ))
            .into_any_element()
    }

    fn preview(&self, preview: &ExportPreview, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let filename = self.suggested_filename();
        let name_selector = format!("export-name-{filename}");
        v_flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .px(px(16.))
            .pb(px(10.))
            .gap(px(8.))
            .child(
                h_flex()
                    .flex_none()
                    .min_w_0()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(
                        div()
                            .id("preview-export-filename")
                            .debug_selector(move || name_selector)
                            .truncate()
                            .font_family(theme.mono_font_family.clone())
                            .child(filename),
                    )
                    .child(div().flex_1())
                    .child(
                        div()
                            .flex_none()
                            .child(format!("{} bytes", preview.source.len())),
                    ),
            )
            .child(
                div()
                    .id("export-source")
                    .debug_selector(|| "export-source".into())
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
                    .rounded(px(9.))
                    .border_1()
                    .border_color(theme.border)
                    .child(
                        Editor::new(&preview.editor)
                            .readonly(true)
                            .aria_label("Exact export text")
                            .bordered(false)
                            .size_full()
                            .text_size(px(12.)),
                    ),
            )
            .child(
                div()
                    .id("export-privacy")
                    .debug_selector(|| "export-privacy".into())
                    .flex_none()
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(theme.muted_foreground)
                    .child("Review the text for private details before sharing."),
            )
            .into_any_element()
    }

    fn actions(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let busy = self.task.is_some();
        let back = if matches!(self.screen, Screen::Options) {
            action_button("cancel-export", "Cancel")
                .on_click(cx.listener(|main, _, window, cx| main.dismiss_export(window, cx)))
        } else {
            action_button("back-export", "Back")
                .on_click(cx.listener(|main, _, window, cx| main.export_options(window, cx)))
        };
        let row = h_flex()
            .id("export-actions")
            .debug_selector(|| "export-actions".into())
            .items_center()
            .border_t_1()
            .border_color(cx.theme().border)
            .px(px(12.))
            .py(px(9.))
            .flex_none()
            .gap(px(6.))
            .child(tabbable_button(
                back.ghost().disabled(self.saving()),
                !self.saving(),
            ))
            .child(div().flex_1());
        match &self.screen {
            Screen::Options => {
                let retry = !busy && self.transcript.is_none();
                let label = if retry {
                    "Retry"
                } else if busy && self.transcript.is_some() {
                    "Preparing preview…"
                } else {
                    "Preview export"
                };
                row.child(tabbable_button(
                    action_button("preview-export", label)
                        .primary()
                        .disabled(busy)
                        .on_click(cx.listener(move |main, _, window, cx| {
                            if retry {
                                main.load_export(window, cx);
                            } else {
                                main.preview_export(window, cx);
                            }
                        })),
                    !busy,
                ))
            }
            Screen::Selection(selection) => {
                let has_selected = !selection.selected.is_empty();
                row.child(tabbable_button(
                    action_button("export-use-all", "Use all")
                        .outline()
                        .accessibility_label(
                            "Use all saved messages and include the conversation title",
                        )
                        .on_click(cx.listener(|main, _, window, cx| {
                            main.apply_export_selection(true, window, cx);
                        })),
                    true,
                ))
                .child(tabbable_button(
                    action_button("export-use-selected", "Use selected")
                        .primary()
                        .disabled(!has_selected)
                        .on_click(cx.listener(|main, _, window, cx| {
                            main.apply_export_selection(false, window, cx);
                        })),
                    has_selected,
                ))
            }
            Screen::Preview(_) => row
                .child(tabbable_button(
                    action_button("copy-export", "Copy")
                        .outline()
                        .icon(IconName::Copy)
                        .disabled(busy)
                        .tooltip("Copy the previewed transcript")
                        .on_click(cx.listener(|main, _, window, cx| {
                            main.export_to(Destination::Clipboard, window, cx);
                        })),
                    !busy,
                ))
                .child(tabbable_button(
                    action_button("save-export", "Save as…")
                        .primary()
                        .icon(Glyph::Download)
                        .disabled(busy)
                        .on_click(cx.listener(|main, _, window, cx| {
                            main.export_to(Destination::File, window, cx);
                        })),
                    !busy,
                )),
        }
        .into_any_element()
    }

    fn format_button(
        &self,
        format: TranscriptFormat,
        compact: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let (id, detail, icon) = match format {
            TranscriptFormat::Markdown => ("export-md", "Plain text", Glyph::FileText),
            TranscriptFormat::Json => ("export-json", "Structured data", Glyph::Braces),
            TranscriptFormat::Html => ("export-html", "Offline web page", Glyph::AppWindow),
        };
        let label = format_label(format);
        let selected = self.format == format;
        let theme = cx.theme();
        let hover = theme.foreground.opacity(0.055);
        v_flex()
            .id(id)
            .debug_selector(move || id.into())
            .role(Role::RadioButton)
            .aria_label(label)
            .aria_toggled(selected.into())
            .flex_1()
            .min_w_0()
            .p(px(8.))
            .gap(px(5.))
            .rounded(px(8.))
            .border_1()
            .border_color(theme.border)
            .when(selected, |item| {
                item.track_focus(&self.format_focus)
                    .bg(theme.magenta.opacity(0.075))
                    .border_color(theme.magenta)
            })
            .when(!selected, |item| item.hover(move |item| item.bg(hover)))
            .cursor_pointer()
            .when(compact, |card| {
                card.items_center()
                    .py(px(6.))
                    .when(selected, |card| card.text_color(theme.magenta))
            })
            .when(!compact, |card| {
                card.child(
                    h_flex()
                        .justify_between()
                        .child(Icon::new(icon).size(px(16.)).text_color(if selected {
                            theme.magenta
                        } else {
                            theme.muted_foreground
                        }))
                        .when(selected, |row| {
                            row.child(
                                Icon::new(IconName::Check)
                                    .xsmall()
                                    .text_color(theme.magenta),
                            )
                        }),
                )
            })
            .child(div().text_size(px(13.)).font_medium().child(label))
            .when(!compact, |card| {
                card.child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .text_color(theme.muted_foreground)
                        .child(detail),
                )
            })
            .on_click(cx.listener(move |main, _, window, cx| {
                main.set_export_format(format, window, cx);
            }))
            .into_any_element()
    }
}

fn action_button(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .small()
        .label(label)
        .debug_selector(move || id.into())
}

const fn format_label(format: TranscriptFormat) -> &'static str {
    match format {
        TranscriptFormat::Markdown => "Markdown",
        TranscriptFormat::Json => "JSON",
        TranscriptFormat::Html => "HTML",
    }
}
