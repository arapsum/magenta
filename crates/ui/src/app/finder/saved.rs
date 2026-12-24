use super::*;
use gpui_kit::{assets::IconName as Glyph, component::Disableable as _};
use magenta_core::{SavedSearchError, SavedSearchStore};

pub(in crate::app) struct SavedSearches {
    store: Arc<dyn SavedSearchStore>,
    pub(super) queries: Vec<String>,
    pub(super) open: bool,
    pub(super) error: Option<SavedSearchError>,
    task: Option<Task<()>>,
}

impl SavedSearches {
    const fn empty_state(&self) -> (&'static str, &'static str) {
        if self.task.is_some() {
            ("Loading saved searches…", "")
        } else if self.error.is_some() {
            (
                "Saved searches unavailable",
                "Close and reopen search to try again.",
            )
        } else {
            (
                "No saved searches",
                "Enter a search and select the bookmark to keep it on this device.",
            )
        }
    }

    pub(in crate::app) fn new(store: Arc<dyn SavedSearchStore>) -> Self {
        Self {
            store,
            queries: Vec::new(),
            open: false,
            error: None,
            task: None,
        }
    }
}

impl MainView {
    pub(super) fn update_saved_searches(
        &mut self,
        change: Option<(String, bool)>,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.finder_saved.task.is_some() {
            return;
        }
        self.finder_saved.error = None;
        let store = self.finder_saved.store.clone();
        self.finder_saved.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = window
                .background_executor()
                .spawn(async move {
                    match change {
                        None => store.load(),
                        Some((query, saved)) => store.set_saved(&query, saved),
                    }
                })
                .await;
            _ = view.update_in(window, |main, _, cx| {
                let saved = &mut main.finder_saved;
                saved.task = None;
                match result {
                    Ok(queries) => {
                        saved.queries = queries;
                        if saved.open {
                            main.finder_selected = main
                                .finder_selected
                                .min(saved.queries.len().saturating_sub(1));
                        }
                    }
                    Err(error) => saved.error = Some(error),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn focus_history_query(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.finder_input.update(cx, |input, cx| {
            input.focus_handle(cx).focus(window, cx);
            // Restoring a single-line value resets its viewport. The Saved
            // button also changes the available width. GPUI clamps after
            // layout, so keep the end visible only when the caret is there.
            if input.cursor() == input.text().len() {
                input.set_scroll_offset(gpui_kit::point(-gpui_kit::Pixels::MAX, px(0.)), cx);
            }
        });
    }

    pub(super) fn toggle_saved_searches(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.finder_selected = 0;
        self.focus_history_query(window, cx);
        if self.finder_saved.open {
            self.schedule_finder_search(window, cx);
        } else {
            self.finder_search_generation = self.finder_search_generation.wrapping_add(1);
            self.finder_search_task.take();
            self.finder_search_status = FinderSearchStatus::Idle;
            self.finder_scroll.scroll_to_item(0);
            self.finder_saved.open = true;
            cx.notify();
        }
    }

    pub(super) fn saved_search_controls(
        &self,
        width: gpui_kit::Pixels,
        cx: &Context<'_, Self>,
    ) -> gpui_kit::Div {
        let saved = &self.finder_saved;
        let query = self.finder_input.read(cx).value().trim().to_string();
        let selected = saved.queries.contains(&query);
        let label = if selected {
            "Remove from saved searches"
        } else {
            "Save search on this device"
        };
        let compact = width < px(475.);
        let valid = !matches!(self.finder_search_status, FinderSearchStatus::Invalid(_));
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(3.))
            // A saved search only contains text. Never silently drop an explicit folder.
            .when(
                !query.is_empty() && !saved.open && self.finder_filter.workspace_root.is_none(),
                |row| {
                    row.child(
                        Button::new("save-history-query")
                            .debug_selector(|| "save-history-query".into())
                            .ghost()
                            .small()
                            .p_0()
                            .size(px(27.))
                            .selected(selected)
                            .disabled(saved.task.is_some() || (!valid && !selected))
                            .accessibility_label(label)
                            .tooltip(label)
                            .child(
                                Icon::new(if selected {
                                    Glyph::Check
                                } else {
                                    Glyph::Bookmark
                                })
                                .size(px(15.))
                                .when(selected, |icon| icon.text_color(cx.theme().magenta)),
                            )
                            .on_click(cx.listener(move |main, _, window, cx| {
                                main.update_saved_searches(
                                    Some((query.clone(), !selected)),
                                    window,
                                    cx,
                                );
                                main.finder_input
                                    .read(cx)
                                    .focus_handle(cx)
                                    .focus(window, cx);
                            })),
                    )
                },
            )
            .child(
                Button::new("saved-searches")
                    .debug_selector(|| "saved-searches".into())
                    .ghost()
                    .small()
                    .h(px(27.))
                    .when(compact, |button| button.w(px(27.)).p_0())
                    .selected(saved.open)
                    .accessibility_label("Saved searches")
                    .tooltip("Saved searches")
                    .text_color(cx.theme().secondary_foreground)
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(5.))
                            .child(
                                Icon::new(Glyph::ListFilter)
                                    .size(px(14.))
                                    .when(saved.open, |icon| icon.text_color(cx.theme().magenta)),
                            )
                            .when(!compact, |this| {
                                this.child(div().text_size(px(12.)).child("Saved"))
                            }),
                    )
                    .on_click(
                        cx.listener(|main, _, window, cx| main.toggle_saved_searches(window, cx)),
                    ),
            )
    }

    pub(super) fn saved_search_rows(&self, cx: &Context<'_, Self>) -> AnyElement {
        let saved = &self.finder_saved;
        let mut rows = self.finder_list();
        if saved.queries.is_empty() {
            let (title, hint) = saved.empty_state();
            rows = rows.child(crate::components::visual::empty_state(
                Glyph::Bookmark,
                title,
                hint,
                cx,
            ));
        }
        for (index, query) in saved.queries.iter().enumerate() {
            let run = query.clone();
            let remove = query.clone();
            let selected = self.finder_selected == index;
            rows = rows.child(
                h_flex()
                    .w_full()
                    .flex_none()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        Button::new(("run-search", index))
                            .debug_selector(move || format!("run-search-{index}"))
                            .ghost()
                            .small()
                            .flex_1()
                            .min_w_0()
                            .h(px(39.))
                            .justify_start()
                            .rounded(px(7.))
                            .selected(selected)
                            .when(selected, |button| button.bg(cx.theme().accent))
                            .accessibility_label(format!("Run search {query}"))
                            .tooltip(query.clone())
                            .role(Role::ListBoxOption)
                            .child(
                                h_flex()
                                    .w_full()
                                    .items_center()
                                    .gap(px(10.))
                                    .child(
                                        Icon::new(Glyph::Search)
                                            .size(px(14.))
                                            .text_color(cx.theme().muted_foreground),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_ellipsis()
                                            .text_size(px(13.))
                                            .child(query.clone()),
                                    ),
                            )
                            .on_click(cx.listener(move |main, _, window, cx| {
                                main.set_history_query(run.clone(), window, cx);
                            })),
                    )
                    .child(
                        Button::new(("remove-search", index))
                            .debug_selector(move || format!("remove-search-{index}"))
                            .ghost()
                            .small()
                            .size(px(29.))
                            .p_0()
                            .disabled(saved.task.is_some())
                            .accessibility_label(format!("Remove saved search {query}"))
                            .tooltip("Remove saved search")
                            .child(
                                Icon::new(Glyph::X)
                                    .size(px(14.))
                                    .text_color(cx.theme().muted_foreground),
                            )
                            .on_click(cx.listener(move |main, _, window, cx| {
                                main.update_saved_searches(
                                    Some((remove.clone(), false)),
                                    window,
                                    cx,
                                );
                                main.finder_input
                                    .read(cx)
                                    .focus_handle(cx)
                                    .focus(window, cx);
                            })),
                    ),
            );
        }
        rows.into_any_element()
    }
}
