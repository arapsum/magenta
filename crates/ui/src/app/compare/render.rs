use super::*;
use gpui_kit::component::{
    Disableable as _, clipboard::Clipboard, input::Textarea, select::Select,
};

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
            .w_full()
            .min_h_0()
            .min_w_0()
            .max_w(if self.answers.is_some() {
                px(996.)
            } else {
                px(616.)
            })
            .h_full()
            .max_h(if self.answers.is_some() {
                px(720.)
            } else if compact {
                px(566.)
            } else {
                px(468.)
            })
            .rounded(px(14.))
            .shadow_lg()
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_size(px(13.))
            .overflow_hidden()
            .child(
                h_flex()
                    .px(px(18.))
                    .h(px(56.))
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_semibold()
                            .child("Compare models"),
                    )
                    .child(
                        Button::new("compare-close")
                            .debug_selector(|| "compare-close".into())
                            .ghost()
                            .small()
                            .accessibility_label("Close comparison")
                            .tooltip("Close comparison")
                            .when(running, |button| button.label("Stop and close"))
                            .icon(IconName::Close)
                            .on_click(cx.listener(|main, _, window, cx| {
                                main.dismiss_comparison(window, cx);
                            })),
                    ),
            )
            .child(self.answers.as_ref().map_or_else(
                || self.setup(main, compact, cx),
                |answers| self.results(answers, compact, running, cx),
            ));
        div()
            .absolute()
            .inset_0()
            .occlude()
            .p(px(12.))
            .flex()
            .items_center()
            .justify_center()
            .bg(theme.background.opacity(0.72))
            .child(dialog)
            .into_any_element()
    }

    fn setup(&self, main: &MainView, compact: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let theme = cx.theme();
        let budgets = self.budgets(main, cx);
        let selectors = h_flex()
            .w_full()
            .min_w_0()
            .gap(px(12.))
            .when(compact, gpui_kit::Styled::flex_col)
            .children(self.pickers.iter().enumerate().map(|(index, picker)| {
                let name = if index == 0 { "Model A" } else { "Model B" };
                v_flex()
                    .min_w_0()
                    .gap(px(6.))
                    .when(compact, gpui_kit::Styled::w_full)
                    .when(!compact, gpui_kit::Styled::flex_1)
                    .child(div().font_medium().child(name))
                    .child(
                        div()
                            .w_full()
                            .debug_selector(move || format!("compare-model-{index}"))
                            .child(
                                Select::new(picker)
                                    .id(("compare-model", index))
                                    .accessibility_label(name)
                                    .placeholder("Choose model")
                                    .search_placeholder("Find a model")
                                    .menu_max_h(px(212.))
                                    .disabled(main.models.is_empty()),
                            ),
                    )
                    .when_some(budgets.as_ref().ok(), |column, reports| {
                        let report = reports[index];
                        column.child(
                            div()
                                .text_size(px(12.))
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "~{} of {} input tokens",
                                    report.estimated_input_tokens, report.input_budget_tokens
                                )),
                        )
                    })
            }));
        let panel = v_flex().w_full().gap(px(15.)).p(px(18.))
            .child(v_flex().gap(px(6.)).child(div().font_medium().child("Question for both models"))
                .child(div().debug_selector(|| "compare-question".into())
                    .child(Textarea::new(&self.prompt).w_full().aria_label("Question for both models"))))
            .child(selectors)
            .child(div().text_size(px(12.)).font_medium().child(crate::backend::label(crate::settings::active_backend(cx))))
            .child(div().text_color(theme.muted_foreground).text_size(px(13.)).line_height(px(19.))
                .child("Only the text above goes to each model. Chat history, images, commands and project access stay out. Both requests may use your plan limits or incur charges."))
            .when_some(budgets.err(), |panel, error| panel.child(div()
                .debug_selector(|| "compare-unavailable".into())
                .text_color(theme.muted_foreground)
                .child(error)));
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .id("compare-setup")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(panel),
            )
            .child(
                Self::footer(cx).child("Temporary comparison").child(
                    Button::new("compare-start")
                        .debug_selector(|| "compare-start".into())
                        .primary()
                        .label("Send to both")
                        .disabled(budgets.is_err())
                        .on_click(
                            cx.listener(|main, _, window, cx| main.start_comparison(window, cx)),
                        ),
                ),
            )
            .into_any_element()
    }

    fn results(
        &self,
        answers: &[Answer; 2],
        compact: bool,
        running: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        v_flex()
            .min_h_0()
            .flex_1()
            .child(
                div()
                    .px(px(18.))
                    .py(px(12.))
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .overflow_hidden()
                    .child(self.prompt.read(cx).value()),
            )
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .px(px(12.))
                    .pb(px(12.))
                    .gap(px(12.))
                    .when(compact, gpui_kit::Styled::flex_col)
                    .children(
                        answers
                            .iter()
                            .enumerate()
                            .map(|(index, answer)| answer.panel(index, cx)),
                    ),
            )
            .child(
                Self::footer(cx)
                    .child("Copy answers before closing.")
                    .child(
                        Button::new("compare-edit")
                            .debug_selector(|| "compare-edit".into())
                            .outline()
                            .disabled(running)
                            .label(if compact { "Edit" } else { "Edit question" })
                            .on_click(cx.listener(|main, _, window, cx| {
                                if let Some(dialog) = &mut main.comparison {
                                    dialog.answers = None;
                                    dialog.prompt.focus_handle(cx).focus(window, cx);
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .into_any_element()
    }

    fn footer(cx: &App) -> gpui_kit::Div {
        h_flex()
            .flex_none()
            .h(px(60.))
            .px(px(16.))
            .gap(px(8.))
            .border_t_1()
            .border_color(cx.theme().border)
            .text_size(px(12.))
            .text_color(cx.theme().muted_foreground)
            .items_center()
            .justify_between()
    }
}

impl Answer {
    fn panel(&self, index: usize, cx: &Context<'_, MainView>) -> impl IntoElement {
        v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(px(10.))
            .bg(cx.theme().background.opacity(0.64))
            .child(
                h_flex()
                    .w_full()
                    .gap(px(8.))
                    .p(px(12.))
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_semibold()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(self.model.clone()),
                    )
                    .when(!self.text.is_empty(), |row| {
                        row.child(
                            Clipboard::new(("comparison-copy", index))
                                .value(self.text.clone())
                                .tooltip("Copy answer"),
                        )
                    })
                    .when(self.task.is_some(), |row| {
                        row.child(
                            Button::new(("comparison-stop", index))
                                .debug_selector(move || format!("compare-stop-{index}"))
                                .small()
                                .outline()
                                .label("Stop")
                                .accessibility_label(format!("Stop {}", self.model))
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
                        )
                    }),
            )
            .child(
                div()
                    .px(px(12.))
                    .pb(px(6.))
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(self.status.label()),
            )
            .child(
                div()
                    .id(("comparison-answer", index))
                    .debug_selector(move || format!("compare-answer-{index}"))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .p(px(12.))
                            .text_size(px(14.))
                            .line_height(px(22.))
                            .whitespace_normal()
                            .child(self.text.clone()),
                    ),
            )
    }
}
