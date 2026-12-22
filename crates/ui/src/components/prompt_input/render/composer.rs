use super::*;
use crate::components::visual::tabbable_button;
use gpui_kit::{Role, StatefulInteractiveElement as _};

impl PromptComposer {
    pub(super) fn render_input_content(&self, cx: &Context<'_, Self>) -> AnyElement {
        let view = cx.entity();

        v_flex()
            .debug_selector(|| "prompt-input-content".into())
            .w_full()
            .min_h_0()
            .gap(px(7.))
            .when_some(self.inline_error(), |this, error| {
                this.child(
                    h_flex()
                        .id("prompt-inline-error")
                        .role(Role::Alert)
                        .aria_label(format!("{}. {}", error.title, error.message))
                        .items_start()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .text_color(cx.theme().danger)
                        .child(Icon::new(IconName::CircleX).xsmall())
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .whitespace_normal()
                                .gap(px(2.))
                                .child(div().font_medium().child(error.title))
                                .child(div().child(error.message)),
                        ),
                )
            })
            .when_some(self.blocking_error(), |this, error| {
                this.child(
                    h_flex()
                        .id("prompt-blocking-error")
                        .role(Role::Status)
                        .aria_label(format!("{}. {}", error.title, error.message))
                        .items_start()
                        .gap(px(6.))
                        .text_size(px(12.))
                        .text_color(cx.theme().warning)
                        .child(Icon::new(IconName::CircleX).xsmall())
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .whitespace_normal()
                                .gap(px(2.))
                                .child(div().font_medium().child(error.title))
                                .child(div().child(error.message)),
                        ),
                )
            })
            .when(self.is_model_retry(), |this| {
                let cancel = view.clone();
                this.child(
                    h_flex()
                        .gap(px(8.))
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child("Choose a model to retry the original message.")
                        .child(
                            Button::new("cancel-model-retry")
                                .ghost()
                                .compact()
                                .label("Cancel retry")
                                .on_click(move |_, _, cx| {
                                    cancel.update(cx, Self::clear_model_retry);
                                }),
                        ),
                )
            })
            .when(self.selected_command.is_some(), |this| {
                this.child(h_flex().w_full().child(self.command_chip(&view, cx)))
            })
            .when(!self.attachments.is_empty(), |this| {
                this.child(self.attachment_strip(cx))
            })
            .when(!self.is_model_retry(), |this| {
                this.children(self.project_excerpt_strip(cx))
            })
            .children(self.text_file_review(cx))
            .when(
                self.text_file_picker.is_none() && !self.preview_source.is_empty(),
                |this| this.child(self.code_preview(cx)),
            )
            .child(
                Textarea::new(&self.input)
                    .appearance(false)
                    .bordered(false)
                    .aria_label("Chat message composer")
                    .w_full()
                    .flex_1()
                    .min_h(px(if self.thread_is_active() || self.narrow_layout {
                        34.
                    } else {
                        66.
                    }))
                    .p_0()
                    .text_size(px(15.))
                    .line_height(px(22.)),
            )
            .into_any_element()
    }

    pub(crate) fn workspace_button(
        &self,
        view: Entity<Self>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let label = self.workspace_root.as_ref().map_or_else(
            || "Attach project".to_owned(),
            |root| {
                root.file_name()
                    .unwrap_or(root.as_os_str())
                    .to_string_lossy()
                    .into_owned()
            },
        );
        let tooltip = self.workspace_root.as_ref().map_or_else(
            || "Let Magenta read files and propose changes in a folder".to_owned(),
            |root| format!("Change project · {}", root.display()),
        );
        let available = self.can_change_project() && self.agent_capability.available();
        let button = Button::new("prompt-workspace")
            .debug_selector(|| "prompt-workspace".into())
            .disabled(!available)
            .min_w_0()
            .ghost()
            .compact()
            .h(px(30.))
            .px(px(8.))
            .rounded(px(8.))
            .border_1()
            .border_color(cx.theme().transparent)
            .bg(cx.theme().transparent)
            .icon(IconName::FolderOpen)
            .accessibility_label(self.workspace_root.as_ref().map_or_else(
                || label.clone(),
                |root| format!("Change project, {}", root.display()),
            ))
            .when(
                self.workspace_root.is_some() || !self.narrow_layout,
                |button| {
                    button.child(
                        div()
                            .min_w_0()
                            .max_w(px(if self.narrow_layout { 128. } else { 180. }))
                            .truncate()
                            .child(label),
                    )
                },
            )
            .tooltip(tooltip)
            .on_click(move |_, window, cx| {
                view.update(cx, |composer, cx| composer.choose_workspace(window, cx));
            });
        tabbable_button(button, available).into_any_element()
    }

    fn attachment_strip(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity();

        h_flex()
            .h(px(36.))
            .gap(px(7.))
            .children(self.attachments.iter().map(|attachment| {
                let attachment_id = attachment.id;
                let remove_path = attachment.path.clone();
                let image_path = attachment.path.clone();
                let name = attachment.name.clone();
                let remove_view = view.clone();

                div()
                    .id(("prompt-attachment", attachment_id))
                    .relative()
                    .size(px(34.))
                    .overflow_hidden()
                    .rounded(px(7.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        img(image_path)
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                            .with_fallback(|| {
                                div()
                                    .size_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(Icon::new(IconName::GalleryVerticalEnd).xsmall())
                                    .into_any_element()
                            }),
                    )
                    .child(
                        Button::new(("remove-prompt-attachment", attachment_id))
                            .ghost()
                            .accessibility_id(format!("remove-attachment-{name}"))
                            .accessibility_label(format!("Remove attachment {name}"))
                            .tooltip(format!("Remove {name}"))
                            .absolute()
                            .top(px(1.))
                            .right(px(1.))
                            .size(px(15.))
                            .p_0()
                            .rounded_full()
                            .bg(cx.theme().background.opacity(0.86))
                            .icon(IconName::CircleX)
                            .on_click(move |_, _, cx| {
                                remove_view.update(cx, |composer, cx| {
                                    composer.remove_attachment(&remove_path, cx);
                                });
                            })
                            .map(|button| tabbable_button(button, true)),
                    )
            }))
    }
}
