use super::*;

#[gpui_kit::test]
fn finder_filters_persisted_history_and_opens_selected_conversation(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.summaries.lock().extend([
        summary(1, "Design notes"),
        summary(2, "Streaming responses"),
    ]);
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(2)) }));

    let (window, view) = setup(cx, ports);
    cx.run_until_parked();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.finder_open.is_open()));
    visual.simulate_input("responses");
    visual.run_until_parked();

    let result_bounds = visual
        .debug_bounds("finder-conversation-2")
        .expect("the filtered conversation should be rendered");
    visual.simulate_click(result_bounds.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();

    view.read_with(cx, |main, _| {
        assert_eq!(main.finder_open, PanelState::Closed);
        assert_eq!(main.tab.id, Some(ConversationId(2)));
    });
    let sidebar = view.read_with(cx, |main, _| main.sidebar.clone());
    assert_eq!(
        sidebar.read_with(cx, |sidebar, _| sidebar.active_conversation()),
        Some(ConversationId(2))
    );
}

#[gpui_kit::test]
fn finder_message_match_loads_the_page_around_that_message(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .summaries
        .lock()
        .push(summary(7, "Architecture notes"));
    *ports.search_results.lock() = Some(vec![ConversationSearchResult {
        conversation_id: ConversationId(7),
        message_id: Some(MessageId(70)),
        message_sequence: Some(MessageSequence(64)),
        title: "Architecture notes".into(),
        title_highlights: Vec::new(),
        snippet: "The indexing needle is here".into(),
        snippet_highlights: std::iter::once(13..19).collect(),
        updated_at: Timestamp(0),
    }]);
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(7)) }));

    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.simulate_input("needle");
    visual.run_until_parked();
    let result = visual
        .debug_bounds("finder-conversation-7")
        .expect("the message body match should be rendered");
    visual.simulate_click(result.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();

    assert_eq!(
        ports.around_loads.lock().as_slice(),
        &[(ConversationId(7), MessageSequence(64))]
    );
    assert_eq!(
        view.read_with(cx, |main, _| main.tab.id),
        Some(ConversationId(7))
    );
}

#[gpui_kit::test]
fn closing_finder_clears_query_without_changing_selection(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.summaries.lock().push(summary(1, "Design notes"));

    let (window, view) = setup(cx, ports);
    cx.run_until_parked();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.finder_open.is_open()));
    visual.simulate_input("notes");
    visual.run_until_parked();
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();

    view.read_with(cx, |main, app| {
        assert_eq!(main.finder_open, PanelState::Closed);
        assert!(main.finder_input.read(app).value().is_empty());
        assert!(main.tab.id.is_none());
    });
}

#[gpui_kit::test]
fn finder_arrow_navigation_opens_highlighted_conversation(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.summaries.lock().extend([
        summary(1, "Design notes"),
        summary(2, "Streaming responses"),
    ]);
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(2)) }));

    let (window, view) = setup(cx, ports);
    cx.run_until_parked();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.run_until_parked();
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();

    view.read_with(cx, |main, _| {
        assert_eq!(main.finder_open, PanelState::Closed);
        assert_eq!(main.tab.id, Some(ConversationId(2)));
    });
}

#[gpui_kit::test]
fn finder_result_list_scrolls_when_history_exceeds_the_dialog(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .summaries
        .lock()
        .extend((1..=20).map(|id| summary(id, &format!("Conversation {id}"))));
    let (window, _) = setup(cx, ports);
    cx.run_until_parked();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.run_until_parked();
    let list = visual
        .debug_bounds("finder-result-list")
        .expect("the finder result viewport should be rendered");
    let first_before = visual
        .debug_bounds("finder-conversation-20")
        .expect("the first conversation should be rendered")
        .top();

    visual.simulate_event(gpui_kit::ScrollEvent {
        position: gpui_kit::point(list.center().x, list.top() + px(150.)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-240.))),
        ..Default::default()
    });
    visual.run_until_parked();

    let first_after = visual
        .debug_bounds("finder-conversation-20")
        .expect("the first conversation should remain in the scroll content")
        .top();
    assert!(
        first_after < first_before,
        "expected scroll offset to change: before={first_before:?}, after={first_after:?}, list={list:?}"
    );
}

fn choose_actions(visual: &mut gpui_kit::VisualTestContext) {
    visual.dispatch_action(OpenConversationFinder);
    visual.run_until_parked();
    super::reuse_prompt::click(visual, "finder-actions");
}

#[gpui_kit::test]
fn palette_matches_keywords_without_sending_and_opens_the_review_screen(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let mut thread = page(12);
    thread.page.messages = vec![super::reuse_prompt::stored_message(
        &thread,
        46,
        MessageRole::User,
        "The original message",
    )];
    let (window, view) = super::reuse_prompt::load_page(cx, ports.clone(), thread);
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Leave my draft alone");
    choose_actions(&mut visual);
    visual.simulate_input("JSON copy");
    visual.run_until_parked();
    assert!(visual.debug_bounds("palette-Export").is_some());
    assert!(visual.debug_bounds("palette-Compare").is_none());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert!(!main.finder_open.is_open());
        assert!(main.export.is_some());
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Leave my draft alone"
        );
    });
    assert!(cx.read_from_clipboard().is_none());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn palette_in_a_fresh_tab_omits_history_commands_and_searches_locally(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_at(cx, ports.clone(), size(px(422.), px(480.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    choose_actions(&mut visual);
    assert!(visual.debug_bounds("palette-Export").is_none());
    assert!(visual.debug_bounds("palette-Find").is_none());
    visual.simulate_input("no such command");
    visual.simulate_keystrokes("up enter");
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.finder_open.is_open()));
    visual.simulate_keystrokes("escape");
    choose_actions(&mut visual);
    visual.simulate_input("template");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert!(!main.finder_open.is_open());
        assert!(main.library.is_some());
        assert_eq!(main.open_tabs().count(), 1);
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn f1_returns_to_the_previous_input_or_runs_the_chosen_local_action(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = super::reuse_prompt::load_page(cx, ports, page(55));
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("before");
    visual.simulate_keystrokes("f1");
    visual.run_until_parked();
    assert!(visual.debug_bounds("palette-TogglePin").is_some());
    visual.simulate_keystrokes("escape");
    visual.simulate_input(" after");
    visual.simulate_keystrokes("f1");
    visual.simulate_input("pin tab");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert!(main.tab.pinned);
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "before after");
        assert_eq!(main.tab.id, Some(ConversationId(55)));
        assert!(!main.finder_open.is_open());
    });
}

const TAB_SEARCH: &str = if cfg!(target_os = "macos") {
    "cmd-shift-a"
} else {
    "ctrl-shift-a"
};

#[gpui_kit::test]
fn tab_search_combines_filters_and_draft_text_without_opening_history(cx: &mut TestAppContext) {
    use super::super::tabs::TabAction;
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_at(cx, ports.clone(), size(px(420.), px(550.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(TabAction::New);
    visual.run_until_parked();
    visual.simulate_input("Unrelated");
    visual.dispatch_action(TabAction::New);
    visual.simulate_input("Agenda\nDüsseldorf meeting");
    visual.dispatch_action(TabAction::TogglePin);
    let target = view.read_with(cx, |main, _| main.tab.key());
    visual.dispatch_action(TabAction::New);
    visual.simulate_input("Agenda\nParis meeting");
    visual.dispatch_action(TabAction::Split);
    visual.simulate_keystrokes(TAB_SEARCH);
    visual.simulate_input("IS:DRAFT is:pinned DÜSSELDORF");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-open-tab-0").is_some());
    assert!(visual.debug_bounds("finder-open-tab-1").is_none());
    assert!(view.read_with(cx, |main, _| main.finder_search_task.is_none()));
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert!(!main.finder_open.is_open());
        assert_eq!(main.tab.key(), target);
        assert!(main.tab.pinned);
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Agenda\nDüsseldorf meeting"
        );
        assert_eq!(main.open_tabs().count(), 3);
        assert_ne!(main.other_pane_key(), Some(target));
    });
    visual.simulate_keystrokes("f1");
    visual.simulate_input("search open tabs");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    visual.simulate_input("is:running");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.finder_open.is_open()));
    assert!(visual.debug_bounds("finder-open-tab-0").is_none());
    visual.simulate_keystrokes("escape");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn search_tabs_distinguishes_duplicate_titles_by_tab_identity(cx: &mut TestAppContext) {
    use super::super::tabs::TabAction;
    use super::reuse_prompt::click;
    let (window, view) = setup(cx, Arc::new(TestPorts::default()));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(TabAction::New);
    visual.simulate_input("Tasks");
    let first = view.read_with(cx, |main, _| main.tab.key());
    visual.dispatch_action(TabAction::New);
    visual.simulate_input("Tasks");
    let second = view.read_with(cx, |main, _| main.tab.key());
    visual.simulate_keystrokes(TAB_SEARCH);
    visual.simulate_input("tasks");
    visual.run_until_parked();
    click(&mut visual, "finder-open-tab-0");
    assert_eq!(view.read_with(cx, |main, _| main.tab.key()), first);
    visual.simulate_keystrokes(TAB_SEARCH);
    visual.simulate_input("tasks");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert_eq!(view.read_with(cx, |main, _| main.tab.key()), second);
}

#[gpui_kit::test]
fn open_beside_picks_a_specific_tab_and_preserves_both_sides(cx: &mut TestAppContext) {
    use super::super::tabs::TabAction;
    use super::reuse_prompt::click;
    let (window, view) = setup_at(
        cx,
        Arc::new(TestPorts::default()),
        size(px(1440.), px(800.)),
    );
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| main.focus_conversation_input(window, cx));
        })
        .unwrap();
    visual.simulate_input("Notes");
    let notes = view.read_with(cx, |main, _| main.tab.key());
    visual.dispatch_action(TabAction::New);
    visual.simulate_input("Checklist");
    let checklist = view.read_with(cx, |main, _| main.tab.key());
    visual.dispatch_action(TabAction::New);
    visual.simulate_input("Plan");
    let plan = view.read_with(cx, |main, _| main.tab.key());
    visual.simulate_keystrokes(TAB_SEARCH);
    visual.simulate_input("Notes");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-open-beside-0").is_some());
    visual.simulate_keystrokes("alt-enter");
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab.key(), plan);
        assert_eq!(main.other_pane_key(), Some(notes));
    });
    visual.simulate_keystrokes("f6");
    visual.run_until_parked();
    let right = visual.debug_bounds("split-active").unwrap();
    visual.simulate_keystrokes(TAB_SEARCH);
    visual.simulate_input("checklist");
    visual.run_until_parked();
    click(&mut visual, "finder-open-beside-0");
    assert_eq!(visual.debug_bounds("split-active"), Some(right));
    visual.simulate_input("!");
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.key(), notes);
        assert_eq!(main.other_pane_key(), Some(checklist));
        assert_eq!(main.tab.composer.read(app).prompt_text(app), "Notes!");
        assert_eq!(main.open_tabs().count(), 3);
        let displaced = main.open_tabs().find(|tab| tab.key() == plan).unwrap();
        assert_eq!(displaced.composer.read(app).prompt_text(app), "Plan");
    });
    visual.simulate_keystrokes(TAB_SEARCH);
    visual.simulate_input("is:active");
    visual.simulate_keystrokes("alt-enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-open-beside-0").is_none());
    assert!(view.read_with(cx, |main, _| main.finder_open.is_open()));
}

#[gpui_kit::test]
fn review_idle_tabs_closes_only_listed_matches_and_keeps_history(cx: &mut TestAppContext) {
    use super::super::tabs::TabAction;
    use super::reuse_prompt::click;
    let ports = Arc::new(TestPorts::default());
    for id in [1, 2, 3, 4, 5, 6, 3] {
        ports
            .loads
            .lock()
            .push_back(Box::pin(async move { Ok(page(id)) }));
    }
    let (window, view) = setup_at(cx, ports.clone(), size(px(560.), px(580.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    for id in 1..=6 {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.navigate(Some(ConversationId(id)), window, cx);
                });
            })
            .unwrap();
        visual.run_until_parked();
        if id == 1 {
            visual.dispatch_action(TabAction::TogglePin);
        }
        if id == 4 {
            visual.simulate_input("Draft four");
        }
    }
    visual.dispatch_action(TabAction::Split);
    visual.simulate_keystrokes("f1");
    visual.simulate_input("review idle tabs");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-open-tab-1").is_some());
    assert!(visual.debug_bounds("finder-open-tab-2").is_none());
    let before = view.read_with(cx, |main, _| (main.tab.key(), main.other_pane_key()));
    assert!(before.1.is_some());
    click(&mut visual, "close-idle-tabs");
    view.read_with(cx, |main, app| {
        assert!(!main.finder_open.is_open());
        assert_eq!((main.tab.key(), main.other_pane_key()), before);
        let kept: Vec<_> = main
            .open_tabs()
            .filter_map(|tab| tab.id.map(|id| id.0))
            .collect();
        assert_eq!(kept, vec![1, 4, 5, 6]);
        assert_eq!(
            main.tab_for_conversation(ConversationId(4))
                .unwrap()
                .composer
                .read(app)
                .prompt_text(app),
            "Draft four"
        );
    });
    assert!(ports.deleted.lock().is_empty());
    visual.dispatch_action(TabAction::Reopen);
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, _| main.tab.id),
        Some(ConversationId(3))
    );
}

#[gpui_kit::test]
fn idle_filter_can_be_narrowed_to_one_title(cx: &mut TestAppContext) {
    use super::reuse_prompt::click;
    let ports = Arc::new(TestPorts::default());
    for id in 1..=3 {
        ports
            .loads
            .lock()
            .push_back(Box::pin(async move { Ok(page(id)) }));
    }
    let (window, view) = setup(cx, ports);
    cx.run_until_parked();
    for id in 1..=3 {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.navigate(Some(ConversationId(id)), window, cx);
                });
            })
            .unwrap();
        cx.run_until_parked();
    }
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(TAB_SEARCH);
    visual.simulate_input("IS:IDLE Thread 1");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-open-tab-0").is_some());
    assert!(visual.debug_bounds("finder-open-tab-1").is_none());
    click(&mut visual, "close-idle-tabs");
    view.read_with(cx, |main, _| {
        assert!(main.tab_for_conversation(ConversationId(1)).is_none());
        assert!(main.tab_for_conversation(ConversationId(2)).is_some());
        assert_eq!(main.tab.id, Some(ConversationId(3)));
    });
}

#[gpui_kit::test]
fn activity_view_is_local_to_the_focused_conversation(cx: &mut TestAppContext) {
    use super::super::tabs::TabAction;
    use crate::components::conversation::ActivityView;
    let (window, view) = setup(cx, Arc::new(TestPorts::default()));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    let mode = || {
        view.read_with(cx, |main, app| {
            main.tab.conversation.read(app).activity_view()
        })
    };
    visual.simulate_keystrokes("f1");
    visual.simulate_input("Quiet activity");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(mode(), ActivityView::Quiet);
    visual.dispatch_action(TabAction::New);
    visual.run_until_parked();
    assert_eq!(mode(), ActivityView::Quiet);
    visual.simulate_input("Keep this tab");
    visual.dispatch_action(TabAction::New);
    assert_eq!(mode(), ActivityView::Standard);
    visual.simulate_keystrokes("f1");
    visual.simulate_input("Expanded activity");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(mode(), ActivityView::Expanded);
    visual.dispatch_action(TabAction::Previous);
    assert_eq!(mode(), ActivityView::Quiet);
}

#[gpui_kit::test]
fn compact_finder_keeps_every_scope_and_close_control_inside_the_dialog(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, Arc::new(TestPorts::default()), size(px(344.), px(456.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(super::super::finder::FinderAction::Files);
    visual.run_until_parked();
    let dialog = visual.debug_bounds("finder-dialog").unwrap();
    assert!(dialog.left() >= px(0.) && dialog.right() <= px(344.) && dialog.bottom() <= px(456.));
    for selector in [
        "finder-chats",
        "finder-tabs",
        "finder-files",
        "finder-bookmarks",
        "finder-actions",
        "close-finder",
    ] {
        let button = visual.debug_bounds(selector).unwrap();
        assert!(
            button.left() >= dialog.left() && button.right() <= dialog.right(),
            "{selector}"
        );
    }
    for selector in ["finder-actions", "close-finder"] {
        let button = visual.debug_bounds(selector).unwrap();
        visual.simulate_click(button.center(), gpui_kit::Modifiers::default());
        visual.run_until_parked();
    }
    assert!(!view.read_with(cx, |main, _| main.finder_open.is_open()));
}
