use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, ElementExt as _, Icon, IconName, Sizable as _,
    StyledExt as _,
    button::{Button, ButtonVariants},
    clipboard::Clipboard,
    h_flex,
    input::Textarea,
    popover::{Popover, PopoverState},
    text::{TextView, TextViewStyle},
    v_flex,
};
use gpui_kit::{
    Anchor, AnyElement, App, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    ObjectFit, ParentElement as _, Render, SharedString, Styled as _, StyledImage as _, Window,
    div, img, prelude::FluentBuilder as _, px, rems,
};
use magenta_core::{EffortLevel, ModelDescriptor, ProviderId};

use crate::components::provider_icon;

use super::{MAX_ATTACHMENTS, PromptComposer, PromptComposerEvent, PromptWorkspacePanel};

mod composer;
mod excerpts;
mod instructions;
mod picker;
mod text_files;
mod workspace;

impl Render for PromptComposer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let _ = &self.subscriptions;

        let palette_open = self.command_palette_state.is_open();
        let focused = self.input.read(cx).focus_handle(cx).is_focused(window) || palette_open;
        let ready = self.is_ready(cx) && !self.is_generating();
        let submit_view = cx.entity();
        let generating = self.is_generating();
        let show_project = self.agent_capability.available() || self.workspace_root.is_some();
        let backend = crate::settings::active_backend(cx);
        let can_add_attachment =
            backend.accepts_images() && self.attachments.len() < MAX_ATTACHMENTS;
        let has_extras = self.inline_error().is_some()
            || self.blocking_error().is_some()
            || self.is_model_retry()
            || self.selected_command.is_some()
            || !self.attachments.is_empty()
            || !self.project_excerpts.is_empty()
            || self.project_excerpt_task.is_some()
            || self.text_file_picker.is_some()
            || !self.preview_source.is_empty();
        let has_text = !self.input.read(cx).value().is_empty();
        let narrow_layout = self.narrow_layout;
        let layout_view = cx.entity();
        let expanded = has_extras || has_text || narrow_layout;
        let max_width = if self.thread_is_active() {
            px(736.)
        } else {
            px(660.)
        };
        let surface_radius = px(18.);
        let surface_padding = if expanded { px(14.) } else { px(10.) };
        let border_color = if focused && !generating {
            cx.theme().ring.opacity(0.65)
        } else {
            cx.theme().input.opacity(0.72)
        };
        let palette = self.command_palette_element(&submit_view, cx);

        v_flex()
            .w_full()
            .max_w(max_width)
            .mx_auto()
            .items_center()
            .child(
                v_flex()
                    .id("prompt-composer-surface")
                    .debug_selector(|| "prompt-composer-surface".into())
                    .on_prepaint(move |bounds, _, cx| {
                        let narrow = bounds.size.width < px(520.);
                        if narrow != narrow_layout {
                            layout_view.update(cx, |composer, cx| {
                                composer.narrow_layout = narrow;
                                cx.notify();
                            });
                        }
                    })
                    .relative()
                    .w_full()
                    .p(surface_padding)
                    .rounded(surface_radius)
                    .border_1()
                    .border_color(border_color)
                    .bg(super::super::visual::surface(
                        super::super::visual::SurfaceLevel::Floating,
                        cx,
                    ))
                    .shadow(super::super::visual::floating_shadow(cx))
                    .when(!expanded, |this| {
                        this.child(self.compact_row(
                            submit_view.clone(),
                            generating,
                            ready,
                            can_add_attachment,
                            cx,
                        ))
                    })
                    .when(expanded, |this| {
                        this.child(
                            v_flex()
                                .w_full()
                                .min_h(px(80.))
                                .gap(px(12.))
                                .justify_between()
                                .child(self.render_input_content(cx))
                                .child(self.footer(
                                    submit_view.clone(),
                                    generating,
                                    ready,
                                    can_add_attachment,
                                    cx,
                                )),
                        )
                    }),
            )
            .children(destination(backend, cx))
            .when(show_project, |this| {
                this.child(self.workspace_rail(submit_view.clone(), cx))
            })
            .when_some(palette, |this, palette| {
                this.child(div().w_full().mt(px(5.)).child(palette))
            })
    }
}

fn provider_menu_label(provider: &ProviderId) -> String {
    let id = provider.0.to_ascii_lowercase();
    if id.starts_with("openai") {
        "OpenAI".to_owned()
    } else if id.starts_with("anthropic") || id.starts_with("claude") {
        "Anthropic".to_owned()
    } else if id == "ollama" {
        "Ollama · Local".to_owned()
    } else if id.starts_with("google") || id.starts_with("gemini") {
        "Gemini".to_owned()
    } else {
        provider.0.clone()
    }
}

fn picker_heading(label: &'static str, cx: &App) -> AnyElement {
    div()
        .h(px(28.))
        .px(px(9.))
        .flex()
        .items_center()
        .text_size(px(10.))
        .font_semibold()
        .text_color(cx.theme().muted_foreground)
        .child(label)
        .into_any_element()
}

const fn effort_description(effort: &EffortLevel) -> &'static str {
    match effort {
        EffortLevel::None | EffortLevel::Minimal => "Fastest",
        EffortLevel::Low => "Quick",
        EffortLevel::Medium => "Balanced",
        EffortLevel::High => "Deeper",
        EffortLevel::XHigh | EffortLevel::Max => "Deepest",
        EffortLevel::Custom { .. } => "Custom",
    }
}

fn destination(backend: magenta_core::ChatBackend, cx: &App) -> Option<AnyElement> {
    let pending = crate::settings::provider_restart_pending(cx);
    if backend == magenta_core::ChatBackend::OpenAi && !pending {
        return None;
    }
    let label = crate::backend::label(backend);
    Some(
        div()
            .debug_selector(|| "chat-destination".into())
            .mt(px(4.))
            .text_size(px(11.))
            .text_color(cx.theme().muted_foreground)
            .child(if pending {
                format!("{label} until restart")
            } else {
                label.to_owned()
            })
            .into_any_element(),
    )
}
