use super::reuse_prompt::{load_page, stored_message};
use super::*;
use gpui_kit::VisualTestContext;

fn turns(first: u64) -> ConversationPage {
    let mut thread = page(8);
    thread.page.messages = vec![
        stored_message(&thread, first, MessageRole::User, "Question"),
        stored_message(&thread, first + 1, MessageRole::Assistant, "Answer"),
        stored_message(
            &thread,
            first + 2,
            MessageRole::Assistant,
            "More information",
        ),
    ];
    thread.page.older_cursor = Some(MessageSequence(first.cast_signed()));
    thread.page.newer_cursor = Some(MessageSequence((first + 2).cast_signed()));
    thread
}

#[gpui_kit::test]
fn question_shortcuts_skip_assistant_messages_and_cross_history_pages(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let mut loaded = turns(4);
    loaded.page.has_older = true;
    ports
        .earlier_pages
        .lock()
        .push_back(Box::pin(async { Ok(turns(1).page) }));
    let (window, view) = load_page(cx, ports.clone(), loaded);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Unsent draft");
    for (key, marker) in [
        ("alt-pageup", "current-question-4"),
        ("alt-pageup", "current-question-1"),
        ("alt-pageup", "current-question-1"),
        ("alt-pagedown", "current-question-4"),
    ] {
        visual.simulate_keystrokes(key);
        visual.run_until_parked();
        assert!(
            visual.debug_bounds(marker).is_some(),
            "{key} expected {marker}"
        );
    }
    visual.simulate_keystrokes("alt-pagedown");
    visual.run_until_parked();
    assert!(visual.debug_bounds("current-question-4").is_none());
    visual.simulate_input(" preserved");
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Unsent draft preserved"
        );
        assert_eq!(main.tab.id, Some(ConversationId(8)));
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn next_question_from_an_older_page_recovers_from_failure_and_reactivates_input(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let mut loaded = turns(1);
    loaded.page.has_newer = true;
    let (window, view) = load_page(cx, ports.clone(), loaded);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes("f1");
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.finder_open.is_open()));
    visual.simulate_input("previous question");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("current-question-1").is_some());
    visual.simulate_keystrokes("alt-pagedown");
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.history_error.is_some()));
    ports
        .later_pages
        .lock()
        .push_back(Box::pin(async { Ok(turns(4).page) }));
    visual.simulate_keystrokes("alt-pagedown");
    visual.run_until_parked();
    assert!(visual.debug_bounds("current-question-4").is_some());
    visual.simulate_input("My next question");
    view.read_with(cx, |main, app| {
        assert!(!main.tab.conversation.read(app).is_viewing_older_messages());
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "My next question"
        );
        assert!(main.history_error.is_none());
    });
}

#[gpui_kit::test]
fn question_menu_jumps_over_replies_and_keeps_the_current_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let mut thread = turns(1);
    let next = stored_message(&thread, 4, MessageRole::User, "第二个问题\nWhat next?");
    thread.page.messages.push(next);
    let (window, view) = load_page(cx, ports.clone(), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Unsent");
    super::reuse_prompt::click(&mut visual, "titlebar-questions");
    visual.simulate_keystrokes("down down enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("current-question-4").is_some());
    visual.simulate_input(" draft");
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Unsent draft");
        assert_eq!(main.tab.id, Some(ConversationId(8)));
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
