use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Selectable as _, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    clipboard::Clipboard,
    h_flex,
    text::TableData,
    v_flex,
};
use gpui_kit::{
    AnyElement, App, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, prelude::FluentBuilder as _, px,
    relative,
};
use magenta_core::MessageId;

use crate::components::visual::tabbable_button;

const MAX_ROWS: usize = 40;
const MAX_COLUMNS: usize = 12;
const MAX_LABEL_BYTES: usize = 128;
const ROWS_PER_PAGE: usize = 8;

#[derive(Default)]
struct ChartView {
    open: bool,
    series: usize,
    page: usize,
}

struct Series {
    column: usize,
    values: Vec<f64>,
    low: f64,
    high: f64,
}

impl Series {
    fn from_column(table: &TableData, column: usize) -> Option<Self> {
        if !valid_label(&table.headers[column]) {
            return None;
        }
        let mut low = 0.0_f64;
        let mut high = 0.0_f64;
        let values = table
            .rows
            .iter()
            .map(|row| {
                let cell = row.get(column)?.trim();
                if cell.len() > 32 {
                    return None;
                }
                let value: f64 = cell.parse().ok()?;
                if !value.is_finite() {
                    return None;
                }
                low = low.min(value);
                high = high.max(value);
                Some(value)
            })
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            column,
            values,
            low,
            high,
        })
    }

    #[allow(clippy::cast_possible_truncation)]
    fn position(&self, value: f64) -> f32 {
        let scale = self.low.abs().max(self.high);
        if scale == 0. {
            return 0.;
        }
        // Scale before subtracting to keep both extremes of the f64 range usable.
        let low = self.low / scale;
        let high = self.high / scale;
        ((value / scale - low) / (high - low)) as f32
    }
}

fn valid_label(value: &str) -> bool {
    value.len() <= MAX_LABEL_BYTES && !value.trim().is_empty()
}

fn numeric_series(table: &TableData) -> Vec<Series> {
    if !(2..=MAX_COLUMNS).contains(&table.headers.len())
        || !(1..=MAX_ROWS).contains(&table.rows.len())
        || !valid_label(&table.headers[0])
        || !table.rows.iter().all(|row| {
            row.len() == table.headers.len() && row.first().is_some_and(|label| valid_label(label))
        })
    {
        return Vec::new();
    }
    (1..table.headers.len())
        .filter_map(|column| Series::from_column(table, column))
        .collect()
}

/// The Markdown renderer keeps the table on screen above these native controls.
pub(super) fn table_chart(
    table: &TableData,
    message: MessageId,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let series = numeric_series(table);
    let Some(span) = &table.span else {
        return div().into_any_element();
    };
    if series.is_empty() {
        return div().into_any_element();
    }

    let key = format!("reply-chart-{}-{}", message.0, span.start);
    let state = window.use_keyed_state(key.clone(), cx, |_, _| ChartView::default());
    let open = state.read(cx).open;
    v_flex()
        .id(key)
        .w_full()
        .min_w_0()
        .gap(px(5.))
        .child(
            h_flex()
                .gap(px(6.))
                .child(tabbable_button(
                    Button::new("table-chart-toggle")
                        .debug_selector(|| "table-chart-toggle".into())
                        .outline()
                        .xsmall()
                        .label(if open { "Hide chart" } else { "View chart" })
                        .on_click({
                            let state = state.clone();
                            move |_, _, cx| {
                                state.update(cx, |state, cx| {
                                    state.open = !state.open;
                                    cx.notify();
                                });
                            }
                        }),
                    true,
                ))
                .when(open, |bar| {
                    bar.child(
                        Clipboard::new("copy-chart-data")
                            .value(table.markdown.clone())
                            .tooltip("Copy table data"),
                    )
                }),
        )
        .when(open, |body| {
            body.child(chart_body(table, &series, &state, cx))
        })
        .into_any_element()
}

fn chart_body(
    table: &TableData,
    series: &[Series],
    state: &Entity<ChartView>,
    cx: &App,
) -> impl IntoElement {
    let current = state.read(cx);
    let selected = current.series.min(series.len().saturating_sub(1));
    let series_view = &series[selected];
    let name = &table.headers[series_view.column];
    let pages = table.rows.len().div_ceil(ROWS_PER_PAGE);
    let page = current.page.min(pages - 1);
    let first = page * ROWS_PER_PAGE;
    let end = (first + ROWS_PER_PAGE).min(table.rows.len());

    v_flex()
        .debug_selector(|| "answer-chart".into())
        .w_full()
        .min_w_0()
        .gap(px(7.))
        .p(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().muted.opacity(0.28))
        .child(
            div()
                .debug_selector(move || format!("chart-series-title-{selected}"))
                .truncate()
                .font_medium()
                .text_size(px(13.))
                .child(format!("{name} by {}", table.headers[0])),
        )
        .when(series.len() > 1, |body| {
            body.child(
                h_flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .children(series.iter().enumerate().map(|(index, series)| {
                        let name = table.headers[series.column].clone();
                        let state = state.clone();
                        tabbable_button(
                            Button::new(("chart-series", index))
                                .debug_selector(move || format!("chart-series-{index}"))
                                .xsmall()
                                .outline()
                                .max_w(px(170.))
                                .selected(selected == index)
                                .tooltip(name.clone())
                                .accessibility_label(format!("Chart {name}"))
                                .child(div().min_w_0().truncate().child(name))
                                .on_click(move |_, _, cx| {
                                    state.update(cx, |state, cx| {
                                        state.series = index;
                                        cx.notify();
                                    });
                                }),
                            true,
                        )
                    })),
            )
        })
        .children((first..end).map(|index| {
            let row = &table.rows[index];
            let value = &row[series_view.column];
            let zero = series_view.position(0.);
            let end = series_view.position(series_view.values[index]);
            let label = format!("{}: {value}", row[0]);
            h_flex()
                .id(("chart-row", index))
                .debug_selector(move || format!("chart-row-{index}"))
                .items_center()
                .min_w_0()
                .gap(px(8.))
                .aria_label(label.clone())
                .tooltip(move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(label.clone()).build(window, cx)
                })
                .child(
                    div()
                        .w(relative(0.3))
                        .truncate()
                        .text_size(px(12.))
                        .child(row[0].clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .relative()
                        .h(px(10.))
                        .rounded(px(3.))
                        .overflow_hidden()
                        .bg(cx.theme().border.opacity(0.66))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .left(relative(zero.min(end)))
                                .size_full()
                                .w(relative((end - zero).abs()))
                                .bg(cx.theme().primary),
                        )
                        .child(
                            div()
                                .absolute()
                                .left(relative(zero))
                                .w(px(1.))
                                .h_full()
                                .bg(cx.theme().muted_foreground),
                        ),
                )
                .child(
                    div()
                        .w(relative(0.26))
                        .truncate()
                        .text_right()
                        .text_size(px(12.))
                        .font_family(cx.theme().mono_font_family.clone())
                        .child(value.clone()),
                )
        }))
        .when(pages > 1, |body| {
            body.child(
                h_flex()
                    .items_center()
                    .gap(px(6.))
                    .child(page_button("Previous", page.checked_sub(1), state))
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{}–{end} of {}", first + 1, table.rows.len())),
                    )
                    .child(page_button(
                        "Next",
                        (page + 1 < pages).then_some(page + 1),
                        state,
                    )),
            )
        })
}

fn page_button(
    label: &'static str,
    next: Option<usize>,
    state: &Entity<ChartView>,
) -> impl IntoElement {
    let state = state.clone();
    tabbable_button(
        Button::new(label)
            .ghost()
            .xsmall()
            .label(label)
            .disabled(next.is_none())
            .on_click(move |_, _, cx| {
                if let Some(next) = next {
                    state.update(cx, |state, cx| {
                        state.page = next;
                        cx.notify();
                    });
                }
            }),
        next.is_some(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(rows: &[&[&str]]) -> TableData {
        TableData {
            headers: vec!["Target".into(), "Duration".into(), "Notes".into()],
            rows: rows
                .iter()
                .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
                .collect(),
            ..TableData::default()
        }
    }

    #[test]
    fn charts_numeric_columns_only_and_keeps_negative_and_zero_values() {
        let example = table(&[
            &["a", "-5", "old"],
            &["b", "0", "same"],
            &["c", "2.5e1", "new"],
        ]);
        let series = numeric_series(&example);
        assert_eq!(series.len(), 1);
        assert_eq!(series[0].column, 1);
        assert_eq!(series[0].values, [-5., 0., 25.]);
        assert!(series[0].position(-5.) < series[0].position(0.));
        assert!(series[0].position(0.) < series[0].position(25.));
    }

    #[test]
    fn avoids_overflow_and_handles_all_zero_series() {
        let extremes = numeric_series(&table(&[&["a", "-1.7e308", "x"], &["b", "1.7e308", "x"]]));
        assert!((extremes[0].position(0.) - 0.5).abs() < f32::EPSILON);
        assert!(extremes[0].position(1.7e308).is_finite());
        let zeros = numeric_series(&table(&[&["a", "-0", "x"]]));
        assert!(zeros[0].position(0.).abs() < f32::EPSILON);
    }

    #[test]
    fn incompatible_tables_are_left_as_text() {
        for rows in [
            &[&["a", "NaN", "detail"][..]][..],
            &[&["a", "1e309", "detail"][..]][..],
            &[&["a", "20 ms", "detail"][..]][..],
            &[&["", "20", "detail"][..]][..],
            &[&["a", "20"][..]][..],
            &[],
        ] {
            assert!(numeric_series(&table(rows)).is_empty());
        }
        let too_many = vec![&["a", "1", "detail"][..]; MAX_ROWS + 1];
        assert!(numeric_series(&table(&too_many)).is_empty());
    }

    #[gpui_kit::test]
    fn saved_numeric_reply_can_toggle_chart_and_change_series(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{AppContext as _, Modifiers, VisualTestContext, size};
        use magenta_core::ConversationPage;

        use crate::components::{
            conversation::{
                ConversationView,
                tests::{conversation, stored_page},
            },
            prompt_input::PromptComposer,
        };

        cx.update(gpui_kit::init);
        let mut page = ConversationPage {
            conversation: conversation(),
            page: stored_page(0..1),
        };
        page.page.messages[0].message.content = String::from(
            "| Target | Before | After |\n| --- | ---: | ---: |\n| Build | 8 | 2 |\n| Test | 5 | 4 |\n",
        );
        let window = cx.open_window(size(px(640.), px(700.)), |window, cx| {
            let composer = cx.new(|cx| PromptComposer::new(window, cx));
            let mut view = ConversationView::new(composer, window, cx);
            view.load_page(page, cx);
            window.activate_window();
            view
        });
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        let click = |visual: &mut VisualTestContext, selector| {
            let bounds = visual.debug_bounds(selector).unwrap();
            visual.simulate_click(bounds.center(), Modifiers::default());
            visual.run_until_parked();
        };
        assert!(visual.debug_bounds("answer-chart").is_none());
        click(&mut visual, "table-chart-toggle");
        assert!(visual.debug_bounds("answer-chart").is_some());
        assert!(visual.debug_bounds("chart-series-title-0").is_some());
        assert!(visual.debug_bounds("chart-row-1").is_some());
        click(&mut visual, "chart-series-1");
        assert!(visual.debug_bounds("chart-series-title-1").is_some());
        click(&mut visual, "table-chart-toggle");
        assert!(visual.debug_bounds("answer-chart").is_none());
        assert!(visual.debug_bounds("table-chart-toggle").is_some());
    }
}
