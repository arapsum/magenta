use super::super::state::instructions::{Choice, Status};
use super::*;

impl PromptComposer {
    pub(super) fn instruction_button(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let view = cx.entity();
        let state = &self.instructions;
        let label = if self.is_model_retry() {
            "Instructions off on retry"
        } else {
            state.label()
        };
        let active = self.project_instructions().is_some();
        let trigger = Button::new("project-instructions")
            .debug_selector(|| "project-instructions".into())
            .ghost()
            .compact()
            .icon(Icon::new(gpui_kit::assets::IconName::Pencil))
            .label(label)
            .when(active, |button| button.text_color(cx.theme().magenta))
            .accessibility_label("Edit project instructions")
            .tooltip("Edit project instructions for all chats or just this turn")
            .disabled(
                !self.can_change_project()
                    || self.is_model_retry()
                    || state.status == Status::Loading,
            );
        Popover::new("project-instructions-popover")
            .anchor(Anchor::BottomRight)
            .trigger(trigger)
            .open(state.editor.is_some())
            .on_open_change(cx.listener(|composer, open, window, cx| {
                composer.toggle_instructions(*open, window, cx);
            }))
            .content(move |_, window, cx| view.read(cx).instruction_panel(&view, window, cx))
    }

    fn instruction_panel(&self, view: &Entity<Self>, window: &Window, cx: &App) -> AnyElement {
        let state = &self.instructions;
        let Some(editor) = state.editor.as_ref() else {
            return div().into_any_element();
        };
        let action = |id: &'static str, label: &'static str, choice: Choice| {
            Button::new(id)
                .small()
                .debug_selector(move || id.into())
                .label(label)
                .disabled(self.saving_instructions())
                .on_click(window.listener_for(view, move |composer, _, window, cx| {
                    composer.choose_instructions(choice, window, cx);
                }))
        };
        let project = self
            .workspace_root
            .as_deref()
            .and_then(std::path::Path::file_name)
            .map_or_else(|| "this project".into(), |name| name.to_string_lossy());
        let context = format!(
            "Saved instructions apply to new turns in {project}. Leave blank and save to clear them."
        );
        let failed = state.status == Status::Failed;
        let tokens = magenta_core::estimate_text_tokens(&editor.read(cx).value());
        v_flex()
            .debug_selector(|| "instructions-editor".into())
            .w((window.viewport_size().width - px(52.)).min(px(380.)))
            .p(px(6.))
            .gap(px(10.))
            .text_size(px(13.))
            .child(div().font_semibold().child("Project instructions"))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(context),
            )
            .child(
                Textarea::new(editor)
                    .w_full()
                    .disabled(self.saving_instructions())
                    .aria_label("Project instructions"),
            )
            .when_some(state.error, |panel, error| {
                panel.child(
                    div()
                        .debug_selector(|| "instructions-error".into())
                        .text_color(cx.theme().danger)
                        .child(error),
                )
            })
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("About {tokens} tokens")),
                    )
                    .when(!state.saved.is_empty() && !failed, |row| {
                        row.child(action("instructions-reset", "Use saved", Choice::Reset).ghost())
                    })
                    .child(action("instructions-skip", "Skip this turn", Choice::Skip).ghost()),
            )
            .child(
                h_flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(action("instructions-once", "Use once", Choice::Once).outline())
                    .child(if failed {
                        action("instructions-reload", "Reload", Choice::Reload).primary()
                    } else {
                        action("instructions-save", "Save for project", Choice::Save).primary()
                    }),
            )
            .into_any_element()
    }
}
