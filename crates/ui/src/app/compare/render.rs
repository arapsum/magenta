use super::*;
use crate::components::tabbable_button;
use crate::components::visual::FloatingSurface as _;
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{
    Disableable as _,
    input::Textarea,
    scroll::{Scrollbar, ScrollbarMode},
    select::Select,
    switch::Switch,
};

impl Comparison {
    pub(in crate::app) fn render(
        &self,
        main: &MainView,
        width: gpui_kit::Pixels,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let compact = width < px(650.);
        let running = self.round.as_ref().is_some_and(Round::running);
        let show_backend = !compact && self.round.as_ref().is_none_or(|round| !round.hidden());
        let dialog = v_flex()
            .id("compare-models")
            .debug_selector(|| "compare-models".into())
            .track_focus(&self.focus)
            .key_context("CompareModels")
            .focus_trap("compare-models-focus", &self.focus)
            .on_action(cx.listener(|main, _: &DismissComparison, window, cx| {
                main.dismiss_comparison(window, cx);
            }))
            .role(Role::Dialog)
            .aria_label("Compare models")
            .size_full()
            .min_h_0()
            .min_w_0()
            .max_w(if self.round.is_some() {
                px(1480.)
            } else {
                px(740.)
            })
            .max_h(if self.round.is_some() {
                px(948.)
            } else if compact {
                px(718.)
            } else {
                px(520.)
            })
            .floating_panel(cx)
            .text_size(px(13.))
            .overflow_hidden()
            .child(Self::header(running, compact, show_backend, cx))
            .child(self.round.as_ref().map_or_else(
                || self.setup(main, compact, cx),
                |round| self.results(round, main, width, cx),
            ));
        div()
            .absolute()
            .inset_0()
            .occlude()
            .p(if compact { px(8.) } else { px(20.) })
            .flex()
            .items_center()
            .justify_center()
            .child(dialog)
            .into_any_element()
    }

    fn header(
        running: bool,
        compact: bool,
        show_backend: bool,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let close = Button::new("compare-close")
            .debug_selector(|| "compare-close".into())
            .ghost()
            .small()
            .accessibility_label(if running {
                "Stop and close comparison"
            } else {
                "Close comparison"
            })
            .tooltip(if running {
                "Close and stop any active replies (Esc)"
            } else {
                "Close comparison (Esc)"
            })
            .when(running && !compact, |button| button.label("Stop and close"))
            .icon(IconName::Close)
            .on_click(cx.listener(|main, _, window, cx| main.dismiss_comparison(window, cx)));
        h_flex()
            .id("compare-header")
            .debug_selector(|| "compare-header".into())
            .px(px(18.))
            .h(px(56.))
            .flex_none()
            .items_center()
            .gap(px(12.))
            .panel_header(cx)
            .child(
                div()
                    .font_semibold()
                    .text_size(px(17.))
                    .child("Compare models"),
            )
            .when(show_backend, |row| {
                row.child(
                    div()
                        .debug_selector(|| "compare-backend".into())
                        .text_color(cx.theme().muted_foreground)
                        .text_size(px(12.))
                        .child(crate::backend::label(crate::settings::active_backend(cx))),
                )
            })
            .child(div().flex_1())
            .child(tabbable_button(close, true))
    }

    pub(super) fn scroll_region(
        region: gpui_kit::Stateful<gpui_kit::Div>,
        name: &'static str,
        scroll: &ScrollHandle,
        focus: &FocusHandle,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let scroll = scroll.clone();
        let focus = focus.clone();
        let ring = cx.theme().ring;
        region
            .role(Role::Group)
            .aria_label(name)
            .border_1()
            .border_color(cx.theme().transparent)
            .focus_visible(move |el| el.border_color(ring))
            .track_scroll(&scroll)
            .overflow_y_scroll()
            // Anchor the thumb to the tracked viewport, independent of the
            // scrolling content. Keep overflow discoverable before scrolling.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(Scrollbar::vertical(&scroll).mode(ScrollbarMode::Always)),
            )
            .test_support()
            .track_focus(&focus)
            .on_key_down(move |event, window, cx| {
                // Leave text editing and open popups in charge of their keys.
                if focus.is_focused(window) {
                    let before = scroll.offset();
                    crate::components::visual::page_scroll(event, &scroll, cx);
                    if scroll.offset() != before {
                        window.refresh();
                    }
                }
            })
    }

    fn setup_action(main: &MainView, ready: bool, cx: &Context<'_, MainView>) -> impl IntoElement {
        if matches!(main.model_catalog_state, ModelCatalogState::Failed(_))
            && main.account_state.connected().is_some()
        {
            return tabbable_button(
                Button::new("compare-reload")
                    .debug_selector(|| "compare-reload".into())
                    .outline()
                    .label("Reload models")
                    .on_click(cx.listener(|main, _, window, cx| {
                        if let Some(dialog) = &main.comparison
                            && dialog.round.is_none()
                            && matches!(main.model_catalog_state, ModelCatalogState::Failed(_))
                        {
                            dialog.prompt.focus_handle(cx).focus(window, cx);
                            main.load_models(window, cx);
                        }
                    })),
                true,
            );
        }
        tabbable_button(
            Button::new("compare-start")
                .debug_selector(|| "compare-start".into())
                .primary()
                .label("Send to both")
                .disabled(!ready)
                .on_click(cx.listener(|main, _, window, cx| main.start_comparison(window, cx))),
            ready,
        )
    }

    fn question_field(&self) -> impl IntoElement {
        // Tab and Shift+Tab move between form controls, even in a multiline question.
        v_flex()
            .gap(px(6.))
            .child(div().font_medium().child("Question"))
            .child(
                div()
                    .debug_selector(|| "compare-question".into())
                    .capture_action(|_: &gpui_kit::component::input::IndentInline, w, cx| {
                        cx.stop_propagation();
                        w.focus_next(cx);
                    })
                    .capture_action(|_: &gpui_kit::component::input::OutdentInline, w, cx| {
                        cx.stop_propagation();
                        w.focus_prev(cx);
                    })
                    .child(
                        Textarea::new(&self.prompt)
                            .w_full()
                            .aria_label("Question for both models"),
                    ),
            )
    }

    fn setup(&self, main: &MainView, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let budgets = self.budgets(main, cx);
        let gap = if compact { px(8.) } else { px(14.) };
        let columns = h_flex()
            .w_full()
            .min_w_0()
            .gap(gap)
            .items_stretch()
            .when(compact, gpui_kit::Styled::flex_col)
            .children([0, 1].map(|index| {
                self.settings_column(
                    main,
                    index,
                    compact,
                    budgets.as_ref().ok().map(|b| b[index]),
                    cx,
                )
            }));
        let (details, description) = self.setup_scope(compact, budgets.as_ref().ok(), cx);
        let intro = v_flex().gap(gap).child(self.question_field()).child(
            div()
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(theme.muted_foreground)
                .child(details),
        );
        let sections = [
            intro.into_any_element(),
            columns.into_any_element(),
            self.blind_setting(compact, cx).into_any_element(),
        ];
        let panel = v_flex()
            .id("compare-setup")
            .aria_description(description)
            .flex_1()
            .min_h_0()
            .w_full()
            .min_w_0()
            .px(px(18.))
            .py(if compact { px(12.) } else { px(18.) })
            .gap(gap)
            .children(sections.into_iter().enumerate().map(|(index, section)| {
                div()
                    .id(("compare-section", index))
                    .track_focus(&self.setup_sections[index])
                    .w_full()
                    .flex_none()
                    .child(section)
            }));
        let note = budgets.as_ref().map_or_else(
            |error| *error,
            |_| "Both requests may use plan limits or incur charges.",
        );
        v_flex()
            .min_h_0()
            .w_full()
            .flex_1()
            .overflow_hidden()
            .child(Self::scroll_region(
                panel,
                "Comparison settings",
                &self.setup_scroll,
                &self.setup_focus,
                cx,
            ))
            .child(
                Self::footer(cx)
                    .child(
                        div()
                            .id("compare-status")
                            .role(Role::Status)
                            .aria_label(note)
                            .flex_1()
                            .min_w_0()
                            .text_color(theme.muted_foreground)
                            .text_size(px(12.))
                            .when(budgets.is_err(), |el| {
                                el.debug_selector(|| "compare-unavailable".into())
                            })
                            .child(note)
                            .test_support(),
                    )
                    .child(Self::setup_action(main, budgets.is_ok(), cx)),
            )
            .into_any_element()
    }

    fn setup_scope(
        &self,
        compact: bool,
        budgets: Option<&[ContextBudgetReport; 2]>,
        cx: &App,
    ) -> (String, String) {
        let backend = crate::backend::label(crate::settings::active_backend(cx));
        let scope = "Only this question is sent. Closing discards edits and replies.";
        let mut description = format!("{backend}. {scope}");
        if let Some(reports) = budgets {
            use std::fmt::Write as _;
            let labels = if self.blind { ["1", "2"] } else { SIDES };
            for (label, report) in labels.into_iter().zip(reports) {
                let _ = write!(
                    description,
                    " Model {label}, about {} of {} input tokens.",
                    report.estimated_input_tokens, report.input_budget_tokens
                );
            }
        }
        let details = if compact {
            format!("{backend} · {scope}")
        } else {
            scope.to_owned()
        };
        (details, description)
    }

    fn settings_column(
        &self,
        main: &MainView,
        index: usize,
        compact: bool,
        report: Option<ContextBudgetReport>,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let name = if self.blind {
            ["1", "2"][index]
        } else {
            SIDES[index]
        };
        let model = self.selected_model(index, main, cx);
        let effort = &self.effort_pickers[index];
        let fixed = model.is_some_and(|m| m.available_efforts().len() == 1)
            && effort.read(cx).selected_value().is_some();
        let model_select = Select::new(&self.pickers[index])
            .id(("compare-model", index))
            .accessibility_label(format!("Model {name}"))
            .placeholder("Choose model")
            .search_placeholder("Find a model")
            .menu_max_h(px(212.))
            .disabled(main.models.is_empty());
        let effort_control = if fixed {
            let level = effort
                .read(cx)
                .selected_value()
                .map_or("None", EffortLevel::label);
            h_flex()
                .h(px(30.))
                .items_center()
                .gap(px(7.))
                .child(level.to_owned())
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child("Fixed by model"),
                )
                .into_any_element()
        } else {
            Select::new(effort)
                .id(("compare-effort", index))
                .accessibility_label(format!("Effort for model {name}"))
                .placeholder("Choose effort")
                .menu_max_h(px(216.))
                .disabled(model.is_none())
                .into_any_element()
        };
        v_flex()
            .min_w_0()
            .gap(if compact { px(5.) } else { px(7.) })
            .when(compact, gpui_kit::Styled::w_full)
            .when(!compact, gpui_kit::Styled::flex_1)
            .child(
                h_flex()
                    .gap(px(7.))
                    .items_center()
                    .when(!self.blind, |row| row.child(Self::marker(index, cx)))
                    .child(div().font_medium().child(if self.blind {
                        format!("Model {name}")
                    } else {
                        "Model".to_owned()
                    }))
                    .when_some(report, |row, budget| {
                        row.child(
                            div()
                                .ml_auto()
                                .text_size(px(11.))
                                .text_color(cx.theme().muted_foreground)
                                .child(format!(
                                    "~{} / {} input tokens",
                                    budget.estimated_input_tokens, budget.input_budget_tokens
                                )),
                        )
                    }),
            )
            .child(
                div()
                    .min_w_0()
                    .w_full()
                    .debug_selector(move || format!("compare-model-{index}"))
                    .child(model_select),
            )
            .child(
                v_flex()
                    .min_w_0()
                    .gap(px(7.))
                    .when(compact, |row| row.flex_row().items_center())
                    .when(!compact, |row| row.mt(px(3.)))
                    .child(div().flex_none().font_medium().child("Effort"))
                    .child(
                        div()
                            .min_w_0()
                            .when(compact, gpui_kit::Styled::flex_1)
                            .when(!compact, gpui_kit::Styled::w_full)
                            .debug_selector(move || format!("compare-effort-{index}"))
                            .child(effort_control),
                    ),
            )
            .into_any_element()
    }

    fn blind_setting(&self, compact: bool, cx: &Context<'_, MainView>) -> impl IntoElement {
        h_flex()
            .items_center()
            .when(compact, gpui_kit::Styled::items_start)
            .min_w_0()
            .gap(px(12.))
            .px(px(12.))
            .py(px(9.))
            .rounded(px(8.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted.opacity(0.35))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(div().font_medium().child("Blind comparison"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(cx.theme().muted_foreground)
                            .child("Shuffle the replies and hide model details until you vote or reveal."),
                    ),
            )
            .child(
                div().flex_none().when(compact, |toggle| toggle.mt(px(2.))).debug_selector(|| "compare-blind".into()).child(
                    Switch::new("compare-blind")
                        .small()
                        .accessibility_label("Blind comparison")
                        .checked(self.blind)
                        .on_change(cx.listener(|main, enabled: &bool, _, cx| {
                            if let Some(dialog) = main.comparison.as_mut().filter(|d| d.round.is_none()) {
                                dialog.blind = *enabled;
                                cx.notify();
                            }
                        })),
                ),
            )
    }

    pub(super) fn marker(index: usize, cx: &App) -> impl IntoElement {
        h_flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(22.))
            .rounded(px(6.))
            .bg(cx.theme().magenta.opacity(0.12))
            .text_color(cx.theme().magenta)
            .text_size(px(12.))
            .font_semibold()
            .child(SIDES[index])
    }

    pub(super) fn footer(cx: &App) -> impl IntoElement + gpui_kit::ParentElement + use<> {
        h_flex()
            .id("compare-footer")
            .debug_selector(|| "compare-footer".into())
            .flex_none()
            .min_h(px(56.))
            .py(px(9.))
            .px(px(14.))
            .gap(px(8.))
            .border_t_1()
            .border_color(cx.theme().border)
            .items_center()
            .justify_between()
    }
}
