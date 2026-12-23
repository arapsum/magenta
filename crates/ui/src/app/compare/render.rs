use super::*;
use crate::components::tabbable_button;
use gpui_kit::component::{Disableable as _, input::Textarea, select::Select, switch::Switch};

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
        let theme = cx.theme();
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
            .rounded(px(14.))
            .shadow_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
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
            .bg(theme.background.opacity(0.72))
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
            .tooltip("Close comparison (Esc)")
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
            .border_b_1()
            .border_color(cx.theme().border)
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

    fn setup(&self, main: &MainView, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let budgets = self.budgets(main, cx);
        let columns = h_flex()
            .w_full()
            .min_w_0()
            .gap(px(14.))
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
        let explanation = "Only this question goes to each model. Both requests can use plan limits or incur charges. Closing discards the replies.";
        let panel = v_flex()
            .w_full()
            .min_w_0()
            .p(px(18.))
            .gap(px(14.))
            .child(
                v_flex()
                    .gap(px(6.))
                    .child(div().font_medium().child("Question"))
                    .child(
                        div().debug_selector(|| "compare-question".into()).child(
                            Textarea::new(&self.prompt)
                                .w_full()
                                .aria_label("Question for both models"),
                        ),
                    ),
            )
            .child(columns)
            .child(self.blind_setting(cx))
            .when(compact, |column| {
                column.child(
                    div()
                        .font_medium()
                        .child(crate::backend::label(crate::settings::active_backend(cx))),
                )
            })
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(18.))
                    .text_color(theme.muted_foreground)
                    .child(explanation),
            );
        let note = budgets
            .as_ref()
            .map_or_else(|error| *error, |_| "Send two independent requests");
        let send = Button::new("compare-start")
            .debug_selector(|| "compare-start".into())
            .primary()
            .label("Send to both")
            .disabled(budgets.is_err())
            .on_click(cx.listener(|main, _, window, cx| main.start_comparison(window, cx)));
        v_flex()
            .min_h_0()
            .w_full()
            .flex_1()
            .overflow_hidden()
            .child(
                div()
                    .id("compare-setup")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(panel),
            )
            .child(
                Self::footer(cx)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(theme.muted_foreground)
                            .text_size(px(12.))
                            .when(budgets.is_err(), |el| {
                                el.debug_selector(|| "compare-unavailable".into())
                            })
                            .child(note),
                    )
                    .child(tabbable_button(send, budgets.is_ok())),
            )
            .into_any_element()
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
        let fixed = model.is_none_or(|m| levels(m).len() <= 1);
        let model_select = Select::new(&self.pickers[index])
            .id(("compare-model", index))
            .accessibility_label(format!("Model {name}"))
            .placeholder("Choose model")
            .search_placeholder("Find a model")
            .menu_max_h(px(212.))
            .disabled(main.models.is_empty());
        let effort = &self.effort_pickers[index];
        let effort_control = if fixed && model.is_some() {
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
                .disabled(fixed)
                .into_any_element()
        };
        v_flex()
            .min_w_0()
            .gap(px(7.))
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
            .child(div().mt(px(3.)).font_medium().child("Effort"))
            .child(
                div()
                    .min_w_0()
                    .w_full()
                    .debug_selector(move || format!("compare-effort-{index}"))
                    .child(effort_control),
            )
            .into_any_element()
    }

    fn blind_setting(&self, cx: &Context<'_, MainView>) -> impl IntoElement {
        h_flex()
            .items_center()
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
                div().flex_none().debug_selector(|| "compare-blind".into()).child(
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
