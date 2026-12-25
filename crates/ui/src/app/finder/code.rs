//! Project content search lives only while the finder is open.

mod render;

use super::*;
use gpui_kit::{
    App,
    component::input::{Position, TextareaState},
};
use magenta_core::{
    MAX_PROJECT_SEARCH_QUERY_BYTES, ProjectSearchCancellation, ProjectSearchFilter,
    ProjectSearchQuery, ProjectSearchResult, ProjectSearchResults,
};
use std::path::PathBuf;

pub(in crate::app) const CODE_SEARCH_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-shift-f"
} else {
    "ctrl-shift-f"
};

pub(super) const CODE_SEARCH_SHORTCUT: &str = if cfg!(target_os = "macos") {
    "⇧⌘F"
} else {
    "Ctrl+Shift+F"
};

pub(in crate::app) struct CodeSearch {
    origin: Option<(u64, PathBuf)>,
    query: Entity<TextareaState>,
    include: Entity<InputState>,
    exclude: Entity<InputState>,
    match_case: bool,
    whole_word: bool,
    jump_blocked: bool,
    results: ProjectSearchResults,
    cancellation: ProjectSearchCancellation,
    _subscriptions: Vec<Subscription>,
}

impl CodeSearch {
    fn new(origin: (u64, PathBuf), window: &mut Window, cx: &mut Context<'_, MainView>) -> Self {
        let query = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(FinderScope::Code.placeholder())
                .auto_grow(1, 2)
                .submit_on_enter(true)
        });
        let include = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. *.rs, *.toml"));
        let exclude = cx.new(|cx| InputState::new(window, cx).placeholder("e.g. tests/**"));
        let mut subscriptions =
            vec![
                cx.subscribe_in(&query, window, |main, _, event, window, cx| {
                    main.on_code_search_change(event, window, cx);
                }),
            ];
        subscriptions.extend([&include, &exclude].map(|input| {
            cx.subscribe_in(input, window, |main, _, event, window, cx| {
                main.on_code_search_change(event, window, cx);
            })
        }));
        Self {
            origin: Some(origin),
            query,
            include,
            exclude,
            match_case: false,
            whole_word: false,
            jump_blocked: false,
            results: ProjectSearchResults::default(),
            cancellation: ProjectSearchCancellation::default(),
            _subscriptions: subscriptions,
        }
    }

    fn query(&self, cx: &App) -> ProjectSearchQuery {
        ProjectSearchQuery {
            text: self.query.read(cx).text().to_string(),
            include: self.include.read(cx).text().to_string(),
            exclude: self.exclude.read(cx).text().to_string(),
            match_case: self.match_case,
            whole_word: self.whole_word,
        }
    }

    fn clear_results(&mut self) {
        self.cancellation.cancel();
        self.results = ProjectSearchResults::default();
        self.jump_blocked = false;
    }
}

impl Drop for CodeSearch {
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}

impl MainView {
    pub(in crate::app) fn open_project_search(
        &mut self,
        initial: Option<String>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(origin) = self.finder_project(cx) else {
            return;
        };
        if !self.finder_open.is_open() {
            self.open_finder(window, cx);
        }
        if !self.finder_open.is_open() {
            return;
        }
        self.finder_files = None;
        self.finder_scope = FinderScope::Code;
        let replace = self
            .finder_code
            .as_ref()
            .is_none_or(|search| search.origin.as_ref() != Some(&origin));
        if replace {
            self.finder_code = Some(CodeSearch::new(origin, window, cx));
        }
        let Some(search) = &self.finder_code else {
            return;
        };
        let seed = initial.is_some();
        if let Some(text) = initial {
            search
                .query
                .update(cx, |input, cx| input.set_value(text, window, cx));
        }
        search.query.read(cx).focus_handle(cx).focus(window, cx);
        if seed || replace {
            self.schedule_finder_search(window, cx);
        }
    }

    fn on_code_search_change(
        &mut self,
        event: &InputEvent,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.finder_scope == FinderScope::Code && matches!(event, InputEvent::Change) {
            self.schedule_finder_search(window, cx);
        }
    }

    pub(in crate::app) fn invalidate_code_search(&mut self) {
        if let Some(search) = &mut self.finder_code {
            search.origin = None;
            search.clear_results();
            self.finder_search_generation = self.finder_search_generation.wrapping_add(1);
            self.finder_search_task.take();
            self.finder_search_status = FinderSearchStatus::Idle;
            self.finder_selected = 0;
        }
    }

    pub(super) fn search_project_contents(
        &mut self,
        generation: u64,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        let origin = self.finder_project(cx);
        self.finder_selected = 0;
        self.finder_search_status = FinderSearchStatus::Idle;
        cx.notify();

        let Some(search) = &mut self.finder_code else {
            return;
        };
        search.clear_results();
        let Some(origin) = origin.filter(|origin| search.origin.as_ref() == Some(origin)) else {
            return;
        };
        let Some(catalog) = self.projects.clone() else {
            return;
        };
        let query_len = search.query.read(cx).text().len();
        if query_len == 0 {
            return;
        }
        if query_len > MAX_PROJECT_SEARCH_QUERY_BYTES {
            self.finder_search_status =
                FinderSearchStatus::Invalid("Use a query of 4 KiB or less.");
            return;
        }

        let query = search.query(cx);
        self.finder_search_status = FinderSearchStatus::Searching;
        let cancellation = ProjectSearchCancellation::default();
        search.cancellation = cancellation.clone();
        self.finder_search_task = Some(cx.spawn_in(window, async move |view, window| {
            window
                .background_executor()
                .timer(Duration::from_millis(if cfg!(test) { 0 } else { 150 }))
                .await;
            let results = catalog
                .search_project(origin.1.clone(), query, cancellation)
                .await;
            _ = view.update_in(window, |main, _, cx| {
                if main.finder_scope != FinderScope::Code
                    || main.finder_search_generation != generation
                    || main.finder_project(cx).as_ref() != Some(&origin)
                {
                    return;
                }
                let Some(search) = &mut main.finder_code else {
                    return;
                };
                main.finder_search_task = None;
                main.finder_search_status = match results {
                    Ok(results) => {
                        let invalid_filter = results.invalid_filter;
                        search.results = results;
                        match invalid_filter {
                            Some(ProjectSearchFilter::Include) => FinderSearchStatus::Invalid(
                                "Check the Include files glob patterns.",
                            ),
                            Some(ProjectSearchFilter::Exclude) => FinderSearchStatus::Invalid(
                                "Check the Exclude files glob patterns.",
                            ),
                            None => FinderSearchStatus::Ready,
                        }
                    }
                    Err(_) => FinderSearchStatus::Failed,
                };
                cx.notify();
            });
        }));
    }

    fn active_code_search(&self, cx: &App) -> Option<&CodeSearch> {
        let origin = self.finder_project(cx)?;
        self.finder_code
            .as_ref()
            .filter(|search| search.origin.as_ref() == Some(&origin))
    }

    pub(in crate::app) fn code_matches(&self, cx: &App) -> &[ProjectSearchResult] {
        if !matches!(self.finder_search_status, FinderSearchStatus::Ready) {
            return &[];
        }
        self.active_code_search(cx)
            .map_or(&[], |search| search.results.matches.as_slice())
    }

    pub(super) fn open_code_result(
        &mut self,
        index: usize,
        generation: u64,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.finder_open.is_open()
            || self.finder_scope != FinderScope::Code
            || self.finder_search_generation != generation
        {
            return;
        }
        let Some(hit) = self.code_matches(cx).get(index).cloned() else {
            return;
        };
        let Some((_, root)) = self.finder_project(cx) else {
            return;
        };
        let Some(workbench) = self.tab.workbench.clone() else {
            return;
        };
        if workbench.read(cx).has_file_proposal(&hit.path) {
            if let Some(search) = &mut self.finder_code {
                search.jump_blocked = true;
                cx.notify();
            }
            return;
        }
        let position = Position::new(hit.line, hit.column);
        self.close_finder(window, cx);
        self.close_thread_find(false, window, cx);
        if workbench.update(cx, |workbench, cx| {
            workbench.open_project_search_match(&root, hit.path, position, window, cx)
        }) {
            self.park_tools(cx);
            self.tab.workbench_open = true;
            cx.notify();
        }
    }
}
