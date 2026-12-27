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
use magenta_core::{EffortLevel, ProviderId};

use crate::components::{motion, provider_icon, visual};

use super::{MAX_ATTACHMENTS, PromptComposer, PromptComposerEvent, PromptWorkspacePanel};

mod composer;
mod excerpts;
mod instructions;
mod picker;
mod quotes;
mod text_files;
mod workspace;

impl PromptComposer {
    const fn icon_only(&self) -> bool {
        matches!(self.model_label, super::state::ModelLabel::Icon)
    }
    const fn fit_width(&mut self, narrow: bool, tight: bool) {
        use super::state::ModelLabel;
        self.narrow_layout = narrow;
        if tight != self.icon_only() {
            self.model_label = if tight {
                ModelLabel::Icon
            } else {
                ModelLabel::Full
            };
        }
    }

    fn sync_placeholder(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        // Kit also exports the placeholder to assistive technology. Do not
        // describe an existing draft as an empty field when focus returns.
        let input = self.input.read(cx);
        let hint = if input.text().len() > 0 {
            ""
        } else if self.icon_only() {
            "Ask anything…"
        } else {
            "Ask a question or paste a snippet…"
        };
        if input.presentation().placeholder().as_str() != hint {
            self.input
                .update(cx, |input, cx| input.set_placeholder(hint, window, cx));
        }
    }
}

impl Render for PromptComposer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let _ = &self.subscriptions;
        self.sync_placeholder(window, cx);

        let index = self.quote_card.as_ref().map_or(0, |card| card.index);
        self.show_quote(index, cx);
        let palette_open = self.command_palette_state.is_open();
        let focused = self.editing_quote()
            || self.input.read(cx).focus_handle(cx).is_focused(window)
            || palette_open;
        let blocker = self.submission_blocker(cx);
        let submit_view = cx.entity();
        let generating = self.is_generating();
        let focus = motion::phase(
            "composer-focus",
            focused && !generating,
            motion::FOCUS,
            window,
            cx,
        );
        let backend = crate::settings::active_backend(cx);
        let can_add_attachment =
            backend.accepts_images() && self.attachments.len() < MAX_ATTACHMENTS;
        let narrow_layout = self.narrow_layout;
        let compact_model = self.icon_only();
        let docked = self.placement == super::state::Placement::Dock;
        let layout_view = cx.entity();
        let surface_top = self.model_picker.surface_top.clone();
        let max_width = if self.thread_is_active() {
            px(753.)
        } else {
            px(836.)
        };
        let min_height = if docked {
            106.
        } else if self.thread_is_active()
            || narrow_layout
            || window.viewport_size().height < px(675.)
        {
            100.
        } else {
            126.
        };
        let palette = self.command_palette_element(&submit_view, cx);

        v_flex()
            .w_full()
            .max_w(max_width)
            .mx_auto()
            .items_center()
            .child(
                visual::composer_surface(focus, cx)
                    .when(docked, |v| {
                        v.rounded(px(14.))
                            .bg(cx.theme().tab_bar_segmented)
                            .shadow(visual::inset(cx))
                            .px(px(13.))
                            .py(px(10.))
                    })
                    .when(!docked && !narrow_layout, |v| {
                        if self.thread_is_active() || window.viewport_size().height < px(675.) {
                            v.px(px(16.)).py(px(12.)).rounded(px(14.))
                        } else {
                            v.p(px(17.)).rounded(px(16.))
                        }
                    })
                    .id("prompt-composer-surface")
                    .debug_selector(|| "prompt-composer-surface".into())
                    .on_prepaint(move |bounds, window, cx| {
                        surface_top.set(bounds.top());
                        let narrow = bounds.size.width < px(560.);
                        let tight = bounds.size.width < px(345.);
                        if narrow != narrow_layout || tight != compact_model {
                            layout_view.update(cx, |composer, cx| {
                                composer.fit_width(narrow, tight);
                                cx.notify();
                            });
                            // A native resize can be the last event. Notifications
                            // during prepaint alone may miss the next layout.
                            window.request_animation_frame();
                        }
                    })
                    .relative()
                    .min_h(px(min_height))
                    .justify_between()
                    .child(self.render_input_content(cx))
                    .child(self.footer(
                        submit_view.clone(),
                        generating,
                        blocker,
                        can_add_attachment,
                        window.viewport_size().width >= px(1520.)
                            && !self.narrow_layout
                            && !docked
                            && self.thread_is_active(),
                        cx,
                    ))
                    .when(self.workspace_root.is_some() && !docked, |this| {
                        this.child(self.workspace_rail(submit_view, cx))
                    }),
            )
            .children(destination(backend, cx))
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
