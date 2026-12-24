use super::delimited::{DelimitedTable, MAX_CELL_BYTES, MAX_COLUMNS, MAX_RECORDS, TableError};
use super::*;
use gpui_kit::{
    FocusHandle,
    component::{Selectable as _, clipboard::Clipboard},
};

const ROWS_PER_PAGE: usize = 16;
const COLUMNS_PER_PAGE: usize = 6;
const MIN_CELL_WIDTH: gpui_kit::Pixels = px(116.);
const INDEX_WIDTH: gpui_kit::Pixels = px(44.);

#[derive(Clone, Copy)]
enum Axis {
    Rows,
    Columns,
}

pub(in crate::components::agent_workbench) struct DataViewer {
    table: Result<DelimitedTable, TableError>,
    focus: FocusHandle,
    row_page: usize,
    column_page: usize,
    selected: Option<(usize, usize)>,
}

impl DataViewer {
    pub(super) fn new(table: Result<DelimitedTable, TableError>, cx: &Context<'_, Self>) -> Self {
        Self {
            table,
            focus: cx.focus_handle().tab_stop(true),
            row_page: 0,
            column_page: 0,
            selected: None,
        }
    }

    pub(super) fn update_table(&mut self, table: Result<DelimitedTable, TableError>) {
        if self.table != table {
            self.table = table;
            self.row_page = 0;
            self.column_page = 0;
            self.selected = None;
        }
    }

    pub(super) const fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    fn navigate(
        page: usize,
        axis: Axis,
        cx: &Context<'_, Self>,
    ) -> impl Fn(&gpui_kit::ClickEvent, &mut Window, &mut App) + 'static + use<> {
        let viewer = cx.entity();
        move |_, _, cx| {
            viewer.update(cx, |viewer, cx| {
                match axis {
                    Axis::Rows => viewer.row_page = page,
                    Axis::Columns => viewer.column_page = page,
                }
                viewer.selected = None;
                cx.notify();
            });
        }
    }

    fn pager(
        axis: Axis,
        page: usize,
        total: usize,
        size: usize,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let start = page * size;
        let end = (start + size).min(total);
        let (id, label) = match axis {
            Axis::Rows => ("row", "Rows"),
            Axis::Columns => ("column", "Columns"),
        };
        let previous = page > 0;
        let next = end < total;
        let button = |direction, destination, enabled: bool| {
            let (action, icon) = if direction {
                ("next", IconName::ChevronRight)
            } else {
                ("previous", IconName::ChevronLeft)
            };
            let button_id = format!("table-{action}-{id}-page");
            tabbable_button(
                Button::new(button_id.clone())
                    .debug_selector(move || button_id)
                    .ghost()
                    .compact()
                    .xsmall()
                    .icon(icon)
                    .accessibility_label(format!("{action} {id} page"))
                    .disabled(!enabled)
                    .on_click(Self::navigate(destination, axis, cx)),
                enabled,
            )
        };
        h_flex()
            .flex_none()
            .gap(px(3.))
            .child(button(false, page.saturating_sub(1), previous))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground)
                    .child(if total == 0 {
                        format!("{label} 0")
                    } else {
                        format!("{label} {}–{end} of {total}", start + 1)
                    }),
            )
            .child(button(true, page + 1, next))
    }

    fn row(
        &self,
        table: &DelimitedTable,
        row: usize,
        columns: Range<usize>,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let header = row == 0;
        let viewer = cx.entity();
        h_flex()
            .id(("data-row", row))
            .debug_selector(move || format!("data-row-{row}"))
            .role(gpui_kit::Role::Row)
            .w_full()
            .h(px(if header { 32. } else { 29. }))
            .flex_none()
            .border_b_1()
            .border_color(theme.border.opacity(0.6))
            .bg(if header || row.is_multiple_of(2) {
                theme.muted.opacity(if header { 0.95 } else { 0.28 })
            } else {
                theme.transparent
            })
            .child(
                div()
                    .id("record-number")
                    .role(gpui_kit::Role::RowHeader)
                    .flex_none()
                    .w(INDEX_WIDTH)
                    .pr(px(8.))
                    .text_right()
                    .text_size(px(10.))
                    .text_color(theme.muted_foreground)
                    .child(if header { "#".into() } else { row.to_string() }),
            )
            .children(columns.map(|column| {
                let value = table.records[row].get(column);
                let viewer = viewer.clone();
                let selected = self.selected == Some((row, column));
                let Some(value) = value else {
                    return div()
                        .id(("missing-cell", column))
                        .role(gpui_kit::Role::Cell)
                        .flex_1()
                        .min_w(MIN_CELL_WIDTH)
                        .h_full()
                        .border_l_1()
                        .border_color(theme.border.opacity(0.6))
                        .into_any_element();
                };
                let display = if value.is_empty() {
                    "∅".to_owned()
                } else {
                    compact_cell(value)
                };
                let label = if header { "Header" } else { "Cell" };
                div()
                    .id(("cell-container", column))
                    .role(if header {
                        gpui_kit::Role::ColumnHeader
                    } else {
                        gpui_kit::Role::Cell
                    })
                    .flex_1()
                    .min_w(MIN_CELL_WIDTH)
                    .h_full()
                    .border_l_1()
                    .border_color(theme.border.opacity(0.6))
                    .child(tabbable_button(
                        Button::new(("data-cell", column))
                            .debug_selector(move || format!("data-cell-{row}-{column}"))
                            .ghost()
                            .small()
                            .w_full()
                            .h_full()
                            .rounded_none()
                            .justify_start()
                            .selected(selected)
                            .accessibility_label(format!(
                                "{label} {}, {}: {display}",
                                row + 1,
                                column + 1
                            ))
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.))
                                    .when(header, gpui_kit::component::StyledExt::font_medium)
                                    .child(display),
                            )
                            .on_click(move |_, _, cx| {
                                viewer.update(cx, |viewer, cx| {
                                    viewer.selected = Some((row, column));
                                    cx.notify();
                                });
                            }),
                        true,
                    ))
                    .into_any_element()
            }))
    }

    fn detail(&self, table: &DelimitedTable, cx: &App) -> Option<impl IntoElement> {
        let (row, column) = self.selected?;
        let value = table.records.get(row)?.get(column)?.clone();
        let location = if row == 0 {
            format!("Header · Column {}", column + 1)
        } else {
            format!("Row {row} · Column {}", column + 1)
        };
        Some(
            v_flex()
                .id("data-cell-detail")
                .debug_selector(|| "data-cell-detail".into())
                .w_full()
                .flex_none()
                .gap(px(4.))
                .p(px(8.))
                .border_t_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .justify_between()
                        .child(div().text_size(px(11.)).font_medium().child(location))
                        .child(
                            Clipboard::new("copy-data-cell")
                                .value(value.clone())
                                .tooltip("Copy cell"),
                        ),
                )
                .child(
                    div()
                        .id("data-cell-value")
                        .max_h(px(70.))
                        .text_size(px(12.))
                        .font_family(cx.theme().mono_font_family.clone())
                        .overflow_y_scrollbar()
                        .child(if value.is_empty() {
                            "Empty cell".into()
                        } else {
                            value
                        }),
                ),
        )
    }

    fn grid(&self, table: &DelimitedTable, cx: &Context<'_, Self>) -> AnyElement {
        if table.records.is_empty() {
            return notice("This table is empty.", cx);
        }
        let rows = table.records.len().saturating_sub(1);
        let first_row = self.row_page * ROWS_PER_PAGE + 1;
        let last_row = (first_row + ROWS_PER_PAGE).min(table.records.len());
        let first_column = self.column_page * COLUMNS_PER_PAGE;
        let last_column = (first_column + COLUMNS_PER_PAGE).min(table.columns);
        let columns = first_column..last_column;
        let track_width = columns
            .clone()
            .fold(INDEX_WIDTH, |width, _| width + MIN_CELL_WIDTH);

        v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .child(
                h_flex()
                    .flex_wrap()
                    .flex_none()
                    .gap(px(8.))
                    .px(px(6.))
                    .py(px(4.))
                    .child(Self::pager(
                        Axis::Rows,
                        self.row_page,
                        rows,
                        ROWS_PER_PAGE,
                        cx,
                    ))
                    .child(Self::pager(
                        Axis::Columns,
                        self.column_page,
                        table.columns,
                        COLUMNS_PER_PAGE,
                        cx,
                    )),
            )
            .children(limits(table).map(|limits| {
                div()
                    .flex_none()
                    .px(px(10.))
                    .pb(px(6.))
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground)
                    .child(limits)
            }))
            .child(
                div()
                    .id(("data-grid-rows", self.row_page))
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .id(("data-grid-columns", self.column_page))
                            .w_full()
                            .overflow_x_scrollbar()
                            .child(
                                v_flex()
                                    .id("data-table")
                                    .role(gpui_kit::Role::Table)
                                    .min_w_full()
                                    .w(track_width)
                                    .border_t_1()
                                    .border_color(cx.theme().border)
                                    .child(self.row(table, 0, columns.clone(), cx))
                                    .children(
                                        (first_row..last_row)
                                            .map(|row| self.row(table, row, columns.clone(), cx)),
                                    ),
                            ),
                    ),
            )
            .children(self.detail(table, cx))
            .into_any_element()
    }
}

impl Render for DataViewer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .id("data-preview")
            .debug_selector(|| "data-preview".into())
            .track_focus(&self.focus)
            .size_full()
            .min_w_0()
            .child(match &self.table {
                Ok(table) => self.grid(table, cx),
                Err(TableError::Malformed(record)) => notice(
                    format!("Invalid quoting in record {record}. Open Source to inspect the file."),
                    cx,
                ),
                Err(TableError::Binary) => notice(
                    "This file contains binary characters. Open Source to inspect it.",
                    cx,
                ),
            })
    }
}

fn compact_cell(value: &str) -> String {
    let mut chars = value.chars();
    let mut display: String = chars
        .by_ref()
        .take(64)
        .map(|character| match character {
            '\n' => '↵',
            '\t' => '⇥',
            '\r' => ' ',
            other if other.is_control() => '�',
            other => other,
        })
        .collect();
    if chars.next().is_some() {
        display.push('…');
    }
    display
}

fn limits(table: &DelimitedTable) -> Option<String> {
    let mut limits = Vec::new();
    if table.omitted_records {
        limits.push(format!("first {} data rows", MAX_RECORDS - 1));
    }
    if table.omitted_columns {
        limits.push(format!("first {MAX_COLUMNS} columns"));
    }
    if table.shortened_cells {
        limits.push(format!("cells shortened to {} KiB", MAX_CELL_BYTES / 1024));
    }
    (!limits.is_empty()).then(|| {
        format!(
            "Showing {}. Open Source for the original file.",
            limits.join(" · ")
        )
    })
}
