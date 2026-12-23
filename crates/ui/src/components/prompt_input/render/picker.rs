use super::*;
use crate::components::prompt_input::state::model_picker::ModelOption;
use gpui_kit::{
    Role, StatefulInteractiveElement as _, Styled,
    component::{input::Input, scroll::ScrollableElement as _},
};

fn option_button(id: impl Into<gpui_kit::ElementId>, selected: bool, cx: &App) -> Button {
    Button::new(id)
        .ghost()
        .toggled(selected)
        .w_full()
        .flex_none()
        .h(px(46.))
        .px(px(9.))
        .rounded(px(6.))
        .when(selected, |button| button.bg(cx.theme().sidebar_accent))
}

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
            .h(px(32.))
            .min_w_0()
            .max_w(px(if self.narrow_layout { 204. } else { 240. }))
            .px(px(10.))
            .gap(px(7.))
            .rounded(px(6.))
            .border_1()
            .border_color(cx.theme().transparent)
            .bg(cx.theme().transparent)
            .child(selected_provider.size(px(15.)))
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

        let open_view = view.clone();
        Popover::new("prompt-model-picker")
            .anchor(Anchor::BottomRight)
            .trigger(trigger)
            .track_focus(&self.model_picker.search.focus_handle(cx))
            .appearance(false)
            .on_open_change(move |open, window, cx| {
                if *open {
                    open_view.update(cx, |composer, cx| {
                        composer.model_picker.reset(window, cx);
                        cx.notify();
                    });
                }
            })
            .content(move |_, window, cx| view.read(cx).model_picker_surface(&view, window, cx))
            .into_any_element()
    }

    fn model_picker_surface(
        &self,
        view: &Entity<Self>,
        window: &Window,
        cx: &Context<'_, PopoverState>,
    ) -> AnyElement {
        let popover = cx.entity();
        let efforts = self
            .model
            .as_ref()
            .map_or(&[][..], |model| model.supported_efforts.as_slice());
        let show_effort = !matches!(efforts, [] | [EffortLevel::None]);
        let viewport = window.viewport_size();
        let width = (viewport.width - px(28.)).min(px(if show_effort { 424. } else { 304. }));
        let height = (viewport.height - px(32.)).min(px(420.));
        let list_height = height - px(52.);

        let effort_rows = efforts.iter().map(|effort| {
            Self::model_picker_effort_row(
                effort,
                self.effort.as_ref(),
                self.model_catalog_state.is_loaded() && !self.active_effort_available(),
                view,
                &popover,
                cx,
            )
        });

        v_flex()
            .id("prompt-model-picker-surface")
            .debug_selector(|| "prompt-model-picker-surface".into())
            .key_context("PromptModelPicker")
            .on_action(window.listener_for(view, Self::on_model_picker_action))
            .w(width)
            .max_h(height)
            .overflow_hidden()
            .rounded(px(11.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(super::super::super::visual::surface(
                super::super::super::visual::SurfaceLevel::Floating,
                cx,
            ))
            .shadow(super::super::super::visual::floating_shadow(cx))
            .child(
                div()
                    .debug_selector(|| "prompt-model-search".into())
                    .w_full()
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
                h_flex()
                    .items_stretch()
                    .child(
                        self.model_picker_list(view, window, cx)
                            .min_h(px(108.))
                            .max_h(list_height)
                            .w(if show_effort {
                                width * 0.60
                            } else {
                                width - px(2.)
                            }),
                    )
                    .when(show_effort, |this| {
                        this.child(
                            v_flex()
                                .flex_1()
                                .min_h(px(108.))
                                .max_h(list_height)
                                .overflow_y_scrollbar()
                                .border_l_1()
                                .border_color(cx.theme().border)
                                .p(px(8.))
                                .gap(px(2.))
                                .child(picker_heading("Effort", cx))
                                .children(effort_rows),
                        )
                    }),
            )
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
            .p(px(8.))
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
                    provider_menu_label(&model.provider)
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

        option_button(id.clone(), selected, cx)
            .debug_selector(move || id)
            .accessibility_label(format!("{label}, {caption}"))
            .tooltip(label.clone())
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
                    .gap(px(9.))
                    .child(provider_icon(provider))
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

    fn model_picker_effort_row(
        effort: &EffortLevel,
        selected_effort: Option<&EffortLevel>,
        effort_unavailable: bool,
        view: &Entity<Self>,
        popover: &Entity<PopoverState>,
        cx: &App,
    ) -> Button {
        let selected = selected_effort == Some(effort);
        let effort_for_click = effort.clone();
        let select_view = view.clone();
        let dismiss = popover.clone();

        let id = format!("effort-{}", effort.wire_value());
        option_button(id.clone(), selected, cx)
            .debug_selector(move || id)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        v_flex()
                            .items_start()
                            .min_w_0()
                            .gap(px(2.))
                            .child(div().truncate().text_size(px(13.)).font_medium().child(
                                if effort_unavailable {
                                    format!("{} (unavailable)", effort.label())
                                } else {
                                    effort.label().to_owned()
                                },
                            ))
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(effort_description(effort)),
                            ),
                    )
                    .when(selected, |this| this.child(checkmark(cx))),
            )
            .on_click(move |_, window, cx| {
                select_view.update(cx, |composer, cx| {
                    composer.select_effort(effort_for_click.clone(), cx);
                });
                dismiss.update(cx, |state, cx| state.dismiss(window, cx));
            })
    }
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
