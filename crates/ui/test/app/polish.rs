use super::*;

#[gpui_kit::test]
fn recent_cards_use_unarchived_history_with_matching_project_and_resume_the_tab(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let mut project = summary(1, "Workspace");
    project.workspace_root = Some("/project".into());
    ports.summaries.lock().extend([
        project,
        summary(2, "Open this"),
        summary(3, "Second"),
        summary(4, "Third"),
        summary(5, "Older"),
    ]);
    ports.archived.lock().push(summary(6, "Old"));
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(2)) }));
    let (window, view) = setup(cx, ports);
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    for selector in ["resume-chat-2", "resume-chat-3", "resume-chat-4"] {
        assert!(visual.debug_bounds(selector).is_some());
    }
    for selector in ["resume-chat-1", "resume-chat-5", "resume-chat-6"] {
        assert!(visual.debug_bounds(selector).is_none());
    }
    view.read_with(cx, |main, cx| {
        let matching = main
            .sidebar
            .read(cx)
            .recent_chats(Some(std::path::Path::new("/project")));
        assert_eq!(matching.len(), 1);
        assert_eq!(matching[0].id, ConversationId(1));
    });
    let card = visual.debug_bounds("resume-chat-2").unwrap();
    visual.simulate_click(card.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, _| main.tab.id),
        Some(ConversationId(2))
    );
}

#[gpui_kit::test]
fn changing_suggestions_only_fills_a_draft_after_picking_one(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    ports.summaries.lock().push(summary(1, "Earlier"));
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let editor = visual.debug_bounds("prompt-composer-surface").unwrap();
    let refresh = visual.debug_bounds("cycle-starters").unwrap();
    visual.simulate_click(refresh.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, cx| !main.tab.composer.read(cx).has_draft(cx)));
    let pick = visual.debug_bounds("prompt-starter-0").unwrap();
    visual.simulate_click(pick.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, cx| {
        main.tab
            .composer
            .read(cx)
            .prompt_text(cx)
            .contains("audience")
    }));
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert!(visual.debug_bounds("recent-chats").is_none());
    assert_eq!(
        editor.origin,
        visual
            .debug_bounds("prompt-composer-surface")
            .unwrap()
            .origin
    );
}

#[gpui_kit::test]
fn folding_history_keeps_attention_items_and_finder_results(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let mut today = summary(3, "Today");
    today.updated_at = Timestamp(chrono::Utc::now().timestamp_millis());
    ports
        .summaries
        .lock()
        .extend([today, summary(1, "Older"), summary(2, "Needs review")]);
    let (window, view) = setup(cx, ports);
    cx.run_until_parked();
    let sidebar = view.read_with(cx, |main, _| main.sidebar.clone());
    sidebar.update(cx, |sidebar, cx| {
        sidebar.set_run_indicator(
            ConversationId(2),
            Some(crate::components::sidebar::ConversationActivity::AwaitingApproval),
            cx,
        );
    });
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    for visible in [false, true] {
        let toggle = visual.debug_bounds("history-section-Older").unwrap();
        visual.simulate_click(toggle.center(), gpui_kit::Modifiers::default());
        visual.run_until_parked();
        assert_eq!(
            visual.debug_bounds("sidebar-conversation-1").is_some(),
            visible
        );
        assert!(visual.debug_bounds("sidebar-conversation-2").is_some());
        assert!(visual.debug_bounds("sidebar-conversation-3").is_some());
        assert_eq!(
            sidebar.read_with(cx, |sidebar, _| sidebar
                .matching_conversations("Older")
                .len()),
            1
        );
    }
}

#[gpui_kit::test]
fn compact_setup_keeps_chat_action_above_optional_tool_checks(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, _) = setup_at(cx, ports.clone(), size(px(520.), px(610.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("setup-commands").is_none());
    for expanded in [true, false] {
        let button = visual.debug_bounds("setup-tools").unwrap();
        visual.simulate_click(button.center(), gpui_kit::Modifiers::default());
        visual.run_until_parked();
        assert_eq!(visual.debug_bounds("setup-commands").is_some(), expanded);
        let primary = visual.debug_bounds("setup-primary-action").unwrap();
        assert!(
            primary.top() > px(0.)
                && primary.bottom() <= visual.debug_bounds("setup-tools").unwrap().top()
        );
    }
    assert_eq!(ports.login_requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn folding_repeated_code_is_local_and_copy_keeps_all_lines(cx: &mut TestAppContext) {
    let code = "a\nb\nc\nd\ne\nf\ng\nh";
    let block = format!("```text\n{code}\n```\n\n");
    let mut thread = page(9);
    let answer =
        reuse_prompt::stored_message(&thread, 12, MessageRole::Assistant, &block.repeat(2));
    thread.page.messages.push(answer);
    let (window, _) = reuse_prompt::load_page(cx, Arc::new(TestPorts::default()), thread);
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    assert_eq!(block.len(), 29);
    let second = "code-body-29";
    assert!(visual.debug_bounds("code-body-0").is_some());
    assert!(visual.debug_bounds(second).is_some());
    reuse_prompt::click(&mut visual, "fold-code-0");
    assert!(visual.debug_bounds("code-body-0").is_none());
    assert!(visual.debug_bounds(second).is_some());
    reuse_prompt::click(&mut visual, "copy-block-0");
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), code);
    reuse_prompt::click(&mut visual, "fold-code-0");
    assert!(visual.debug_bounds("code-body-0").is_some());
}

#[gpui_kit::test]
fn releasing_send_outside_keeps_the_multiline_draft_and_controls(cx: &mut TestAppContext) {
    use gpui_kit::{Modifiers, MouseButton, VisualTestContext};
    let ports = super::temporary::connected();
    let (window, view) = setup_at(cx, ports.clone(), size(px(400.), px(620.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| {
        window.activate_window();
        view.read(cx)
            .tab
            .composer
            .clone()
            .update(cx, |composer, cx| composer.focus(window, cx));
    });
    visual.simulate_input("First line");
    visual.simulate_keystrokes("shift-enter");
    visual.simulate_input("Second line");
    visual.run_until_parked();
    let send = visual.debug_bounds("prompt-submit").unwrap();
    let surface = visual.debug_bounds("prompt-composer-surface").unwrap();
    visual.simulate_mouse_down(send.center(), MouseButton::Left, Modifiers::default());
    visual.run_until_parked();
    cx.executor()
        .advance_clock(crate::components::motion::PRESS);
    assert_eq!(visual.debug_bounds("prompt-submit"), Some(send));
    visual.simulate_mouse_move(surface.center(), MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(surface.center(), MouseButton::Left, Modifiers::default());
    visual.run_until_parked();
    assert_eq!(
        visual.debug_bounds("prompt-composer-surface"),
        Some(surface)
    );
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    view.read_with(cx, |main, cx| {
        let request = main.tab.composer.read(cx).request(cx).unwrap();
        assert_eq!(request.prompt.as_ref(), "First line\nSecond line");
    });
}
