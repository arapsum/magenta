use gpui_kit::{Role, StatefulInteractiveElement as _};

use super::*;
use crate::components::{prompt_input::state::text_files::TextFilePicker, tabbable_button};

impl PromptComposer {
    pub(super) fn text_file_review(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        match self.text_file_picker.as_ref()? {
            TextFilePicker::Choosing { .. } => Some(
                div()
                    .id("prompt-text-file-loading")
                    .role(Role::Status)
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child("Choosing a text file…")
                    .into_any_element(),
            ),
            TextFilePicker::Preview(preview) => {
                let theme = cx.theme();
                Some(v_flex()
                    .id("prompt-text-file-review")
                    .debug_selector(|| "prompt-text-file-review".into())
                    .aria_label("Review text file before inserting")
                    .w_full()
                    .min_w_0()
                    .gap(px(8.))
                    .p(px(10.))
                    .rounded(px(10.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.background.opacity(0.65))
                    .on_key_down(cx.listener(|composer, event: &gpui_kit::KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            cx.stop_propagation();
                            composer.cancel_text_file(window, cx);
                        }
                    }))
                    .child(h_flex()
                        .min_w_0()
                        .gap(px(7.))
                        .child(Icon::new(IconName::FileText).small())
                        .child(div().flex_1().min_w_0().truncate().text_size(px(13.)).font_semibold()
                            .child(preview.file.name().to_owned()))
                        .child(div().flex_none().text_size(px(11.)).text_color(theme.muted_foreground)
                            .child(format!("{} bytes", preview.file.text().len()))))
                    .child(div().text_size(px(12.)).text_color(theme.muted_foreground)
                        .child("Review the file for sensitive text. Sending the inserted text shares it with the selected provider and saves it in chat history."))
                    .child(Textarea::new(&preview.input)
                        .accessibility_id("prompt-text-file-preview")
                        .aria_label(format!("Contents of {}", preview.file.name()))
                        .readonly(true)
                        .w_full()
                        .h(px(104.))
                        .font_family(theme.mono_font_family.clone())
                        .text_size(px(12.)))
                    .child(Self::text_file_actions(cx))
                    .into_any_element())
            }
        }
    }

    fn text_file_actions(cx: &Context<'_, Self>) -> impl IntoElement {
        let cancel = Button::new("prompt-text-file-cancel")
            .debug_selector(|| "prompt-text-file-cancel".into())
            .ghost()
            .compact()
            .label("Cancel")
            .on_click(cx.listener(|composer, _, window, cx| composer.cancel_text_file(window, cx)));
        let insert = Button::new("prompt-text-file-insert")
            .debug_selector(|| "prompt-text-file-insert".into())
            .primary()
            .compact()
            .label("Insert as text")
            .on_click(cx.listener(|composer, _, window, cx| composer.insert_text_file(window, cx)));
        h_flex()
            .justify_end()
            .flex_wrap()
            .gap(px(7.))
            .child(tabbable_button(cancel, true))
            .child(tabbable_button(insert, true))
    }
}
