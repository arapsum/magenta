mod details;
use super::*;
use crate::components::{
    prompt_input::state::model_picker::ModelOption, visual::FloatingSurface as _,
};
use details::model_identifier;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::{
    Role, StatefulInteractiveElement as _, Styled,
    component::{input::Input, scroll::ScrollableElement as _, tooltip::Tooltip},
};
use magenta_core::ModelDescriptor;

// A duplicate tooltip covers the output budget in a short popover.
// Compare the actual shaped text on hover, including any ellipsis.
fn confirmation_text(action: String, label: SharedString) -> impl IntoElement {
    let text = gpui_kit::StyledText::new(action);
    let layout = text.layout().clone();
    div().min_w_0().truncate().text_ellipsis_middle().child(
        gpui_kit::InteractiveText::new("model-confirm-text", text).tooltip(move |_, w, cx| {
            (layout.text() != label.as_ref()).then(|| {
                let full = label.clone();
                Tooltip::element(move |window, _| {
                    div()
                        .max_w((visual::content_bounds(window).size.width - px(76.)).min(px(320.)))
                        .whitespace_normal()
                        .child(full.clone())
                })
                .build(w, cx)
            })
        }),
    )
}

const fn has_effort_control(model: &ModelDescriptor) -> bool {
    !matches!(model.available_efforts(), [EffortLevel::None])
}

fn picker_heading(count: usize, pad: gpui_kit::Pixels, cx: &App) -> impl IntoElement {
    let noun = if count == 1 { "result" } else { "results" };
    h_flex()
        .flex_none()
        .items_center()
        .justify_between()
        .px(pad)
        .h(px(60.))
        .child(
            div()
                .font_semibold()
                .text_size(px(20.))
                .child("Model and effort"),
        )
        .child(
            div()
                .text_color(cx.theme().muted_foreground)
                .child(format!("{count} {noun}    ·    Esc")),
        )
}

fn checkmark(cx: &App) -> Icon {
    Icon::new(IconName::Check)
        .size(px(15.))
        .text_color(cx.theme().magenta)
}

impl PromptComposer {
    fn model_trigger(&self, cx: &App) -> Button {
        let show_effort = self.model.as_ref().is_some_and(has_effort_control);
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
            |model| {
                crate::components::model_icon(&magenta_core::GenerationConfig::new(
                    model.provider.clone(),
                    model.id.clone(),
                    model.default_effort.clone(),
                ))
            },
        );
        Button::new("prompt-model")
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
            .h(px(if self.thread_is_active() || self.narrow_layout {
                38.
            } else {
                44.
            }))
            .min_w_0()
            .max_w_full()
            .px(px(if self.narrow_layout { 5. } else { 10. }))
            .gap(px(if self.narrow_layout { 4. } else { 7. }))
            .rounded(px(6.))
            .border_1()
            .border_color(cx.theme().transparent)
            .bg(cx.theme().button)
            .shadow(visual::elevation(visual::Elevation::Control, cx))
            .child(selected_provider.size(visual::TOOL_ICON))
            .when(!self.icon_only(), |v| {
                v.child(
                    div()
                        .min_w_0()
                        .text_size(px(15.))
                        .font_medium()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(model_label),
                )
            })
            .when(show_effort && !self.icon_only(), |this| {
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
            )
    }
    pub(crate) fn model_selector(&self, view: Entity<Self>, beside: bool, cx: &App) -> AnyElement {
        let trigger = self.model_trigger(cx);
        let open_view = view.downgrade();
        Popover::new("prompt-model-picker")
            .anchor(Anchor::BottomRight)
            .offset(
                (self.model_picker.controls_top.get() - self.model_picker.surface_top.get())
                    .max(px(0.))
                    + px(if beside { 10. } else { 8. }),
            )
            // The popover wrapper participates in footer layout. Let it
            // shrink before the 32 px Send target loses its inset.
            .trigger_style(
                gpui_kit::StyleRefinement::default()
                    .min_w_0()
                    .max_w(px(276.)),
            )
            .trigger(trigger)
            .track_focus(&self.model_picker.search.focus_handle(cx))
            .appearance(false)
            .on_open_change(move |open, window, cx| {
                let open = *open;
                let view = open_view.clone();
                // Keyboard confirmation dismisses the popover from a composer
                // update. Finish that borrow before notifying the transcript.
                window.defer(cx, move |window, cx| {
                    _ = view.update(cx, |composer, cx| {
                        if open {
                            composer.model_picker.reset(window, cx);
                        }
                        composer.model_picker.open = open;
                        cx.notify();
                    });
                });
            })
            .content(move |state, window, cx| {
                let focus = state.focus_handle(cx);
                let popover = cx.weak_entity();
                window.use_keyed_state("prompt-model-focus-out", cx, |window, cx| {
                    window.on_focus_out(&focus, cx, move |_, window, cx| {
                        _ = popover.update(cx, |state, cx| state.dismiss(window, cx));
                    })
                });
                div().child(view.read(cx).model_picker_surface(&view, window, cx))
            })
            .into_any_element()
    }

    #[cfg(test)]
    pub(crate) fn focus_model_selector(&self, window: &mut Window, cx: &mut App) {
        self.model_picker.trigger.focus(window, cx);
    }

    fn picker_list_height(
        tall: bool,
        has_preview: bool,
        width: gpui_kit::Pixels,
        height: gpui_kit::Pixels,
    ) -> gpui_kit::Pixels {
        if has_preview {
            if tall {
                (height * 0.24).min(px(136.))
            } else if width < px(400.) {
                // Two 42 px results, the gap and both 7 px list insets.
                px(100.).min(height * 0.30)
            } else {
                px(122.).min(height * 0.32)
            }
        } else {
            height - px(174.)
        }
    }
    fn model_picker_surface(
        &self,
        view: &Entity<Self>,
        window: &Window,
        cx: &Context<'_, PopoverState>,
    ) -> AnyElement {
        let popover = cx.entity();
        let frame = visual::content_bounds(window);
        let width = (frame.size.width - px(28.)).min(px(440.));
        let picker = &self.model_picker;
        // Reserve both popover insets above the actual draft. A fixed
        // window breakpoint can reveal more detail over the first line.
        let room = picker.surface_top.get() - frame.top() - px(16.);
        let short = room < px(420.);
        let tall = room >= px(556.) && frame.size.height >= px(780.) && width >= px(440.);
        let height = (frame.size.height - px(32.))
            .min(room.max(px(360.)))
            .min(px(if tall { 556. } else { 420. }));
        let preview = picker
            .pending
            .as_ref()
            .or(self.model.as_ref())
            .filter(|_| !picker.automatic);
        let keyboard = popover.clone();
        let pad = px(if tall { 20. } else { 12. });
        let (search_label, count, list) = self.model_picker_list(view, window, cx);
        let list_height = Self::picker_list_height(tall, preview.is_some(), width, height);
        v_flex()
            .id("prompt-model-picker-surface")
            // The kit owns the outer dialog. Name its content as one group.
            .role(Role::Group)
            .aria_label("Model and effort")
            .debug_selector(|| "prompt-model-picker-surface".into())
            .key_context("PromptModelPicker")
            .on_action(window.listener_for(view, move |composer, &action, w, cx| {
                if action == super::super::state::model_picker::ModelPickerAction::Confirm {
                    if composer.confirm_choice(cx) {
                        keyboard.update(cx, |s, cx| s.dismiss(w, cx));
                    }
                } else {
                    composer.on_model_picker_action(action, cx);
                }
            }))
            .w(width)
            .when(tall, |v| v.h(height).justify_between())
            .max_h(height)
            .overflow_hidden()
            .floating_menu(cx)
            .rounded(px(18.))
            .when(tall, |v| v.child(picker_heading(count, pad, cx)))
            .child(
                div()
                    .debug_selector(|| "prompt-model-search".into())
                    .px(pad)
                    .flex_none()
                    .py(px(if tall { 2. } else { 7. }))
                    .child(
                        Input::new(&picker.search)
                            .accessibility_id("prompt-model-search")
                            .aria_label(search_label)
                            .role(Role::SearchInput)
                            .prefix(Icon::new(IconName::Search))
                            .cleanable(true)
                            .h(px(if tall { 46. } else { 34. }))
                            .text_size(px(16.))
                            .bg(cx.theme().tab_bar_segmented)
                            .shadow(visual::inset(cx)),
                    ),
            )
            .child(
                div()
                    .px(pad - px(6.))
                    .flex_none()
                    .child(list.w_full().max_h(list_height)),
            )
            .when_some(preview, |v, m| {
                v.child(
                    self.model_picker_details(m, view, tall, short, cx)
                        .min_h_0()
                        .min_w_0()
                        .px(pad)
                        .max_h(
                            (height - list_height - px(if tall { 196. } else { 112. }))
                                .max(px(80.)),
                        ),
                )
            })
            .child(self.picker_actions(view, popover, tall, pad, cx))
            .test_support()
            .map(|panel| motion::menu("model-picker-reveal", panel))
            .into_any_element()
    }

    fn picker_actions(
        &self,
        view: &Entity<Self>,
        popover: Entity<PopoverState>,
        tall: bool,
        pad: gpui_kit::Pixels,
        cx: &App,
    ) -> AnyElement {
        let picker = &self.model_picker;
        let valid = picker.automatic || self.picker_catalog_choice().is_some();
        let selected = self.picker_selection_name().filter(|_| valid);
        let show_effort = valid
            && picker
                .pending
                .as_ref()
                .or(self.model.as_ref())
                .is_some_and(has_effort_control);
        let describe_effort = tall && show_effort && !self.picker_is_automatic();
        let effort = picker.effort.as_ref().filter(|_| show_effort);
        let action = if !describe_effort {
            selected.map_or_else(|| "Confirm".to_owned(), |name| format!("Use {name}"))
        } else if let Some(level) = effort {
            format!("Use {} for next reply", level.label())
        } else {
            "Use for next reply".into()
        };
        let label: SharedString = match (describe_effort, selected, effort) {
            (true, Some(model), _) => format!("{action}, {model}").into(),
            (false, _, Some(level)) => format!("{action}, {}", level.label()).into(),
            _ => action.clone().into(),
        };
        let target = view.downgrade();
        let accept = popover.clone();
        let return_focus = self.model_picker.trigger.clone();
        let cancel_focus = return_focus.clone();
        h_flex()
            .items_center()
            .px(pad)
            .h(px(if tall { 72. } else { 52. }))
            .flex_none()
            .border_t_1()
            .border_color(cx.theme().border)
            .justify_between()
            .gap(px(8.))
            .child(
                Button::new("model-cancel")
                    .debug_selector(|| "model-cancel".into())
                    .ghost()
                    .label("Cancel")
                    .on_click(move |_, w, cx| {
                        popover.update(cx, |s, cx| s.dismiss(w, cx));
                        cancel_focus.focus(w, cx);
                    }),
            )
            .child(
                visual::tabbable_button(
                    Button::new("model-confirm")
                        .debug_selector(|| "model-confirm".into())
                        .primary()
                        .disabled(!valid)
                        .accessibility_label(label.clone())
                        .min_w_0()
                        .flex_shrink_1()
                        .child(confirmation_text(action, label))
                        .h(px(if tall { 46. } else { 34. }))
                        .on_click(move |_, w, cx| {
                            if target.update(cx, Self::confirm_choice).unwrap_or(false) {
                                accept.update(cx, |s, cx| s.dismiss(w, cx));
                                return_focus.focus(w, cx);
                            }
                        }),
                    valid,
                )
                .raised(true),
            )
            .into_any_element()
    }
    fn picker_selection_name(&self) -> Option<&str> {
        if self.picker_is_automatic() {
            Some("Automatic")
        } else {
            self.model_picker
                .pending
                .as_ref()
                .or(self.model.as_ref())
                .map(|m| m.display_name.as_str())
        }
    }

    fn model_picker_list(
        &self,
        view: &Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> (SharedString, usize, impl Styled + IntoElement) {
        let query = self.model_picker.query(cx);
        let options = self.model_picker_options(&query);
        let active = self.model_picker.highlighted(&options, !query.is_empty());
        let focused = self.model_picker.search.focus_handle(cx).is_focused(window);
        // Focus stays on the search input while Up and Down move the preview.
        // Name the highlighted result separately from the confirmed selection.
        let count = options.len();
        let empty = options.is_empty();
        let selected = self.picker_selection_name();
        let label: SharedString = match active.filter(|_| focused) {
            Some(index) => {
                let name = match options[index] {
                    ModelOption::Automatic => "Automatic",
                    ModelOption::Catalog(m) | ModelOption::Unavailable(m) => &m.display_name,
                };
                format!(
                    "Search models by name or ID. Highlighted {name}, {} of {count}. Enter selects it. {}",
                    index + 1,
                    selected.map_or_else(String::new, |target| format!("Current choice is {target}."))
                )
                .into()
            }
            None if empty => "Search models by name or ID, no matching models".into(),
            None => "Search models by name or ID".into(),
        };
        let list = v_flex()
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
                    selected.map_or_else(
                        || SharedString::from("Try a different name or model ID."),
                        |name| format!("{name} remains selected.").into(),
                    ),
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
            .vertical_scrollbar(&self.model_picker.scroll);
        (label, count, list)
    }

    fn model_picker_model_row(
        &self,
        option: ModelOption<'_>,
        highlighted: bool,
        view: &Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> Button {
        let automatic = self.picker_is_automatic();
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
                    && self
                        .model_picker
                        .pending
                        .as_ref()
                        .or(self.model.as_ref())
                        .is_some_and(|selected| {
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
                                    .text_ellipsis_middle()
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
                        composer.preview_choice(Some(model), cx);
                    } else {
                        composer.preview_choice(None, cx);
                    }
                }))
            })
    }

    fn model_picker_efforts(
        &self,
        efforts: &[EffortLevel],
        unavailable: Option<&EffortLevel>,
        short: bool,
        view: &Entity<Self>,
        cx: &App,
    ) -> impl IntoElement {
        v_flex()
            .id("prompt-model-efforts")
            .debug_selector(|| "prompt-model-efforts".into())
            .gap(px(5.))
            .flex_none()
            .child(
                h_flex()
                    .justify_between()
                    .child(div().font_semibold().child("Reasoning effort"))
                    .when_some(self.effort.as_ref(), |v, e| {
                        v.child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child(format!("Current   {}", e.label())),
                        )
                    }),
            )
            .when_some(unavailable, |choices, effort| {
                choices.child(
                    div()
                        .id("prompt-effort-unavailable")
                        .debug_selector(|| "prompt-effort-unavailable".into())
                        .role(Role::Status)
                        .text_size(px(11.))
                        .line_height(px(16.))
                        .text_color(cx.theme().warning)
                        .child(if self.model_picker.effort.is_some() {
                            format!("{} is unavailable. Choose an effort.", effort.label())
                        } else {
                            format!("Saved {} effort is unavailable.", effort.label())
                        }),
                )
            })
            .child(
                h_flex()
                    .p(px(3.))
                    .rounded(px(8.))
                    .bg(cx.theme().tab_bar_segmented)
                    .shadow(visual::inset(cx))
                    .flex_wrap()
                    .gap(px(3.))
                    .children(efforts.iter().map(|effort| {
                        effort_button(
                            effort,
                            self.model_picker.effort.as_ref().or(self.effort.as_ref())
                                == Some(effort),
                            view,
                            cx,
                        )
                    })),
            )
            .when_some(
                self.model_picker
                    .effort
                    .as_ref()
                    .filter(|_| !short && unavailable.is_none()),
                |v, e| {
                    v.child(
                        div()
                            .text_size(px(13.))
                            .text_color(cx.theme().muted_foreground)
                            .child(match e {
                                EffortLevel::High => {
                                    "High spends more time reasoning through trade-offs."
                                }
                                _ => effort_description(e),
                            }),
                    )
                },
            )
    }
}

fn effort_button(
    effort: &EffortLevel,
    selected: bool,
    view: &Entity<PromptComposer>,
    cx: &App,
) -> Button {
    let id = format!("effort-{}", effort.wire_value());
    let effort_for_click = effort.clone();
    let view = view.downgrade();

    Button::new(id.clone())
        .debug_selector(move || id)
        .ghost()
        .toggled(selected)
        .flex_grow(1.)
        .h(px(33.))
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
                        .text_size(px(13.))
                        .font_medium()
                        .child(effort.label().to_owned()),
                ),
        )
        .on_click(move |_, window, cx| {
            _ = view.update(cx, |composer, cx| {
                composer.preview_effort(effort_for_click.clone(), cx);
                // The recovery button disappears for a model without
                // configurable effort. Keep focus inside the picker.
                if composer
                    .model_picker
                    .pending
                    .as_ref()
                    .is_some_and(|model| !has_effort_control(model))
                {
                    composer
                        .model_picker
                        .search
                        .focus_handle(cx)
                        .focus(window, cx);
                }
            });
        })
}

fn picker_empty(
    title: &'static str,
    detail: impl Into<SharedString>,
    cx: &App,
) -> impl IntoElement {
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
                .child(detail.into()),
        )
}
