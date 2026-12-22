use super::*;
use crate::components::tabbable_button;
use gpui_kit::component::{
    Disableable as _, clipboard::Clipboard, input::Textarea, select::Select,
};

const SIDES: [&str; 2] = ["A", "B"];

impl Comparison {
    pub(in crate::app) fn render(
        &self,
        main: &MainView,
        width: gpui_kit::Pixels,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let compact = width < px(650.);
        let running = self
            .answers
            .as_ref()
            .is_some_and(|answers| answers.iter().any(|a| a.task.is_some()));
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
            .max_w(if self.answers.is_some() {
                px(1480.)
            } else {
                px(740.)
            })
            .max_h(if self.answers.is_some() {
                px(948.)
            } else if compact {
                px(718.)
            } else {
                px(454.)
            })
            .rounded(px(14.))
            .shadow_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_size(px(13.))
            .overflow_hidden()
            .child(Self::header(running, compact, cx))
            .child(self.answers.as_ref().map_or_else(
                || self.setup(main, compact, cx),
                |answers| self.results(answers, width, running, cx),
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

    fn header(running: bool, compact: bool, cx: &Context<'_, MainView>) -> impl IntoElement {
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
            .when(!compact, |row| {
                row.child(
                    div()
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
            .gap(px(16.))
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
        let name = SIDES[index];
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
                    .child(Self::marker(index, cx))
                    .child(div().font_medium().child("Model"))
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

    fn marker(index: usize, cx: &App) -> impl IntoElement {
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

    fn footer(cx: &App) -> impl IntoElement + gpui_kit::ParentElement + use<> {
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

    fn results(
        &self,
        answers: &[Answer; 2],
        width: gpui_kit::Pixels,
        running: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let narrow = width < px(810.);
        let current = self.focused_side.or_else(|| narrow.then_some(0));
        let panels = h_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .items_stretch()
            .px(px(12.))
            .pb(px(12.))
            .gap(px(12.))
            .children(
                answers
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| current.is_none_or(|side| side == *index))
                    .map(|(index, answer)| self.panel(answer, index, cx)),
            );
        let edit = Button::new("compare-edit")
            .debug_selector(|| "compare-edit".into())
            .outline()
            .small()
            .tooltip("Clear both replies and edit the question or settings")
            .disabled(running)
            .label(if width < px(500.) {
                "Edit"
            } else {
                "Edit comparison"
            })
            .on_click(cx.listener(|main, _, window, cx| {
                if let Some(dialog) = &mut main.comparison {
                    dialog.answers = None;
                    dialog.prompt.focus_handle(cx).focus(window, cx);
                    main.refresh_comparison_models(window, cx);
                    cx.notify();
                }
            }));
        v_flex()
            .w_full()
            .min_w_0()
            .min_h_0()
            .flex_1()
            .overflow_hidden()
            .child(self.question(cx))
            .child(panels)
            .child(
                Self::footer(cx)
                    .child(Self::view_switch(current, narrow, cx))
                    .child(tabbable_button(edit, !running)),
            )
            .into_any_element()
    }

    fn question(&self, cx: &Context<'_, MainView>) -> impl IntoElement {
        let question = self.prompt.read(cx).value();
        let toggle = Button::new("compare-toggle-question")
            .ghost()
            .xsmall()
            .debug_selector(|| "compare-toggle-question".into())
            .label(if self.question_expanded {
                "Collapse"
            } else {
                "Expand"
            })
            .on_click(cx.listener(|main, _, _, cx| {
                if let Some(dialog) = &mut main.comparison {
                    dialog.question_expanded = !dialog.question_expanded;
                    cx.notify();
                }
            }));
        h_flex()
            .id("compare-prompt")
            .debug_selector(|| "compare-prompt".into())
            .flex_none()
            .min_w_0()
            .min_h(px(48.))
            .gap(px(10.))
            .items_center()
            .px(px(16.))
            .py(px(8.))
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .text_size(px(12.))
                    .font_medium()
                    .child("Question"),
            )
            .child(
                div()
                    .id("compare-question-text")
                    .flex_1()
                    .min_w_0()
                    .when(self.question_expanded, |text| {
                        text.max_h(px(96.)).overflow_y_scroll()
                    })
                    .when(!self.question_expanded, |text| {
                        text.overflow_hidden().whitespace_nowrap().text_ellipsis()
                    })
                    .child(if self.question_expanded {
                        question
                    } else {
                        question.replace(['\r', '\n'], " ").into()
                    }),
            )
            .child(tabbable_button(toggle, true))
    }

    fn view_switch(
        current: Option<usize>,
        narrow: bool,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        h_flex().items_center().gap(px(4.)).children(
            [
                (None, "Both", "both"),
                (Some(0), "A", "0"),
                (Some(1), "B", "1"),
            ]
            .into_iter()
            .filter(|(side, _, _)| side.is_some() || !narrow)
            .map(|(side, label, name)| {
                let button = Button::new(("compare-focus", side.unwrap_or(2)))
                    .debug_selector(move || format!("compare-focus-{name}"))
                    .small()
                    .ghost()
                    .selected(current == side)
                    .toggled(current == side)
                    .label(label)
                    .accessibility_label(side.map_or_else(
                        || "Show both replies".to_owned(),
                        |n| format!("Read reply {}", SIDES[n]),
                    ))
                    .on_click(cx.listener(move |main, _, _, cx| {
                        if let Some(dialog) = &mut main.comparison {
                            dialog.focused_side = side;
                            cx.notify();
                        }
                    }));
                tabbable_button(button, true)
            }),
        )
    }

    fn panel(&self, answer: &Answer, index: usize, cx: &Context<'_, MainView>) -> AnyElement {
        let scroll = &self.scroll[index];
        let body = div()
            .id(("comparison-answer", index))
            .debug_selector(move || format!("compare-answer-{index}"))
            .track_scroll(scroll)
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .overflow_y_scroll()
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .p(px(16.))
                    .gap(px(10.))
                    .when_some(answer.formatted.as_ref(), |column, body| {
                        column.child(
                            div()
                                .debug_selector(move || format!("compare-markdown-{index}"))
                                .w_full()
                                .min_w_0()
                                .child(body.render(cx)),
                        )
                    })
                    .when(matches!(answer.status, Status::Interrupted(_)), |column| {
                        column.child(
                            div()
                                .id(("compare-status", index))
                                .role(Role::Status)
                                .text_color(cx.theme().muted_foreground)
                                .text_size(px(12.))
                                .child(answer.status.label()),
                        )
                    }),
            )
            .vertical_scrollbar(scroll);
        v_flex()
            .id(("compare-card", index))
            .debug_selector(move || format!("compare-card-{index}"))
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .overflow_hidden()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(px(10.))
            .bg(cx.theme().background)
            .child(self.answer_header(answer, index, cx))
            .child(body)
            .into_any_element()
    }

    fn answer_header(
        &self,
        answer: &Answer,
        index: usize,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let effort = match self.effort_pickers[index].read(cx).selected_value() {
            None | Some(EffortLevel::None) => "Effort off".to_owned(),
            Some(level) => format!("{} effort", level.label()),
        };
        let details = match (&answer.status, answer.usage) {
            (Status::Complete, Some(counts)) => format!(
                "{effort}  ·  {} input / {} output tokens",
                counts.input_tokens, counts.output_tokens
            ),
            (Status::Interrupted("Stopped"), _) => format!("{effort}  ·  Stopped"),
            (Status::Interrupted(_), _) => format!("{effort}  ·  Incomplete"),
            (status, _) => format!("{effort}  ·  {}", status.label()),
        };
        h_flex()
            .id(("compare-heading", index))
            .debug_selector(move || format!("compare-heading-{index}"))
            .w_full()
            .flex_none()
            .h(px(64.))
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .bg(cx.theme().muted.opacity(0.35))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(Self::marker(index, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(
                        div()
                            .font_semibold()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(answer.model.clone()),
                    )
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .child(details),
                    ),
            )
            .when(!answer.text.is_empty(), |row| {
                row.child(
                    Clipboard::new(("comparison-copy", index))
                        .value(answer.text.clone())
                        .tooltip("Copy reply as Markdown"),
                )
            })
            .when(answer.task.is_some(), |row| {
                row.child(tabbable_button(
                    Button::new(("comparison-stop", index))
                        .debug_selector(move || format!("compare-stop-{index}"))
                        .small()
                        .outline()
                        .label("Stop")
                        .accessibility_label(format!("Stop {}", answer.model))
                        .on_click(cx.listener(move |main, _, _, cx| {
                            if let Some(answers) = main
                                .comparison
                                .as_mut()
                                .and_then(|dialog| dialog.answers.as_mut())
                            {
                                answers[index].stop();
                                cx.notify();
                            }
                        })),
                    true,
                ))
            })
    }
}
