use super::*;
use gpui_kit::component::Disableable as _;

impl ExportDialog {
    pub(in crate::app) fn render(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let dialog = v_flex()
            .id("export-dialog")
            .debug_selector(|| "export-dialog".into())
            .track_focus(&self.focus)
            .key_context("ExportDialog")
            .focus_trap("export-trap", &self.focus)
            .on_action(cx.listener(|main, _: &DismissExport, window, cx| {
                main.dismiss_export(window, cx);
            }))
            .on_action(cx.listener(|main, action: &SelectFormat, window, cx| {
                main.set_export_format(action.0, window, cx);
            }))
            .role(Role::Dialog)
            .aria_label("Export conversation")
            .w_full()
            .max_w(px(446.))
            .min_w_0()
            .rounded(px(14.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .shadow(crate::components::visual::floating_shadow(cx))
            .max_h_full()
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                h_flex()
                    .gap(px(10.))
                    .px(px(18.))
                    .pt(px(14.))
                    .pb(px(8.))
                    .flex_none()
                    .child(
                        Icon::new(gpui_kit::assets::IconName::FileDown)
                            .size(px(20.))
                            .text_color(theme.magenta),
                    )
                    .child(
                        v_flex()
                            .min_w_0()
                            .gap(px(3.))
                            .child(
                                div()
                                    .text_size(px(16.))
                                    .font_semibold()
                                    .child("Export conversation"),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(theme.muted_foreground)
                                    .child(self.title.clone()),
                            ),
                    ),
            )
            .child(self.body(cx))
            .child(
                div()
                    .id("export-privacy")
                    .debug_selector(|| "export-privacy".into())
                    .flex_none()
                    .px(px(16.))
                    .pb(px(10.))
                    .pt(px(2.))
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(theme.foreground)
                    .child("Check for private details before sharing."),
            )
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

    fn body(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let filename = self.suggested_filename();
        let name_selector = format!("export-name-{filename}");
        v_flex()
            .id("export-options")
            .min_h_0()
            .overflow_y_scroll()
            .px(px(16.))
            .pb(px(6.))
            .pt(px(3.))
            .gap(px(9.))
            .when_some(self.error, |dialog, error| {
                dialog.child(
                    v_flex()
                        .id("export-error")
                        .debug_selector(|| "export-error".into())
                        .role(Role::Alert)
                        .gap(px(3.))
                        .text_size(px(12.))
                        .text_color(theme.danger)
                        .child(div().font_medium().child(error.title))
                        .child(format!("{} ({})", error.message, error.code)),
                )
            })
            .child(
                h_flex()
                    .id("export-format")
                    .key_context("ExportFormat")
                    .role(Role::RadioGroup)
                    .aria_label("Format")
                    .gap(px(8.))
                    .flex_none()
                    .items_stretch()
                    .child(self.format_button(TranscriptFormat::Markdown, cx))
                    .child(self.format_button(TranscriptFormat::Json, cx)),
            )
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(8.))
                    .text_size(px(12.))
                    .child(div().flex_none().text_color(theme.muted_foreground).child("Suggested name"))
                    .child(div().id("export-filename")
                        .debug_selector(move || name_selector)
                        .min_w_0().truncate().child(filename)),
            )
            .child(
                div().flex_none().text_size(px(12.)).line_height(px(17.))
                    .text_color(theme.muted_foreground)
                    .child("Includes saved messages and image counts. Excludes drafts, image files and tool activity."),
            )
            .into_any_element()
    }

    fn actions(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let busy = self.task.is_some();
        h_flex()
            .items_center()
            .border_t_1()
            .border_color(cx.theme().border)
            .px(px(14.))
            .py(px(10.))
            .flex_none()
            .gap(px(6.))
            .child(
                Button::new("cancel-export")
                    .ghost()
                    .small()
                    .label("Cancel")
                    .disabled(busy)
                    .debug_selector(|| "cancel-export".into())
                    .on_click(cx.listener(|main, _, window, cx| main.dismiss_export(window, cx))),
            )
            .child(div().flex_1())
            .child(
                Button::new("copy-export")
                    .outline()
                    .small()
                    .icon(IconName::Copy)
                    .label("Copy")
                    .disabled(busy)
                    .debug_selector(|| "copy-export".into())
                    .tooltip("Copy the entire transcript")
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.export_to(Destination::Clipboard, window, cx);
                    })),
            )
            .child(
                Button::new("save-export")
                    .primary()
                    .small()
                    .icon(Icon::new(gpui_kit::assets::IconName::Download))
                    .label("Save as…")
                    .disabled(busy)
                    .debug_selector(|| "save-export".into())
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.export_to(Destination::File, window, cx);
                    })),
            )
            .into_any_element()
    }

    fn format_button(&self, format: TranscriptFormat, cx: &Context<'_, MainView>) -> AnyElement {
        let (id, label, detail) = match format {
            TranscriptFormat::Markdown => ("export-md", "Markdown", "For reading"),
            TranscriptFormat::Json => ("export-json", "JSON", "For scripts"),
        };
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
            .p(px(9.))
            .gap(px(6.))
            .rounded(px(9.))
            .border_1()
            .border_color(theme.border)
            .when(selected, |item| {
                item.track_focus(&self.format_focus)
                    .bg(theme.magenta.opacity(0.075))
                    .border_color(theme.magenta)
            })
            .when(!selected, |item| item.hover(move |item| item.bg(hover)))
            .cursor_pointer()
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        (match format {
                            TranscriptFormat::Markdown => Icon::new(IconName::FileText),
                            TranscriptFormat::Json => Icon::new(gpui_kit::assets::IconName::Braces),
                        })
                        .size(px(17.))
                        .text_color(if selected {
                            theme.magenta
                        } else {
                            theme.muted_foreground
                        }),
                    )
                    .when(selected, |row| {
                        row.child(
                            Icon::new(IconName::Check)
                                .xsmall()
                                .text_color(theme.magenta),
                        )
                    }),
            )
            .child(div().text_size(px(13.)).font_medium().child(label))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child(detail),
            )
            .on_click(cx.listener(move |main, _, window, cx| {
                main.set_export_format(format, window, cx);
            }))
            .into_any_element()
    }
}
