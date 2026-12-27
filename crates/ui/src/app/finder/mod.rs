mod code;
mod files;
mod filters;
mod idle;
mod matches;
pub(super) use matches::Matches;
mod open_tabs;
mod palette;
mod projects;
mod rows;
mod saved;
mod shell;

use super::*;
pub(super) use code::{CODE_SEARCH_KEY, CodeSearch};
pub(super) use files::FileSearch;
pub(super) use saved::SavedSearches;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum FinderScope {
    Chats,
    Projects,
    Bookmarks,
    Tabs,
    Files,
    Code,
    Actions,
}

#[derive(Clone, Debug, PartialEq, Eq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub enum FinderAction {
    NextMatch,
    PreviousMatch,
    Close,
    Next,
    Previous,
    Confirm,
    OpenBeside,
    Projects,
    Bookmarks,
    Tabs,
    Files,
    Code,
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
        self.finder_saved.open = false;
        let generation = self.finder_search_generation;
        self.finder_search_task.take();
        let query = self.finder_input.read(cx).value().trim().to_owned();
        self.finder_matches = Matches::default();
        self.finder_results.clear();
        self.finder_scroll.scroll_to_item(0);
        let scope = self.finder_scope;
        let project = self
            .finder_filter
            .workspace_root
            .take()
            .filter(|_| scope == FinderScope::Chats);
        self.finder_filter = magenta_core::HistoryFilter {
            workspace_root: project,
            ..Default::default()
        };
        if scope == FinderScope::Files {
            self.filter_file_paths(&query, cx);
            return;
        }
        if scope == FinderScope::Code {
            self.search_project_contents(generation, window, cx);
            return;
        }
        if matches!(
            scope,
            FinderScope::Tabs | FinderScope::Actions | FinderScope::Projects
        ) || (query.is_empty()
            && scope == FinderScope::Chats
            && self.finder_filter.workspace_root.is_none())
        {
            self.finder_search_status = FinderSearchStatus::Idle;
            cx.notify();
            return;
        }

        self.search_history(scope, query, generation, window, cx);
    }

    fn search_history(
        &mut self,
        scope: FinderScope,
        query: String,
        generation: u64,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let (query, mut filter) = if scope == FinderScope::Chats {
            match filters::parse(&query) {
                Ok(parsed) => parsed,
                Err(hint) => {
                    self.finder_search_status = FinderSearchStatus::Invalid(hint);
                    cx.notify();
                    return;
                }
            }
        } else {
            (query, magenta_core::HistoryFilter::default())
        };
        filter.workspace_root = self.finder_filter.workspace_root.take();
        self.finder_filter = filter.clone();
        self.finder_search_status = FinderSearchStatus::Searching;
        let history = self.history.clone();
        self.finder_search_task = Some(cx.spawn_in(window, async move |view, window| {
            window
                .background_executor()
                .timer(Duration::from_millis(if cfg!(test) { 0 } else { 120 }))
                .await;
            let scan = scope == FinderScope::Chats && !query.is_empty();
            let results = if scope == FinderScope::Bookmarks {
                history.bookmarks(query.clone(), BOOKMARK_LIMIT + 1).await
            } else {
                history
                    .search_filtered(query.clone(), filter.clone(), 30)
                    .await
            };
            let mut matches = Matches::default();
            if scan && let Ok(rows) = &results {
                matches.incomplete = rows.len() >= 30;
                for row in rows.iter().filter(|row| row.message_id.is_some()) {
                    if let Ok(mut hits) = history
                        .find_filtered_messages(row.conversation_id, query.clone(), filter.clone())
                        .await
                        && !hits.is_empty()
                    {
                        if let Some(index) = hits
                            .iter()
                            .position(|m| Some(m.message_id) == row.message_id)
                        {
                            hits.rotate_left(index);
                        }
                        matches.rows.insert(row.conversation_id, hits);
                    } else {
                        matches.incomplete = true;
                    }
                }
            }
            _ = view.update_in(window, |main, _, cx| {
                if main.finder_search_generation != generation {
                    return;
                }
                main.finder_search_task = None;
                match results {
                    Ok(results) => {
                        main.finder_results = results;
                        main.finder_matches = matches;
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
        if query.is_empty()
            && self.finder_scope == FinderScope::Chats
            && self.finder_filter.workspace_root.is_none()
        {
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
            .filter(|result| {
                self.sidebar.read(cx).is_archived(result.conversation_id)
                    == self.finder_filter.archived
            })
            .take(BOOKMARK_LIMIT)
            .cloned()
            .map(|result| FinderRow {
                updated: relative_timestamp(result.updated_at).into(),
                result,
            })
            .collect()
    }

    fn offers_new_chat(&self, cx: &gpui_kit::App) -> bool {
        self.finder_scope == FinderScope::Chats
            && !self.finder_saved.open
            && (self.finder_filter.workspace_root.is_none()
                || crate::settings::active_backend(cx).supports_projects())
    }

    pub(crate) fn move_finder_selection(&mut self, offset: isize, cx: &mut Context<'_, Self>) {
        if !self.finder_open.is_open() {
            return;
        }

        let query = self.finder_input.read(cx).value().trim().to_owned();
        let count = match self.finder_scope {
            FinderScope::Files => self.file_matches(cx).len(),
            FinderScope::Code => self.code_matches(cx).len(),
            FinderScope::Projects => self.project_results(&query, cx).len(),
            FinderScope::Tabs => self.tab_results(&query, cx).len(),
            FinderScope::Actions => self.palette_results(&query, cx).len(),
            FinderScope::Chats if self.finder_saved.open => self.finder_saved.queries.len(),
            FinderScope::Chats => {
                self.finder_rows(&query, cx).len() + usize::from(self.offers_new_chat(cx))
            }
            FinderScope::Bookmarks => self.finder_rows(&query, cx).len(),
        };
        if count == 0 {
            return;
        }
        self.finder_matches.index = 0;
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

        if self.finder_saved.open {
            if let Some(query) = self.finder_saved.queries.get(self.finder_selected) {
                self.set_history_query(query.clone(), window, cx);
            }
            return;
        }
        let query = self.finder_input.read(cx).value().trim().to_owned();
        if matches!(
            self.finder_search_status,
            FinderSearchStatus::Searching | FinderSearchStatus::Invalid(_)
        ) {
            return;
        }
        if self.finder_scope == FinderScope::Projects {
            self.confirm_project(false, window, cx);
            return;
        }
        if self.finder_scope == FinderScope::Files {
            if let Some(path) = self.file_matches(cx).get(self.finder_selected).cloned() {
                self.open_finder_file(path, window, cx);
            }
            return;
        }
        if self.finder_scope == FinderScope::Code {
            self.open_code_result(
                self.finder_selected,
                self.finder_search_generation,
                window,
                cx,
            );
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
            self.select_finder_result(self.finder_matches.target(row.result.clone()), window, cx);
        } else if self.offers_new_chat(cx) {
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
        self.finder_code = None;
        self.finder_scope = scope;
        self.finder_input.update(cx, |input, cx| {
            input.set_placeholder(scope.placeholder(), window, cx);
        });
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
            FinderAction::Close if self.finder_saved.open => self.toggle_saved_searches(window, cx),
            FinderAction::Close => self.close_finder(window, cx),
            FinderAction::NextMatch => self.step_match(true, cx),
            FinderAction::PreviousMatch => self.step_match(false, cx),
            FinderAction::Next => self.move_finder_selection(1, cx),
            FinderAction::Previous => self.move_finder_selection(-1, cx),
            FinderAction::OpenBeside if self.finder_scope == FinderScope::Projects => {
                self.confirm_project(true, window, cx);
            }
            FinderAction::OpenBeside => self.open_selected_beside(window, cx),
            FinderAction::Confirm => self.confirm_finder_selection(window, cx),
            FinderAction::Code => {
                let initial = self.active_code_selection(window, cx);
                self.open_project_search(initial, window, cx);
            }
            FinderAction::Files
            | FinderAction::Projects
            | FinderAction::Bookmarks
            | FinderAction::Tabs
            | FinderAction::Actions => {
                if !self.finder_open.is_open() {
                    self.open_finder(window, cx);
                }
                let scope = match action {
                    FinderAction::Files => FinderScope::Files,
                    FinderAction::Projects => FinderScope::Projects,
                    FinderAction::Bookmarks => FinderScope::Bookmarks,
                    FinderAction::Tabs => FinderScope::Tabs,
                    _ => FinderScope::Actions,
                };
                self.switch_finder_scope(scope, window, cx);
            }
        }
    }

    pub(crate) fn open_finder(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.finder_open.is_open() {
            self.close_navigation_page(window, cx);
        }
        if self.has_dialog()
            || self.close_requested.is_requested()
            || self.sidebar.read(cx).rename_is_open()
            || self.tab.conversation.read(cx).attachment_preview_is_open()
        {
            return;
        }
        if !self.finder_open.is_open() {
            self.finder_return_focus = window.focused(cx);
            // Retire the visible prompt notice without clearing its recovery state.
            cx.defer_in(window, Self::suspend_prompt_feedback);
        }
        self.finder_search_generation = self.finder_search_generation.wrapping_add(1);
        self.finder_search_task.take();
        self.finder_filter = magenta_core::HistoryFilter::default();
        self.finder_open = PanelState::Open;
        self.finder_saved.open = false;
        self.update_saved_searches(None, window, cx);
        self.finder_files = None;
        self.finder_code = None;
        self.finder_scope = FinderScope::Chats;
        self.finder_scroll.scroll_to_item(0);
        self.finder_selected = 0;
        self.finder_matches = Matches::default();
        self.finder_results.clear();
        self.finder_search_status = FinderSearchStatus::Idle;
        self.finder_input.update(cx, |input, cx| {
            input.set_placeholder(FinderScope::Chats.placeholder(), window, cx);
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
        cx.defer_in(window, Self::sync_prompt_feedback);
        self.finder_filter = magenta_core::HistoryFilter::default();
        self.finder_saved.open = false;
        self.finder_files = None;
        self.finder_code = None;
        self.finder_scope = FinderScope::Chats;
        self.finder_selected = 0;
        self.finder_search_generation = self.finder_search_generation.wrapping_add(1);
        self.finder_search_task.take();
        self.finder_matches = Matches::default();
        self.finder_results.clear();
        self.finder_search_status = FinderSearchStatus::Idle;
        self.finder_input.update(cx, |input, cx| {
            input.set_value("", window, cx);
        });
        if let Some(return_focus) = self.finder_return_focus.take() {
            return_focus.focus(window, cx);
        } else if self.show_sidebar(Self::content_size(window).width, cx) {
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
        if let Some(root) = self.finder_filter.workspace_root.clone() {
            let project = self.project_for_history(root, cx);
            self.close_finder(window, cx);
            self.open_project_chat(project, window, cx);
            return;
        }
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
            .p(px(7.))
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
            use gpui_kit::assets::IconName as Glyph;
            let (icon, title, description) = match (
                self.finder_search_status,
                self.finder_scope,
                query.is_empty(),
            ) {
                (FinderSearchStatus::Searching, ..) => (Glyph::Search, "Searching…", ""),
                (FinderSearchStatus::Invalid(hint), ..) => {
                    (Glyph::CalendarDays, "Check your filters", hint)
                }
                (FinderSearchStatus::Failed, ..) => (
                    Glyph::TriangleAlert,
                    "Search unavailable",
                    "Try searching again.",
                ),
                (_, FinderScope::Bookmarks, true) => (
                    Glyph::Star,
                    "No bookmarks yet",
                    "Select the star beside a message to save it here.",
                ),
                (_, FinderScope::Bookmarks, false) => (
                    Glyph::Search,
                    "No matching bookmarks",
                    "Try a word from the message or clear the search.",
                ),
                (_, FinderScope::Chats, _) if self.finder_filter.archived => (
                    Glyph::Archive,
                    "No matching archived chats",
                    "Change your search or turn off Archived to see active chats.",
                ),
                (_, _, true) => (
                    Glyph::MessageSquare,
                    "No conversations yet",
                    "Start a chat to build your history.",
                ),
                _ => (
                    Glyph::Search,
                    "No matching chats",
                    "Try another title or a phrase from a message.",
                ),
            };
            result_rows = result_rows.child(crate::components::visual::empty_state(
                icon,
                title,
                description,
                cx,
            ));
        }
        if !self.offers_new_chat(cx)
            || matches!(
                self.finder_search_status,
                FinderSearchStatus::Searching | FinderSearchStatus::Invalid(_)
            )
        {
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
                self.finder_filter.workspace_root.is_some(),
                self.finder_selected == action_index,
                view,
                cx,
            ))
            .into_any_element()
    }

    pub(crate) fn finder_overlay(
        &self,
        width: gpui_kit::Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let query = self.finder_input.read(cx).value().trim().to_owned();
        let view = cx.entity();
        let mut beside = false;
        let (results, count) = match self.finder_scope {
            FinderScope::Actions => {
                let commands = self.palette_results(&query, cx);
                let count = commands.len();
                (self.palette_rows(commands, cx), count)
            }
            FinderScope::Tabs => {
                let tabs = self.tab_results(&query, cx);
                beside = tabs
                    .get(self.finder_selected)
                    .is_some_and(|tab| tab.key != self.tab.key());
                let count = tabs.len();
                (self.tab_rows(tabs, &query, cx), count)
            }
            FinderScope::Files => (self.file_rows(width, cx), self.file_matches(cx).len()),
            FinderScope::Code => (self.code_rows(cx), self.code_matches(cx).len()),
            FinderScope::Projects => {
                let projects = self.project_results(&query, cx);
                let count = projects.len();
                (
                    self.project_rows(projects, &query, width < px(480.), cx),
                    count,
                )
            }
            FinderScope::Chats if self.finder_saved.open => {
                (self.saved_search_rows(cx), self.finder_saved.queries.len())
            }
            FinderScope::Chats | FinderScope::Bookmarks => {
                let matches = self.finder_rows(&query, cx);
                let count = matches.len();
                (
                    if self.finder_scope == FinderScope::Chats
                        && width >= px(1050.)
                        && count > 0
                        && !query.is_empty()
                    {
                        self.search_page(width - Self::rail_width(width), matches, cx)
                    } else {
                        self.finder_results(&query, matches, view.clone(), cx)
                    },
                    count,
                )
            }
        };
        let popover = self.finder_popover(results, count, beside, width, cx);
        let wide = width >= px(1050.) && self.finder_scope == FinderScope::Chats;

        div()
            .id("conversation-finder-overlay")
            .absolute()
            .inset_0()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(div().absolute().inset_0().on_mouse_down(
                MouseButton::Left,
                move |_, window, cx| {
                    view.update(cx, |main, cx| main.close_finder(window, cx));
                },
            ))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_start()
                    .justify_center()
                    .when(wide, |v| {
                        v.pt(titlebar::TITLE_BAR_HEIGHT).pl(Self::rail_width(width))
                    })
                    .when(!wide, |v| v.pt(px(54.)).pb(px(12.)).px(px(10.)))
                    .child(popover),
            )
            .into_any_element()
    }
}

pub(super) fn highlighted_text(
    text: String,
    ranges: Vec<std::ops::Range<usize>>,
    cx: &gpui_kit::App,
) -> StyledText {
    // Preserve the byte offsets used by the search highlights. A Markdown
    // block still gets one preview line in the finder and the thread bar.
    let breaks = ['\n', '\r', '\t'];
    let text = if text.contains(breaks) {
        text.replace(breaks, " ")
    } else {
        text
    };
    // Rows already use the accent pair for keyboard selection. Keep the
    // matching characters distinct as the cursor moves between results.
    let theme = cx.theme();
    let match_fill = theme.accent.blend(theme.magenta.opacity(0.24));
    let highlights = ranges.into_iter().map(|range| {
        (
            range,
            HighlightStyle {
                color: Some(theme.foreground),
                background_color: Some(match_fill),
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
