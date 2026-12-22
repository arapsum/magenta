mod files;
mod idle;
mod open_tabs;
mod palette;
mod rows;

use super::*;
pub(super) use files::FileSearch;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum FinderScope {
    Chats,
    Bookmarks,
    Tabs,
    Files,
    Actions,
}

#[derive(Clone, Debug, PartialEq, Eq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub(super) enum FinderAction {
    Close,
    Next,
    Previous,
    Confirm,
    OpenBeside,
    Bookmarks,
    Tabs,
    Files,
    Actions,
}

const BOOKMARK_LIMIT: usize = 50;

struct FinderRow {
    result: ConversationSearchResult,
    updated: SharedString,
}

impl MainView {
    pub(super) fn schedule_finder_search(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.finder_search_generation = self.finder_search_generation.wrapping_add(1);
        let generation = self.finder_search_generation;
        self.finder_search_task.take();
        let query = self.finder_input.read(cx).value().trim().to_owned();
        self.finder_results.clear();
        self.finder_scroll.scroll_to_item(0);
        let scope = self.finder_scope;
        if scope == FinderScope::Files {
            self.filter_file_paths(&query, cx);
            return;
        }
        if matches!(scope, FinderScope::Tabs | FinderScope::Actions)
            || (query.is_empty() && scope == FinderScope::Chats)
        {
            self.finder_search_status = FinderSearchStatus::Idle;
            cx.notify();
            return;
        }

        self.finder_search_status = FinderSearchStatus::Searching;
        let history = self.history.clone();
        self.finder_search_task = Some(cx.spawn_in(window, async move |view, window| {
            window
                .background_executor()
                .timer(Duration::from_millis(if cfg!(test) { 0 } else { 120 }))
                .await;
            let results = if scope == FinderScope::Bookmarks {
                history.bookmarks(query, BOOKMARK_LIMIT + 1).await
            } else {
                history.search(query, 30).await
            };
            _ = view.update_in(window, |main, _, cx| {
                if main.finder_search_generation != generation {
                    return;
                }
                main.finder_search_task = None;
                match results {
                    Ok(results) => {
                        main.finder_results = results;
                        main.finder_search_status = FinderSearchStatus::Ready;
                    }
                    Err(error) => {
                        tracing::error!(
                            kind = ?error.kind,
                            operation = "history.search",
                            "conversation search failed"
                        );
                        main.finder_results.clear();
                        main.finder_search_status = FinderSearchStatus::Failed;
                    }
                }
                main.finder_selected = 0;
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn finder_rows(&self, query: &str, cx: &Context<'_, Self>) -> Vec<FinderRow> {
        if query.is_empty() && self.finder_scope == FinderScope::Chats {
            return self
                .sidebar
                .read(cx)
                .matching_conversations("")
                .into_iter()
                .map(|(id, title, updated)| FinderRow {
                    result: ConversationSearchResult {
                        conversation_id: id,
                        message_id: None,
                        message_sequence: None,
                        title: title.to_string(),
                        title_highlights: Vec::new(),
                        snippet: String::new(),
                        snippet_highlights: Vec::new(),
                        updated_at: magenta_core::Timestamp(0),
                    },
                    updated,
                })
                .collect();
        }
        self.finder_results
            .iter()
            .filter(|result| !self.sidebar.read(cx).is_archived(result.conversation_id))
            .take(BOOKMARK_LIMIT)
            .cloned()
            .map(|result| FinderRow {
                updated: relative_timestamp(result.updated_at).into(),
                result,
            })
            .collect()
    }

    pub(crate) fn move_finder_selection(&mut self, offset: isize, cx: &mut Context<'_, Self>) {
        if !self.finder_open.is_open() {
            return;
        }

        let query = self.finder_input.read(cx).value().trim().to_owned();
        let count = match self.finder_scope {
            FinderScope::Files => self.file_matches(cx).len(),
            FinderScope::Tabs => self.tab_results(&query, cx).len(),
            FinderScope::Actions => self.palette_results(&query, cx).len(),
            FinderScope::Chats => self.finder_rows(&query, cx).len() + 1,
            FinderScope::Bookmarks => self.finder_rows(&query, cx).len(),
        };
        if count == 0 {
            return;
        }
        self.finder_selected = (self.finder_selected.cast_signed() + offset)
            .rem_euclid(count.cast_signed())
            .cast_unsigned();
        self.finder_scroll.scroll_to_item(self.finder_selected);
        cx.notify();
    }

    pub(crate) fn confirm_finder_selection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.finder_open.is_open() {
            return;
        }

        let query = self.finder_input.read(cx).value().trim().to_owned();
        if self.finder_search_status == FinderSearchStatus::Searching {
            return;
        }
        if self.finder_scope == FinderScope::Files {
            if let Some(path) = self.file_matches(cx).get(self.finder_selected).cloned() {
                self.open_finder_file(path, window, cx);
            }
            return;
        }
        if self.finder_scope == FinderScope::Tabs {
            if let Some(tab) = self.tab_results(&query, cx).get(self.finder_selected) {
                self.select_finder_tab(tab.key, window, cx);
            }
            return;
        }
        if self.finder_scope == FinderScope::Actions {
            if let Some(command) = self.palette_results(&query, cx).get(self.finder_selected) {
                self.run_palette_command(*command, window, cx);
            }
            return;
        }
        let matches = self.finder_rows(&query, cx);
        if let Some(row) = matches.get(self.finder_selected) {
            self.select_finder_result(row.result.clone(), window, cx);
        } else if self.finder_scope == FinderScope::Chats {
            self.new_chat_from_finder(window, cx);
        }
    }

    fn switch_finder_scope(
        &mut self,
        scope: FinderScope,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.finder_open.is_open() {
            return;
        }
        self.finder_files = None;
        self.finder_scope = scope;
        self.finder_selected = 0;
        self.schedule_finder_search(window, cx);
        self.finder_input
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
    }

    pub(super) fn on_finder_action(
        &mut self,
        action: &FinderAction,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match action {
            FinderAction::Close => self.close_finder(window, cx),
            FinderAction::Next => self.move_finder_selection(1, cx),
            FinderAction::Previous => self.move_finder_selection(-1, cx),
            FinderAction::OpenBeside => self.open_selected_beside(window, cx),
            FinderAction::Confirm => self.confirm_finder_selection(window, cx),
            FinderAction::Files => {
                if !self.finder_open.is_open() {
                    self.open_finder(window, cx);
                }
                self.switch_finder_scope(FinderScope::Files, window, cx);
            }
            FinderAction::Bookmarks | FinderAction::Tabs | FinderAction::Actions => {
                if !self.finder_open.is_open() {
                    self.open_finder(window, cx);
                }
                let scope = if *action == FinderAction::Bookmarks {
                    FinderScope::Bookmarks
                } else if *action == FinderAction::Tabs {
                    FinderScope::Tabs
                } else {
                    FinderScope::Actions
                };
                self.switch_finder_scope(scope, window, cx);
            }
        }
    }

    pub(crate) fn open_finder(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.has_dialog()
            || self.close_requested.is_requested()
            || self.sidebar.read(cx).rename_is_open()
            || self.tab.conversation.read(cx).attachment_preview_is_open()
        {
            return;
        }
        if !self.finder_open.is_open() {
            self.finder_return_focus = window.focused(cx);
        }
        self.finder_open = PanelState::Open;
        self.finder_files = None;
        self.finder_scope = FinderScope::Chats;
        self.finder_scroll.scroll_to_item(0);
        self.finder_selected = 0;
        self.finder_results.clear();
        self.finder_search_status = FinderSearchStatus::Idle;
        self.finder_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        self.finder_input
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    pub(crate) fn close_finder(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.finder_open.is_open() {
            return;
        }

        self.finder_open = PanelState::Closed;
        self.finder_files = None;
        self.finder_scope = FinderScope::Chats;
        self.finder_selected = 0;
        self.finder_search_generation = self.finder_search_generation.wrapping_add(1);
        self.finder_search_task.take();
        self.finder_results.clear();
        self.finder_search_status = FinderSearchStatus::Idle;
        self.finder_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        if let Some(return_focus) = self.finder_return_focus.take() {
            return_focus.focus(window, cx);
        } else if !self.sidebar.read(cx).is_collapsed() && window.viewport_size().width >= px(696.)
        {
            self.sidebar
                .update(cx, |sidebar, cx| sidebar.focus_finder_launcher(window, cx));
        } else {
            self.focus_handle.focus(window, cx);
        }
        cx.notify();
    }

    fn select_finder_result(
        &mut self,
        result: ConversationSearchResult,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.close_finder(window, cx);
        self.navigate_to_search_result(result, window, cx);
    }

    fn new_chat_from_finder(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.close_finder(window, cx);
        self.navigate(None, window, cx);
        self.tab
            .composer
            .update(cx, |composer, cx| composer.focus(window, cx));
    }

    fn finder_list(&self) -> gpui_kit::Stateful<gpui_kit::Div> {
        v_flex()
            .id("finder-result-list")
            .debug_selector(|| "finder-result-list".to_owned())
            .role(Role::ListBox)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.finder_scroll)
            .p(px(4.))
    }

    fn finder_results(
        &self,
        query: &str,
        matches: Vec<FinderRow>,
        view: Entity<Self>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let has_matches = !matches.is_empty();
        let action_index = matches.len();
        let mut result_rows = self.finder_list();
        for (index, row) in matches.into_iter().enumerate() {
            result_rows = result_rows.child(self.finder_conversation_row(
                row,
                self.finder_selected == index,
                view.clone(),
                cx,
            ));
        }
        if !has_matches {
            result_rows = result_rows.child(
                div()
                    .w_full()
                    .px(px(10.))
                    .py(px(20.))
                    .text_center()
                    .text_size(px(13.))
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        match (
                            self.finder_search_status,
                            self.finder_scope,
                            query.is_empty(),
                        ) {
                            (FinderSearchStatus::Searching, ..) => "Searching…",
                            (FinderSearchStatus::Failed, ..) => "Search is unavailable. Try again.",
                            (_, FinderScope::Bookmarks, true) => {
                                "Choose the star beside a message to bookmark it."
                            }
                            (_, FinderScope::Bookmarks, false) => "No bookmarks match your search.",
                            (_, _, true) => "No conversations yet.",
                            _ => "No conversations match your search.",
                        },
                    ),
            );
        }
        if self.finder_scope == FinderScope::Bookmarks {
            return result_rows
                .when(self.finder_results.len() > BOOKMARK_LIMIT, |rows| {
                    rows.child(
                        div()
                            .text_size(px(12.))
                            .p(px(10.))
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                "Showing the 50 newest matches. Narrow the search to find more.",
                            ),
                    )
                })
                .into_any_element();
        }
        result_rows
            .child(Self::finder_new_chat_row(
                self.finder_selected == action_index,
                view,
                cx,
            ))
            .into_any_element()
    }

    fn finder_scopes(&self, cx: &Context<'_, Self>) -> gpui_kit::Div {
        h_flex().px(px(8.)).py(px(4.)).gap(px(4.)).children(
            [
                (FinderScope::Chats, "finder-chats", "Chats"),
                (FinderScope::Tabs, "finder-tabs", "Tabs"),
                (FinderScope::Files, "finder-files", "Files"),
                (FinderScope::Bookmarks, "finder-bookmarks", "Bookmarks"),
                (FinderScope::Actions, "finder-actions", "Actions"),
            ]
            .into_iter()
            .filter(|(scope, _, _)| {
                *scope != FinderScope::Files
                    || self.finder_scope == FinderScope::Files
                    || self.finder_project(cx).is_some()
            })
            .map(|(scope, id, label)| {
                Button::new(id)
                    .debug_selector(move || id.into())
                    .small()
                    .ghost()
                    .label(label)
                    .when(scope == FinderScope::Files, |row| {
                        row.tooltip("Open a project file by name")
                    })
                    .when(scope == FinderScope::Tabs, |row| {
                        row.tooltip("Search open tabs and unsent drafts")
                    })
                    .when(scope == FinderScope::Actions, |row| {
                        row.tooltip("Action palette (F1)")
                    })
                    .selected(self.finder_scope == scope)
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.switch_finder_scope(scope, window, cx);
                    }))
            }),
        )
    }

    fn finder_popover(&self, result_rows: AnyElement, cx: &Context<'_, Self>) -> AnyElement {
        let keycap = |label: &'static str| {
            h_flex()
                .h(px(18.))
                .min_w(px(24.))
                .justify_center()
                .px(px(5.))
                .rounded(px(5.))
                .border_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().background)
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(px(10.))
                .child(label)
        };
        v_flex()
            .id("conversation-finder-dialog")
            .key_context("ConversationFinder")
            .role(Role::Dialog)
            .aria_label("Search chats, tabs, files, bookmarks and actions")
            .w(if self.finder_scope == FinderScope::Files {
                px(508.)
            } else {
                px(403.)
            })
            .h(px(440.))
            .max_h_full()
            .max_w_full()
            .overflow_hidden()
            .rounded(px(14.))
            .border_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .shadow_lg()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div().p(px(4.)).child(
                    Input::new(&self.finder_input)
                        .appearance(false)
                        .bordered(false)
                        .h(px(36.))
                        .w_full()
                        .px(px(8.))
                        .rounded(px(10.))
                        .bg(cx.theme().muted.opacity(0.55))
                        .accessibility_id("conversation-finder-input")
                        .aria_label("Search chats, tabs, files, bookmarks and actions")
                        .prefix(
                            Icon::new(IconName::Search)
                                .xsmall()
                                .text_color(cx.theme().muted_foreground),
                        ),
                ),
            )
            .child(self.finder_scopes(cx))
            .child(result_rows)
            .child(
                h_flex()
                    .h(px(36.))
                    .px(px(14.))
                    .gap(px(14.))
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().muted.opacity(0.4))
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground)
                    .child(h_flex().gap(px(5.)).child(keycap("↑↓")).child("Navigate"))
                    .child(h_flex().gap(px(5.)).child(keycap("↵")).child("Open")),
            )
            .track_focus(&self.finder_focus_handle)
            .focus_trap("conversation-finder-trap", &self.finder_focus_handle)
            .into_any_element()
    }

    pub(crate) fn finder_overlay(&self, cx: &Context<'_, Self>) -> AnyElement {
        let query = self.finder_input.read(cx).value().trim().to_owned();
        let view = cx.entity();
        let result_rows = if self.finder_scope == FinderScope::Actions {
            self.palette_rows(&query, cx)
        } else if self.finder_scope == FinderScope::Tabs {
            self.tab_rows(&query, cx)
        } else if self.finder_scope == FinderScope::Files {
            self.file_rows(cx)
        } else {
            self.finder_results(&query, self.finder_rows(&query, cx), view.clone(), cx)
        };
        let popover = self.finder_popover(result_rows, cx);

        div()
            .id("conversation-finder-overlay")
            .absolute()
            .inset_0()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .bg(cx.theme().background.opacity(0.72))
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        view.update(cx, |main, cx| main.close_finder(window, cx));
                    }),
            )
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_start()
                    .justify_center()
                    .pt(px(54.))
                    .pb(px(12.))
                    .px(px(10.))
                    .child(popover),
            )
            .into_any_element()
    }
}

pub(super) fn highlighted_text(text: String, ranges: Vec<std::ops::Range<usize>>) -> StyledText {
    // Preserve the byte offsets used by the search highlights. A Markdown
    // block still gets one preview line in the finder and the thread bar.
    let breaks = ['\n', '\r', '\t'];
    let text = if text.contains(breaks) {
        text.replace(breaks, " ")
    } else {
        text
    };
    let highlights = ranges.into_iter().map(|range| {
        (
            range,
            HighlightStyle {
                font_weight: Some(FontWeight::BOLD),
                ..Default::default()
            },
        )
    });
    StyledText::new(SharedString::from(text)).with_highlights(highlights)
}

fn relative_timestamp(timestamp: magenta_core::Timestamp) -> String {
    let Some(updated_at) = chrono::DateTime::from_timestamp_millis(timestamp.0)
        .map(|time| time.with_timezone(&chrono::Local))
    else {
        return String::new();
    };
    let minutes = chrono::Local::now()
        .signed_duration_since(updated_at)
        .num_minutes()
        .max(0);
    match minutes {
        0 => "now".to_owned(),
        1..=59 => format!("{minutes}m"),
        60..=1439 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1_440),
    }
}
