use super::*;
impl PromptComposer {
    pub(super) fn model_picker_details(
        &self,
        model: &ModelDescriptor,
        view: &Entity<Self>,
        tall: bool,
        short: bool,
        cx: &App,
    ) -> impl Styled + IntoElement {
        let available = self
            .models
            .iter()
            .any(|m| m.provider == model.provider && m.id == model.id);
        let efforts = model.available_efforts();
        let unavailable = self
            .model_picker
            .effort
            .as_ref()
            .or(self.effort.as_ref())
            .filter(|level| !efforts.contains(level));
        let description = model
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .filter(|_| !short || unavailable.is_none());
        let show_effort = has_effort_control(model);

        v_flex()
            .id("prompt-model-details")
            .debug_selector(|| "prompt-model-details".into())
            .overflow_y_scrollbar()
            .py(px(if tall { 6. } else { 3. }))
            .gap(px(if tall { 5. } else { 4. }))
            .when(available && tall, |panel| {
                panel.child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(12.))
                        .flex_none()
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .font_semibold()
                                .text_size(px(15.))
                                .child(model.display_name.clone()),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_color(cx.theme().muted_foreground)
                                .child(model.provider.0.clone()),
                        ),
                )
            })
            .when(!available, |panel| {
                panel.child(self.unavailable_model(model, cx))
            })
            .when(available, |details| {
                details.child(
                    h_flex()
                        .debug_selector(|| "prompt-model-limits".into())
                        .gap(px(6.))
                        .child(limit(
                            "Context window",
                            model.limits.context_window_tokens,
                            cx,
                        ))
                        .child(limit("Max output", model.limits.max_output_tokens, cx)),
                )
            })
            .when_some(description, |details, description| {
                details.child(
                    tooltip_label("prompt-model-description", description, cx)
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .when(short, gpui_kit::Styled::truncate)
                        .when(!short, |label| label.line_clamp(3)),
                )
            })
            .when(
                available && (show_effort || unavailable.is_some()),
                |details| {
                    details.child(self.model_picker_efforts(efforts, unavailable, short, view, cx))
                },
            )
    }

    fn unavailable_model(&self, model: &ModelDescriptor, cx: &App) -> impl IntoElement {
        let label = if self.model_catalog_state.is_loaded() {
            "Unavailable model"
        } else if self.model_picker.pending.is_none() && self.active_generation_is_automatic() {
            "Automatic uses"
        } else {
            "Selected model"
        };
        let identifier = model_identifier(model);
        v_flex()
            .flex_none()
            .min_w_0()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(11.))
                    .font_medium()
                    .text_color(cx.theme().warning)
                    .child(label),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(15.))
                    .font_semibold()
                    .child(model.display_name.clone()),
            )
            .child(tooltip_label("prompt-model-id", &identifier, cx).truncate())
    }
}
pub(super) fn model_identifier(model: &ModelDescriptor) -> String {
    let provider = provider_menu_label(&model.provider);
    if model.display_name == model.id.0 {
        provider
    } else {
        format!("{provider} · {}", model.id.0)
    }
}

pub(super) fn tooltip_label(
    id: &'static str,
    text: &str,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let text = SharedString::from(text.to_owned());
    div()
        .id(id)
        .debug_selector(move || id.into())
        .min_w_0()
        .text_size(px(13.))
        .text_color(cx.theme().muted_foreground)
        .tooltip({
            let text = text.clone();
            move |window, cx| Tooltip::new(text.clone()).build(window, cx)
        })
        .child(text)
}

fn limit(label: &'static str, tokens: u64, cx: &App) -> impl IntoElement {
    let mut count = tokens.to_string();
    let len = count.len();
    for offset in (3..len).step_by(3) {
        count.insert(len - offset, ',');
    }
    let value = format!("{count} tokens");
    v_flex()
        .id(label)
        .role(Role::Label)
        .aria_value(format!("{label}, {value}"))
        .flex_1()
        .min_w_0()
        .gap(px(1.))
        .px(px(7.))
        .py(px(5.))
        .rounded(px(5.))
        .border_1()
        .border_color(cx.theme().border)
        .child(
            div()
                .text_size(px(10.))
                .text_color(cx.theme().muted_foreground)
                .child(label),
        )
        .child(
            tooltip_label(label, &value, cx)
                .truncate()
                .font_medium()
                .text_color(cx.theme().foreground),
        )
        .test_support()
}
