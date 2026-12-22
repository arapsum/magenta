use super::{
    reuse_prompt::{click, load_page, stored_message},
    *,
};
use gpui_kit::VisualTestContext;

fn bookmarked_thread() -> ConversationPage {
    let mut thread = page(7);
    thread.page.messages = vec![
        stored_message(&thread, 95, MessageRole::User, "A useful question"),
        stored_message(&thread, 96, MessageRole::Assistant, "A useful answer"),
    ];
    thread
}

#[gpui_kit::test]
fn two_stars_in_one_chat_survive_reload_and_open_the_exact_message(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = load_page(cx, ports.clone(), bookmarked_thread());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "add-bookmark-95");
    click(&mut visual, "add-bookmark-96");
    assert!(visual.debug_bounds("remove-bookmark-96").is_some());
    assert_eq!(ports.bookmarks.lock().len(), 2);
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-t"
    } else {
        "ctrl-t"
    });
    visual.simulate_input("Draft in a separate tab");
    visual.dispatch_action(OpenConversationFinder);
    visual.run_until_parked();
    click(&mut visual, "finder-bookmarks");
    assert!(visual.debug_bounds("finder-bookmark-95").is_some());
    assert!(visual.debug_bounds("finder-bookmark-96").is_some());
    visual.simulate_input("95");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-bookmark-96").is_none());
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(bookmarked_thread()) }));
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(
        ports.around_loads.lock().as_slice(),
        &[(ConversationId(7), MessageSequence(95))]
    );
    click(&mut visual, "remove-bookmark-95");
    assert_eq!(
        ports.bookmarks.lock().as_slice(),
        &[(ConversationId(7), MessageId(96))]
    );
    visual.simulate_keystrokes("ctrl-tab");
    view.read_with(cx, |main, cx| {
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Draft in a separate tab"
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn failed_save_and_empty_bookmarks_do_not_change_the_chat(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.fail_save.store(true, Ordering::SeqCst);
    let (window, view) = load_page(cx, ports, bookmarked_thread());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "add-bookmark-96");
    assert!(visual.debug_bounds("add-bookmark-96").is_some());
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-shift-b"
    } else {
        "ctrl-shift-b"
    });
    visual.run_until_parked();
    visual.simulate_keystrokes("down enter");
    assert!(view.read_with(cx, |main, _| main.finder_open.is_open()));
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(main.open_tabs().count(), 1);
    });
}

#[gpui_kit::test]
fn arrow_navigation_keeps_the_selected_bookmark_in_view(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .bookmarks
        .lock()
        .extend((1..=22).map(|id| (ConversationId(7), MessageId(id))));
    let (window, _) = setup_at(cx, ports, size(px(428.), px(480.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.run_until_parked();
    click(&mut visual, "finder-bookmarks");
    visual.simulate_keystrokes("up");
    visual.run_until_parked();
    let last = visual.debug_bounds("finder-bookmark-1").unwrap();
    let viewport = visual.debug_bounds("finder-result-list").unwrap();
    assert!(
        last.top() >= viewport.top() && last.bottom() <= viewport.bottom(),
        "{last:?} outside {viewport:?}"
    );
}
