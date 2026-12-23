use super::*;
use gpui_kit::{Modifiers, VisualTestContext};

fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let button = visual
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector}"));
    visual.simulate_click(button.center(), Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn filters_compose_with_text_and_replace_the_previous_author(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, _) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.simulate_input("release notes since:2026-01-01 before:2099-03-01");
    visual.run_until_parked();
    click(&mut visual, "filter-me");
    click(&mut visual, "filter-assistant");
    click(&mut visual, "filter-code");
    let (phrase, filter) = ports.history_queries.lock().last().unwrap().clone();
    assert_eq!(phrase, "release notes");
    assert_eq!(filter.role, Some(MessageRole::Assistant));
    assert!(filter.has_code);
    assert!(filter.since.unwrap() < filter.before.unwrap());
    assert!(!filter.archived);
    click(&mut visual, "filter-code");
    click(&mut visual, "filter-week");
    let (_, filter) = ports.history_queries.lock().last().unwrap().clone();
    assert!(!filter.has_code);
    assert!(filter.since.unwrap() < filter.before.unwrap());
}

#[gpui_kit::test]
fn malformed_filters_never_open_a_chat_or_issue_a_broader_query(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    for query in [
        "since:2026-02-30",
        "before:2026-01-01 since:2026-02-01",
        "from:me from:assistant",
    ] {
        visual.dispatch_action(OpenConversationFinder);
        visual.simulate_input(query);
        visual.run_until_parked();
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        view.read_with(cx, |main, _| {
            assert!(main.finder_open.is_open());
            assert!(matches!(
                main.finder_search_status,
                super::super::FinderSearchStatus::Invalid(_)
            ));
        });
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
    }
    assert_eq!(ports.history_queries.lock().len(), 0);
}

#[gpui_kit::test]
fn archive_filter_opens_a_saved_match_without_restoring_it(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.archived.lock().push(summary(7, "Archived sketch"));
    *ports.search_results.lock() = Some(vec![ConversationSearchResult {
        conversation_id: ConversationId(7),
        message_id: Some(MessageId(70)),
        message_sequence: Some(MessageSequence(42)),
        title: "Archived sketch".into(),
        title_highlights: Vec::new(),
        snippet: "A wireframe".into(),
        snippet_highlights: Vec::new(),
        updated_at: Timestamp(0),
    }]);
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(7)) }));
    let (window, view) = setup_at(cx, ports.clone(), size(px(344.), px(456.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.simulate_input("wireframe");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-conversation-7").is_none());
    let dialog = visual.debug_bounds("finder-dialog").unwrap();
    for selector in [
        "filter-me",
        "filter-assistant",
        "filter-image",
        "filter-code",
        "filter-week",
        "filter-archive",
    ] {
        let bounds = visual.debug_bounds(selector).unwrap();
        assert!(
            bounds.left() >= dialog.left() && bounds.right() <= dialog.right(),
            "{selector}"
        );
    }
    click(&mut visual, "filter-archive");
    assert!(ports.history_queries.lock().last().unwrap().1.archived);
    click(&mut visual, "finder-conversation-7");
    assert_eq!(
        ports.around_loads.lock().as_slice(),
        &[(ConversationId(7), MessageSequence(42))]
    );
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert!(main.sidebar.read(app).is_archived(ConversationId(7)));
        assert!(!main.tab.composer.read(app).submission_is_ready());
    });
    assert_eq!(ports.archived.lock().len(), 1);
}

impl SavedSearchStore for TestPorts {
    fn load(&self) -> Result<Vec<String>, SavedSearchError> {
        Ok(self.saved_queries.lock().clone())
    }

    fn set_saved(&self, query: &str, saved: bool) -> Result<Vec<String>, SavedSearchError> {
        let mut items = self.saved_queries.lock();
        items.retain(|item| item != query);
        if saved {
            items.insert(0, query.to_owned());
        }
        Ok(items.clone())
    }
}

#[gpui_kit::test]
fn saved_query_reruns_against_current_history_and_can_be_removed(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.simulate_input("from:assistant release");
    visual.run_until_parked();
    assert_eq!(ports.saved_queries.lock().len(), 0);
    click(&mut visual, "save-history-query");
    assert_eq!(
        ports.saved_queries.lock().as_slice(),
        ["from:assistant release"]
    );
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    ports.summaries.lock().push(summary(9, "Release notes"));
    visual.dispatch_action(OpenConversationFinder);
    visual.run_until_parked();
    click(&mut visual, "saved-searches");
    assert!(visual.debug_bounds("run-search-0").is_some());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-conversation-9").is_some());
    assert_eq!(
        view.read_with(cx, |main, app| main
            .finder_input
            .read(app)
            .value()
            .to_string()),
        "from:assistant release"
    );
    let (query, filter) = ports.history_queries.lock().last().unwrap().clone();
    assert_eq!(query, "release");
    assert_eq!(filter.role, Some(MessageRole::Assistant));
    click(&mut visual, "saved-searches");
    click(&mut visual, "remove-search-0");
    assert_eq!(ports.saved_queries.lock().len(), 0);
    assert!(visual.debug_bounds("run-search-0").is_none());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-conversation-9").is_some());
}

#[gpui_kit::test]
fn narrow_saved_search_selection_and_scope_switch_are_independent(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .saved_queries
        .lock()
        .extend(["has:code".into(), "is:archived has:image".into()]);
    let (window, _) = setup_at(cx, ports.clone(), size(px(344.), px(456.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.run_until_parked();
    click(&mut visual, "saved-searches");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    let (query, filter) = ports.history_queries.lock().last().unwrap().clone();
    assert_eq!(query, "");
    assert!(filter.archived && filter.has_image);
    click(&mut visual, "saved-searches");
    click(&mut visual, "finder-tabs");
    assert!(visual.debug_bounds("run-search-0").is_none());
    assert!(visual.debug_bounds("save-history-query").is_none());
}
