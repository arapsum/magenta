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

#[gpui_kit::test]
fn prompt_marks_stay_fixed_and_jump_without_changing_the_draft(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let ports = Arc::new(TestPorts::default());
    let mut thread = turns(1);
    for i in 4..=13 {
        let role = if i % 2 == 0 {
            MessageRole::User
        } else {
            MessageRole::Assistant
        };
        let next = stored_message(
            &thread,
            i,
            role,
            "A longer paragraph for testing the prompt navigation.",
        );
        thread.page.messages.push(next);
    }
    let (window, view) = load_page(cx, ports.clone(), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Keep this");
    let rail = visual.debug_bounds("prompt-rail").unwrap();
    assert!(visual.debug_bounds("prompt-hint").is_none());
    visual.update(|w, cx| {
        w.hover("prompt-rail", cx);
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        w.hover(("prompt-mark", 4_u64), cx);
        w.render_frame(cx);
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-hint").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-hint").is_none());
    assert!(visual.debug_bounds("prompt-mark-2").is_none());
    visual.update(|w, cx| {
        w.hover("prompt-rail", cx);
        w.render_frame(cx);
    });
    visual.run_until_parked();
    super::reuse_prompt::click(&mut visual, "prompt-mark-4");
    assert!(visual.debug_bounds("current-question-4").is_some());
    assert_eq!(visual.debug_bounds("prompt-rail").unwrap(), rail);
    visual.simulate_mouse_move(
        gpui_kit::point(px(100.), px(100.)),
        None,
        gpui_kit::Modifiers::default(),
    );
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-hint").is_none());
    super::reuse_prompt::click(&mut visual, "jump-to-latest-message");
    assert!(visual.debug_bounds("current-question-4").is_none());
    visual.simulate_input(" draft");
    view.read_with(&visual, |m, cx| {
        assert_eq!(m.tab.composer.read(cx).prompt_text(cx), "Keep this draft");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn prompt_marks_keyboard_navigation_survives_resize(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let mut thread = turns(1);
    for i in 4..=30 {
        let turn = stored_message(&thread, i, MessageRole::User, "Question");
        thread.page.messages.push(turn);
    }
    let (window, view) = load_page(cx, Arc::new(TestPorts::default()), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|w, cx| {
        w.activate_window();
        w.render_frame(cx);
        for _ in 0..90 {
            w.press("tab", cx);
            if w.find("prompt-rail").focused() == Some(true) {
                return;
            }
        }
        panic!(
            "Missing prompt navigation Tab stop at {:?}",
            w.find("prompt-rail").bounds()
        );
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-hint").is_some());
    visual.simulate_resize(size(px(452.), px(620.)));
    visual.run_until_parked();
    for (keys, marker) in [
        ("home down enter", "current-question-4"),
        ("end up enter", "current-question-29"),
        ("home enter", "current-question-1"),
    ] {
        visual.update(|w, cx| {
            for key in keys.split_whitespace() {
                w.press(key, cx);
            }
        });
        visual.run_until_parked();
        assert!(visual.debug_bounds(marker).is_some(), "{marker}");
    }
    let composer = visual.debug_bounds("prompt-composer-surface").unwrap();
    visual.simulate_event(gpui_kit::ScrollEvent {
        position: gpui_kit::point(composer.center().x, px(300.)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-1200.))),
        ..Default::default()
    });
    visual.run_until_parked();
    visual.simulate_keystrokes("end home");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-hint").is_some());
    // The stationary pointer can be over a different target from the
    // keyboard ring. It must not hijack Enter, or keep a hint after Escape.
    visual.update(|w, cx| {
        w.press("down", cx);
        w.hover(("prompt-mark", 6_u64), cx);
        w.render_frame(cx);
        w.press("enter", cx);
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("current-question-4").is_some());
    visual.update(|w, cx| {
        w.press("down", cx);
        w.hover(("prompt-mark", 7_u64), cx);
        w.render_frame(cx);
        w.press("escape", cx);
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-hint").is_none());
    visual.simulate_input("Ready");
    view.read_with(&visual, |m, cx| {
        assert_eq!(m.tab.composer.read(cx).prompt_text(cx), "Ready");
    });
}

#[gpui_kit::test]
fn prompt_marks_fade_after_scrolling_without_moving_the_composer(cx: &mut TestAppContext) {
    let mut thread = turns(1);
    for i in 4..=15 {
        let turn = stored_message(
            &thread,
            i,
            MessageRole::User,
            "Can you explain this example?",
        );
        thread.page.messages.push(turn);
    }
    let (window, _) = load_page(cx, Arc::new(TestPorts::default()), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|_, cx| cx.set_reduce_motion(true));
    let composer = visual.debug_bounds("prompt-composer-surface").unwrap();
    let rail = visual.debug_bounds("prompt-rail").unwrap();
    assert!(visual.debug_bounds("prompt-mark-4").is_none());
    visual.simulate_event(gpui_kit::ScrollEvent {
        position: gpui_kit::point(composer.center().x, rail.center().y),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(280.))),
        ..Default::default()
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-mark-4").is_some());
    assert!(visual.debug_bounds("prompt-hint").is_none());
    assert_eq!(visual.debug_bounds("prompt-rail").unwrap(), rail);
    assert_eq!(
        visual.debug_bounds("prompt-composer-surface").unwrap(),
        composer
    );
    visual
        .background_executor
        .advance_clock(std::time::Duration::from_millis(1200));
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-mark-4").is_none());
}

#[gpui_kit::test]
fn reply_menu_reaches_the_heading_in_a_long_answer(cx: &mut TestAppContext) {
    let mut thread = turns(1);
    thread.page.messages.truncate(2);
    thread.page.messages[1].message.content = format!(
        "## Overview\n\n{}",
        "The example keeps the original draft and shows a separate preview.\n\n".repeat(28)
    );
    let ports = Arc::new(TestPorts::default());
    let (window, _) = load_page(cx, ports.clone(), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    super::reuse_prompt::click(&mut visual, "reply-actions-2");
    visual.simulate_keystrokes("down down right down enter");
    visual.run_until_parked();
    let heading = visual
        .debug_bounds("reply-heading-0")
        .expect("Overview heading");
    assert!(
        heading.top() >= px(52.) && heading.top() < px(200.),
        "{heading:?}"
    );
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn reply_menu_reaches_the_twenty_first_heading(cx: &mut TestAppContext) {
    let mut thread = turns(1);
    thread.page.messages.truncate(2);
    let prefix = "## C\n\nExample.\n\n".repeat(20);
    thread.page.messages[1].message.content = format!(
        "{prefix}## C# ##\n\n{}",
        "The last section contains sample code.\n\n".repeat(20)
    );
    let (window, _) = load_page(cx, Arc::new(TestPorts::default()), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    super::reuse_prompt::click(&mut visual, "reply-actions-2");
    // Right selects the first submenu item. Up wraps to its final entry.
    visual.simulate_keystrokes("down down right up enter");
    visual.run_until_parked();
    let heading = visual.debug_bounds("reply-heading-320").unwrap();
    assert!(
        heading.top() >= px(52.) && heading.top() < px(200.),
        "{heading:?}"
    );
}

#[gpui_kit::test]
fn prompt_escape_on_an_older_page_keeps_question_shortcuts_active(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let ports = Arc::new(TestPorts::default());
    let mut thread = turns(1);
    thread.page.has_newer = true;
    let (window, view) = load_page(cx, ports.clone(), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|w, cx| {
        w.activate_window();
        w.render_frame(cx);
        for _ in 0..80 {
            w.press("tab", cx);
            if w.find("prompt-rail").focused() == Some(true) {
                w.press("enter", cx);
                w.press("escape", cx);
                return;
            }
        }
        panic!("Missing older page navigation");
    });
    visual.run_until_parked();
    visual.update(|w, cx| assert!(view.read(cx).focus_handle.is_focused(w)));
    ports
        .later_pages
        .lock()
        .push_back(Box::pin(async { Ok(turns(4).page) }));
    visual.simulate_keystrokes("alt-pagedown");
    visual.run_until_parked();
    assert!(visual.debug_bounds("current-question-4").is_some());
}

#[gpui_kit::test]
fn heading_jump_menu_uses_parsed_markdown_labels(cx: &mut TestAppContext) {
    use gpui_kit::test::{TestQueryExt as _, TestWindowExt as _};
    let mut thread = turns(1);
    thread.page.messages.truncate(2);
    thread.page.messages[1].message.content =
        "## C# ##\n\n   ## **Build** details\n\n##\tTabbed\n\nSetext\n---\n\n```\n## Faux\n```"
            .into();
    let (window, _) = load_page(cx, Arc::new(TestPorts::default()), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    super::reuse_prompt::click(&mut visual, "reply-actions-2");
    visual.simulate_keystrokes("down down right");
    visual.run_until_parked();
    visual.update(|w, cx| {
        w.render_frame(cx);
        for name in ["C#", "Build details", "Tabbed", "Setext"] {
            assert!(w.try_find_by_label(name).is_some(), "{name}");
        }
        assert!(w.try_find_by_label("Faux").is_none());
    });
}

#[gpui_kit::test]
fn question_shortcut_starts_at_the_scrolled_turn_before_any_jump(cx: &mut TestAppContext) {
    for (key, expected) in [
        ("alt-pageup", "current-question-2"),
        ("alt-pagedown", "current-question-4"),
    ] {
        let mut thread = turns(1);
        thread.page.messages.clear();
        let content = "Question\n".repeat(10);
        for id in 1..=8 {
            let prompt = stored_message(&thread, id, MessageRole::User, &content);
            thread.page.messages.push(prompt);
        }
        let (window, view) = load_page(cx, Arc::new(TestPorts::default()), thread);
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.simulate_resize(size(px(452.), px(620.)));
        visual.run_until_parked();
        visual.update(|_, cx| {
            let conversation = view.read(cx).tab.conversation.clone();
            conversation.update(cx, |thread, cx| thread.scroll_to_message(MessageId(3), cx));
        });
        visual.run_until_parked();
        assert!(visual.debug_bounds("current-question-3").is_none());
        visual.simulate_keystrokes(key);
        visual.run_until_parked();
        assert!(visual.debug_bounds(expected).is_some(), "{key}");
    }
}

#[gpui_kit::test]
fn question_shortcut_reaches_the_first_prompt_after_a_leading_reply(cx: &mut TestAppContext) {
    use gpui_kit::test::TestWindowExt as _;
    let mut thread = turns(1);
    thread.page.messages = vec![
        stored_message(
            &thread,
            1,
            MessageRole::Assistant,
            &"Previous answer.\n\n".repeat(40),
        ),
        stored_message(&thread, 2, MessageRole::User, "First prompt"),
        stored_message(&thread, 3, MessageRole::Assistant, "Answer"),
        stored_message(&thread, 4, MessageRole::User, "Second prompt"),
    ];
    let (window, view) = load_page(cx, Arc::new(TestPorts::default()), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(452.), px(620.)));
    visual.simulate_input("Keep me");
    visual.run_until_parked();
    visual.update(|_, cx| {
        let conversation = view.read(cx).tab.conversation.clone();
        conversation.update(cx, |thread, cx| thread.scroll_to_message(MessageId(1), cx));
    });
    visual.run_until_parked();
    let assert_marks = |visual: &mut VisualTestContext, selected| {
        visual.update(|w, cx| {
            w.hover("prompt-rail", cx);
            w.render_frame(cx);
            assert_eq!(w.find(("prompt-mark", 2_u64)).selected(), Some(selected));
            assert_eq!(w.find(("prompt-mark", 4_u64)).selected(), Some(false));
        });
    };
    assert_marks(&mut visual, false);
    visual.simulate_keystrokes("alt-pagedown");
    visual.run_until_parked();
    assert!(visual.debug_bounds("current-question-2").is_some());
    assert_marks(&mut visual, true);
    view.read_with(&visual, |main, app| {
        assert_eq!(main.tab.composer.read(app).prompt_text(app), "Keep me");
    });
}
