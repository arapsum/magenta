use super::*;
use crate::components::visual::empty_state;
use gpui_kit::component::{
    checkbox::Checkbox,
    input::{RopeExt as _, Textarea},
};

impl MainView {
    pub(in crate::app::finder) fn code_search_entry(
        width: gpui_kit::Pixels,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        h_flex()
            .flex_none()
            .px(px(11.))
            .py(px(6.))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("finder-search-in-project")
                    .debug_selector(|| "finder-search-in-project".into())
                    .small()
                    .ghost()
                    .rounded(px(6.))
                    .tooltip_with_action("Search file contents", &FinderAction::Code, None)
                    .child(
                        h_flex()
                            .gap(px(7.))
                            .child(Icon::new(IconName::Search).size(px(14.)))
                            .child("Search in project")
                            .when(width >= px(390.), |row| {
                                row.child(super::super::shell::keycap(CODE_SEARCH_SHORTCUT, cx))
                            }),
                    )
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.open_project_search(None, window, cx);
                    })),
            )
    }

    pub(in crate::app::finder) fn code_query(&self, cx: &Context<'_, Self>) -> AnyElement {
        let Some(search) = &self.finder_code else {
            return div().into_any_element();
        };
        let rows = if search.query.read(cx).text().lines_len() > 1 {
            px(56.)
        } else {
            px(40.)
        };
        h_flex()
            .id("finder-code-query")
            .debug_selector(|| "finder-code-query".into())
            .key_context("ProjectCodeQuery")
            .w_full()
            .min_w_0()
            .gap(px(5.))
            .items_start()
            .child(
                div().flex_none().pt(px(11.)).pl(px(7.)).child(
                    Icon::new(IconName::Search)
                        .size(px(17.))
                        .text_color(cx.theme().muted_foreground),
                ),
            )
            .child(
                Textarea::new(&search.query)
                    .appearance(false)
                    .bordered(false)
                    .h(rows)
                    .flex_1()
                    .min_w_0()
                    .px(px(6.))
                    .accessibility_id("finder-code-input")
                    .aria_label("Search in project"),
            )
            .into_any_element()
    }

    pub(in crate::app::finder) fn code_rows(&self, cx: &Context<'_, Self>) -> AnyElement {
        let matches = self.code_matches(cx);
        let status = self.code_status(cx);
        v_flex()
            .flex_1()
            .min_h_0()
            .when_some(self.active_code_search(cx), |column, search| {
                column.child(Self::code_filters(search, cx))
            })
            .when_some(status, |column, text| {
                column.child(
                    div()
                        .id("finder-code-status")
                        .debug_selector(|| "finder-code-status".into())
                        .role(Role::Status)
                        .flex_none()
                        .px(px(15.))
                        .pt(px(8.))
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(text),
                )
            })
            .child(
                self.finder_list()
                    .when(matches.is_empty() && status.is_none(), |list| {
                        list.child(empty_state(
                            gpui_kit::assets::IconName::Search,
                            "Search file contents",
                            "Enter text to find it in this project.",
                            cx,
                        ))
                    })
                    .children(
                        matches
                            .iter()
                            .enumerate()
                            .map(|(index, hit)| self.code_result_row(index, hit, cx)),
                    ),
            )
            .into_any_element()
    }

    fn code_status(&self, cx: &App) -> Option<&'static str> {
        let Some(search) = self.active_code_search(cx) else {
            return Some("Reopen search from the active project.");
        };
        if search.jump_blocked {
            return Some("Close the file’s review tab to open this search match.");
        }
        match self.finder_search_status {
            FinderSearchStatus::Searching => Some("Searching project files…"),
            FinderSearchStatus::Invalid(message) => Some(message),
            FinderSearchStatus::Failed => {
                Some("Couldn’t search this project. Check the folder and try again.")
            }
            FinderSearchStatus::Ready if search.results.incomplete => {
                Some("Search covered part of the project. Use file filters to narrow it.")
            }
            FinderSearchStatus::Ready if search.results.matches.is_empty() => {
                Some("No matches in this project.")
            }
            FinderSearchStatus::Idle | FinderSearchStatus::Ready => None,
        }
    }

    fn code_filters(code: &CodeSearch, cx: &Context<'_, Self>) -> gpui_kit::Div {
        let field = |id, label, input: &Entity<InputState>| {
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(cx.theme().muted_foreground)
                        .child(label),
                )
                .child(
                    div().id(id).debug_selector(move || String::from(id)).child(
                        Input::new(input)
                            .small()
                            .aria_label(label)
                            .accessibility_id(id)
                            .h(px(28.))
                            .w_full(),
                    ),
                )
        };
        v_flex()
            .flex_none()
            .gap(px(8.))
            .px(px(14.))
            .py(px(10.))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        Checkbox::new("finder-code-match-case")
                            .debug_selector(|| "finder-code-match-case".into())
                            .label("Match case")
                            .small()
                            .checked(code.match_case)
                            .on_change(cx.listener(|main, checked: &bool, window, cx| {
                                if let Some(search) = &mut main.finder_code {
                                    search.match_case = *checked;
                                    main.schedule_finder_search(window, cx);
                                }
                            })),
                    )
                    .child(
                        Checkbox::new("finder-code-whole-word")
                            .debug_selector(|| "finder-code-whole-word".into())
                            .label("Whole word")
                            .small()
                            .checked(code.whole_word)
                            .on_change(cx.listener(|main, checked: &bool, window, cx| {
                                if let Some(search) = &mut main.finder_code {
                                    search.whole_word = *checked;
                                    main.schedule_finder_search(window, cx);
                                }
                            })),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(field("finder-code-include", "Include files", &code.include))
                    .child(field("finder-code-exclude", "Exclude files", &code.exclude)),
            )
    }

    fn code_result_row(
        &self,
        index: usize,
        hit: &ProjectSearchResult,
        cx: &Context<'_, Self>,
    ) -> Button {
        let selected = self.finder_selected == index;
        let generation = self.finder_search_generation;
        let line = hit.line.saturating_add(1);
        let column = hit.column.saturating_add(1);
        let path = hit.path.clone();
        let snippet = StyledText::new(SharedString::from(hit.snippet.clone())).with_highlights([(
            hit.highlight.clone(),
            HighlightStyle {
                color: Some(cx.theme().foreground),
                background_color: Some(cx.theme().magenta.opacity(0.22)),
                font_weight: Some(FontWeight::BOLD),
                ..Default::default()
            },
        )]);
        Button::new(("finder-code-result", index))
            .debug_selector(move || format!("finder-code-result-{index}"))
            .ghost()
            .small()
            .tab_stop(false)
            .role(Role::ListBoxOption)
            .selected(selected)
            .accessibility_label(format!(
                "Open {path}, line {line}, column {column}. {}",
                hit.snippet
            ))
            .tooltip(format!("{path}:{line}:{column}"))
            .w_full()
            .flex_none()
            .h(px(49.))
            .px(px(9.))
            .rounded(px(8.))
            .when(selected, |row| {
                row.bg(cx.theme().accent)
                    .text_color(cx.theme().accent_foreground)
            })
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        h_flex()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.))
                                    .font_medium()
                                    .child(path),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(11.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(format!("{line}:{column}")),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .font_family(cx.theme().mono_font_family.clone())
                            .text_size(px(11.))
                            .text_color(if selected {
                                cx.theme().accent_foreground
                            } else {
                                cx.theme().muted_foreground
                            })
                            .child(snippet),
                    ),
            )
            .on_click(cx.listener(move |main, _, window, cx| {
                main.open_code_result(index, generation, window, cx);
            }))
    }
}
