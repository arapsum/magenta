use super::*;
use crate::components::{
    prompt_input::state::model_picker::ModelOption, visual::FloatingSurface as _,
};
use gpui_kit::{
    Role, StatefulInteractiveElement as _, Styled,
    component::{input::Input, scroll::ScrollableElement as _, tooltip::Tooltip},
};
use magenta_core::ModelDescriptor;

const PICKER_SEARCH_HEIGHT: f32 = 49.;

fn checkmark(cx: &App) -> Icon {
    Icon::new(IconName::Check)
        .size(px(15.))
        .text_color(cx.theme().magenta)
}

impl PromptComposer {
    pub(crate) fn model_selector(&self, view: Entity<Self>, cx: &App) -> AnyElement {
        let efforts = self
            .model
            .as_ref()
            .map_or(&[][..], |model| model.supported_efforts.as_slice());
        let show_effort = !matches!(efforts, [] | [EffortLevel::None]);
        let model_label: SharedString = self.model.as_ref().map_or_else(
            || "Choose model".into(),
            |model| model.display_name.clone().into(),
        );
        let effort_label: SharedString = self.effort.as_ref().map_or_else(
            || "Effort".into(),
            |effort| effort.label().to_owned().into(),
        );
        let selected_provider = self.model.as_ref().map_or_else(
            || provider_icon(None),
            |model| provider_icon(Some(&model.provider)),
        );
        let trigger = Button::new("prompt-model")
            .ghost()
            .track_focus(&self.model_picker.trigger)
            .accessibility_id("prompt-model-and-effort-selector")
            .accessibility_label(if show_effort {
                format!("Model, {model_label}. Effort, {effort_label}")
            } else {
                format!("Model, {model_label}")
            })
            .debug_selector(|| "prompt-model-selector".into())
            .tooltip(model_label.clone())
            .h(px(32.))
            .min_w_0()
            .max_w_full()
            .px(px(if self.narrow_layout { 5. } else { 10. }))
            .gap(px(if self.narrow_layout { 4. } else { 7. }))
            .rounded(px(6.))
            .border_1()
            .border_color(cx.theme().transparent)
            .bg(cx.theme().foreground.opacity(0.045))
            .child(selected_provider.size(visual::TOOL_ICON))
            .child(
                div()
                    .min_w_0()
                    .text_size(px(13.))
                    .font_medium()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(model_label),
            )
            .when(show_effort, |this| {
                this.child(
                    div()
                        .flex_none()
                        .max_w(px(if self.narrow_layout { 60. } else { 78. }))
                        .truncate()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(effort_label),
                )
            })
            .child(
                Icon::new(IconName::ChevronDown)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            );

        let open_view = view.downgrade();
        Popover::new("prompt-model-picker")
            .anchor(Anchor::BottomRight)
            // The popover wrapper participates in footer layout. Let it
            // shrink before the 32 px Send target loses its inset.
            .trigger_style(
                gpui_kit::StyleRefinement::default()
                    .min_w_0()
                    .max_w(px(240.)),
            )
            .trigger(trigger)
            .track_focus(&self.model_picker.search.focus_handle(cx))
            .appearance(false)
            .on_open_change(move |open, window, cx| {
                if *open {
                    _ = open_view.update(cx, |composer, cx| {
                        composer.model_picker.reset(window, cx);
                        cx.notify();
                    });
                }
            })
            .content(move |state, window, cx| {
                let focus = state.focus_handle(cx);
                let popover = cx.weak_entity();
                window.use_keyed_state("prompt-model-focus-out", cx, |window, cx| {
                    window.on_focus_out(&focus, cx, move |_, window, cx| {
                        _ = popover.update(cx, |state, cx| state.dismiss(window, cx));
                    })
                });
                view.read(cx).model_picker_surface(&view, window, cx)
            })
            .into_any_element()
    }

    #[cfg(test)]
    pub(crate) fn focus_model_selector(&self, window: &mut Window, cx: &mut App) {
        self.model_picker.trigger.focus(window, cx);
    }

    fn model_picker_surface(
        &self,
        view: &Entity<Self>,
        window: &Window,
        cx: &Context<'_, PopoverState>,
    ) -> AnyElement {
        let popover = cx.entity();
        let viewport = window.viewport_size();
        let width =
            (viewport.width - px(28.)).min(px(if self.model.is_some() { 536. } else { 320. }));
        let height = (viewport.height - px(32.)).min(px(420.));
        let compact = width < px(432.);
        let body_height = (height - px(PICKER_SEARCH_HEIGHT + 2.)).max(px(0.));
        let list_height = if compact && self.model.is_some() {
            (body_height * 0.42).min(px(148.))
        } else {
            body_height
        };

        v_flex()
            .id("prompt-model-picker-surface")
            .debug_selector(|| "prompt-model-picker-surface".into())
            .key_context("PromptModelPicker")
            .on_action(window.listener_for(view, |composer, &action, _, cx| {
                composer.on_model_picker_action(action, cx);
            }))
            .w(width)
            .max_h(height)
            .overflow_hidden()
            .floating_menu(cx)
            .child(
                div()
                    .debug_selector(|| "prompt-model-search".into())
                    .w_full()
                    .h(px(PICKER_SEARCH_HEIGHT))
                    .flex_none()
                    .px(px(9.))
                    .py(px(8.))
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        Input::new(&self.model_picker.search)
                            .accessibility_id("prompt-model-search")
                            .aria_label("Search models by name or ID")
                            .role(Role::SearchInput)
                            .prefix(Icon::new(IconName::Search).xsmall())
                            .cleanable(true)
                            .h(px(32.))
                            .w_full(),
                    ),
            )
            .child(
                div()
                    .flex()
                    .min_h_0()
                    .max_h(body_height)
                    .items_stretch()
                    .when(compact, Styled::flex_col)
                    .child(
                        self.model_picker_list(view, window, cx)
                            .flex_none()
                            .max_h(list_height)
                            .when(!compact, |list| list.w(width * 0.46)),
                    )
                    .when_some(self.model.as_ref(), |body, model| {
                        body.child(
                            self.model_picker_details(model, view, &popover, cx)
                                .flex_1()
                                .min_h_0()
                                .min_w_0()
                                .max_h(body_height)
                                .when(compact, Styled::border_t_1)
                                .when(!compact, Styled::border_l_1)
                                .border_color(cx.theme().border)
                                .bg(cx.theme().muted.opacity(0.26)),
                        )
                    }),
            )
            .map(|panel| motion::menu("model-picker-reveal", panel))
            .into_any_element()
    }

    fn model_picker_list(
        &self,
        view: &Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> impl Styled + IntoElement {
        let query = self.model_picker.query(cx);
        let options = self.model_picker_options(&query);
        let active = self.model_picker.highlighted(&options, !query.is_empty());
        let focused = self.model_picker.search.focus_handle(cx).is_focused(window);
        let empty = options.is_empty();
        v_flex()
            .id("prompt-model-list")
            .debug_selector(|| "prompt-model-list".into())
            .track_scroll(&self.model_picker.scroll)
            .overflow_y_scroll()
            .p(px(7.))
            .gap(px(2.))
            .children(options.into_iter().enumerate().map(|(index, option)| {
                self.model_picker_model_row(
                    option,
                    focused && active == Some(index),
                    view,
                    window,
                    cx,
                )
            }))
            .when(empty, |list| {
                list.child(picker_empty(
                    "No matching models",
                    "Try a different name or model ID.",
                    cx,
                ))
            })
            .when(query.is_empty() && self.models.is_empty(), |list| {
                list.child(picker_empty(
                    "No models available",
                    "Automatic uses the default model when available.",
                    cx,
                ))
            })
            .vertical_scrollbar(&self.model_picker.scroll)
    }

    fn model_picker_model_row(
        &self,
        option: ModelOption<'_>,
        highlighted: bool,
        view: &Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> Button {
        let automatic = self.active_generation_is_automatic();
        let selectable = option.selectable();
        let (id, label, caption, provider, selected, model) = match option {
            ModelOption::Automatic => (
                "model-automatic".to_owned(),
                "Automatic".to_owned(),
                "Use default".to_owned(),
                None,
                automatic,
                None,
            ),
            ModelOption::Catalog(model) | ModelOption::Unavailable(model) => (
                format!("model-{}-{}", model.provider.0, model.id.0),
                model.display_name.clone(),
                if selectable {
                    model_identifier(model)
                } else {
                    format!("{} · Unavailable", provider_menu_label(&model.provider))
                },
                Some(&model.provider),
                !automatic
                    && self.model.as_ref().is_some_and(|selected| {
                        selected.provider == model.provider && selected.id == model.id
                    }),
                selectable.then(|| model.clone()),
            ),
        };

        Button::new(id.clone())
            .debug_selector(move || id)
            .accessibility_label(format!("{label}, {caption}"))
            .tooltip(format!("{label} · {caption}"))
            .ghost()
            .toggled(selected)
            .w_full()
            .flex_none()
            .h(px(42.))
            .px(px(8.))
            .rounded(px(6.))
            .when(selected, |button| button.bg(cx.theme().sidebar_accent))
            .when(highlighted, |button| button.bg(cx.theme().accent))
            .disabled(!selectable)
            .tab_stop(false)
            .border_1()
            .border_color(if highlighted {
                cx.theme().magenta.opacity(0.75)
            } else {
                cx.theme().transparent
            })
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(provider_icon(provider).size(px(15.)))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(13.))
                                    .font_medium()
                                    .child(label),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(caption),
                            ),
                    )
                    .when(selected, |this| this.child(checkmark(cx))),
            )
            .when(selectable, |this| {
                this.on_click(window.listener_for(view, move |composer, _, _, cx| {
                    if let Some(model) = model.clone() {
                        composer.select_model(model, cx);
                    } else {
                        composer.select_automatic(cx);
                    }
                }))
            })
    }

    fn model_picker_details(
        &self,
        model: &ModelDescriptor,
        view: &Entity<Self>,
        popover: &Entity<PopoverState>,
        cx: &App,
    ) -> impl Styled + IntoElement {
        let available = self.active_model_available();
        let label = if self.model_catalog_state.is_loaded() && !available {
            "Unavailable model"
        } else if self.active_generation_is_automatic() {
            "Automatic uses"
        } else {
            "Selected model"
        };
        let identifier = model_identifier(model);
        let description = model
            .description
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let show_effort = !matches!(model.supported_efforts.as_slice(), [] | [EffortLevel::None]);

        v_flex()
            .id("prompt-model-details")
            .debug_selector(|| "prompt-model-details".into())
            .overflow_y_scrollbar()
            .p(px(11.))
            .gap(px(9.))
            .child(
                v_flex()
                    .flex_none()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(11.))
                            .font_medium()
                            .text_color(if available {
                                cx.theme().muted_foreground
                            } else {
                                cx.theme().warning
                            })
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
                    .child(tooltip_label("prompt-model-id", &identifier, cx).truncate()),
            )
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
                        .line_clamp(3),
                )
            })
            .when(
                available && (show_effort || !self.active_effort_available()),
                |details| {
                    details.child(self.model_picker_efforts(
                        &model.supported_efforts,
                        view,
                        popover,
                        cx,
                    ))
                },
            )
    }

    fn model_picker_efforts(
        &self,
        efforts: &[EffortLevel],
        view: &Entity<Self>,
        popover: &Entity<PopoverState>,
        cx: &App,
    ) -> impl IntoElement {
        let unavailable = self
            .effort
            .as_ref()
            .filter(|_| !self.active_effort_available());
        v_flex()
            .id("prompt-model-efforts")
            .debug_selector(|| "prompt-model-efforts".into())
            .gap(px(5.))
            .flex_none()
            .child(div().text_size(px(12.)).font_semibold().child("Effort"))
            .when_some(unavailable, |choices, effort| {
                choices.child(
                    div()
                        .id("prompt-effort-unavailable")
                        .debug_selector(|| "prompt-effort-unavailable".into())
                        .role(Role::Status)
                        .text_size(px(11.))
                        .text_color(cx.theme().warning)
                        .child(format!("Saved {} effort is unavailable.", effort.label())),
                )
            })
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .children(efforts.iter().map(|effort| {
                        effort_button(
                            effort,
                            self.effort.as_ref() == Some(effort),
                            view,
                            popover,
                            cx,
                        )
                    })),
            )
    }
}

fn effort_button(
    effort: &EffortLevel,
    selected: bool,
    view: &Entity<PromptComposer>,
    popover: &Entity<PopoverState>,
    cx: &App,
) -> Button {
    let id = format!("effort-{}", effort.wire_value());
    let effort_for_click = effort.clone();
    let view = view.downgrade();
    let popover = popover.downgrade();
    Button::new(id.clone())
        .debug_selector(move || id)
        .outline()
        .toggled(selected)
        .h(px(27.))
        .max_w_full()
        .min_w_0()
        .px(px(7.))
        .rounded(px(5.))
        .when(selected, |button| {
            button
                .bg(cx.theme().sidebar_accent)
                .border_color(cx.theme().magenta.opacity(0.48))
                .text_color(cx.theme().magenta)
        })
        .accessibility_label(format!("{} effort", effort.label()))
        .tooltip(format!(
            "{} · {}",
            effort.label(),
            effort_description(effort)
        ))
        .child(
            h_flex()
                .min_w_0()
                .gap(px(4.))
                .when(selected, |row| row.child(checkmark(cx).size(px(12.))))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(11.))
                        .font_medium()
                        .child(effort.label().to_owned()),
                ),
        )
        .on_click(move |_, window, cx| {
            _ = view.update(cx, |composer, cx| {
                composer.select_effort(effort_for_click.clone(), cx);
            });
            _ = popover.update(cx, |state, cx| state.dismiss(window, cx));
        })
}

fn model_identifier(model: &ModelDescriptor) -> String {
    let provider = provider_menu_label(&model.provider);
    if model.display_name == model.id.0 {
        provider
    } else {
        format!("{provider} · {}", model.id.0)
    }
}

fn tooltip_label(id: &'static str, text: &str, cx: &App) -> gpui_kit::Stateful<gpui_kit::Div> {
    let text = SharedString::from(text.to_owned());
    div()
        .id(id)
        .debug_selector(move || id.into())
        .min_w_0()
        .text_size(px(11.))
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
}

fn picker_empty(title: &'static str, detail: &'static str, cx: &App) -> impl IntoElement {
    v_flex()
        .id("prompt-model-picker-empty")
        .debug_selector(|| "prompt-model-picker-empty".into())
        .role(Role::Status)
        .w_full()
        .gap(px(3.))
        .px(px(8.))
        .py(px(13.))
        .child(div().text_size(px(13.)).font_medium().child(title))
        .child(
            div()
                .text_size(px(12.))
                .text_color(cx.theme().muted_foreground)
                .child(detail),
        )
}
