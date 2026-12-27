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
    assert!(visual.debug_bounds("cycle-starters").is_none());
    assert!(visual.debug_bounds("prompt-starter-0").is_none());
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
    visual.simulate_resize(size(px(1280.), px(1220.)));
    visual.run_until_parked();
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

#[gpui_kit::test]
fn resize_alone_switches_the_draft_controls_without_moving_send_on_typing(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, super::temporary::connected(), size(px(1220.), px(800.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| {
        window.activate_window();
        view.read(cx)
            .tab
            .composer
            .clone()
            .update(cx, |composer, cx| composer.focus(window, cx));
    });
    visual.run_until_parked();
    let send = visual.debug_bounds("prompt-submit").unwrap();
    visual.simulate_input("W");
    visual.run_until_parked();
    assert_eq!(visual.debug_bounds("prompt-submit"), Some(send));
    visual.simulate_input("hat changes?\nInclude tests.");
    for width in [720., 360., 1220.] {
        visual.simulate_resize(size(px(width), px(740.)));
        visual.update(|window, cx| {
            window.simulate_next_frame(cx);
        });
        visual.run_until_parked();
        let surface = visual.debug_bounds("prompt-composer-surface").unwrap();
        let send = visual.debug_bounds("prompt-submit").unwrap();
        let model = visual.debug_bounds("prompt-model-selector").unwrap();
        assert_eq!(
            visual.debug_bounds("prompt-library-trigger").is_some(),
            surface.size.width >= px(560.)
        );
        assert!(send.right() <= surface.right());
        assert!(model.right() <= send.left());
        assert!(send.bottom() <= surface.bottom() && surface.bottom() <= px(740.));
    }
    view.read_with(cx, |main, cx| {
        assert_eq!(
            main.tab
                .composer
                .read(cx)
                .request(cx)
                .unwrap()
                .prompt
                .as_ref(),
            "What changes?\nInclude tests."
        );
    });
}

#[gpui_kit::test]
fn repeated_availability_checks_leave_an_unaffected_draft_at_rest(cx: &mut TestAppContext) {
    use futures_util::{FutureExt as _, StreamExt as _};
    let (_, view) = setup(cx, super::temporary::connected());
    cx.run_until_parked();
    let composer = view.read_with(cx, |main, _| main.tab.composer.clone());
    let mut notices = cx.notifications(&composer);
    for _ in 0..8 {
        view.update(cx, |main, cx| main.update_composer_availability(cx));
    }
    assert!(notices.next().now_or_never().is_none());
    composer.update(cx, |draft, cx| draft.set_storage_ready(false, cx));
    assert_eq!(notices.next().now_or_never(), Some(Some(())));
}

fn assert_code_copy(cx: &mut TestAppContext, source: &str, button: &'static str, expected: &str) {
    let mut thread = page(9);
    let answer = reuse_prompt::stored_message(&thread, 12, MessageRole::Assistant, source);
    thread.page.messages.push(answer);
    let (window, _) = reuse_prompt::load_page(cx, Arc::new(TestPorts::default()), thread);
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    reuse_prompt::click(&mut visual, button);
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), expected);
}

#[gpui_kit::test]
fn copy_keeps_literal_math_inside_a_longer_markdown_fence(cx: &mut TestAppContext) {
    assert_code_copy(
        cx,
        "~~~~md\n~~~\n$$x$$\n~~~~\n\n$$y$$",
        "copy-block-0",
        "~~~\n$$x$$",
    );
}

#[gpui_kit::test]
fn copying_an_indented_example_preserves_literal_tex(cx: &mut TestAppContext) {
    assert_code_copy(
        cx,
        "    ~~~md\n    $$x$$\n    ~~~\n\n$$y$$",
        "copy-block-0",
        "~~~md\n$$x$$\n~~~",
    );
}

#[gpui_kit::test]
fn copies_only_the_code_in_a_numbered_list(cx: &mut TestAppContext) {
    assert_code_copy(
        cx,
        "10. Example\n\n    ~~~tex\n    $$x$$\n    ~~~\n\n$$y$$",
        "copy-block-17",
        "$$x$$",
    );
}

#[gpui_kit::test]
fn copying_unfenced_indented_code_preserves_math_delimiters(cx: &mut TestAppContext) {
    assert_code_copy(cx, "    $$x$$\n\n$$y$$", "copy-block-0", "$$x$$");
}

#[gpui_kit::test]
fn copying_a_shell_command_in_a_list_preserves_continuations(cx: &mut TestAppContext) {
    assert_code_copy(
        cx,
        "10. Example\n\n    ~~~sh\n    echo one \\\n      two\n    ~~~",
        "copy-block-17",
        "echo one \\\n  two",
    );
}

#[gpui_kit::test]
fn copying_list_code_with_different_fence_indents_keeps_the_literal(cx: &mut TestAppContext) {
    assert_code_copy(
        cx,
        "1. Example\n\n    ~~~tex\n   $$x$$\n   ~~~\n\n$$y$$",
        "copy-block-16",
        "$$x$$",
    );
}

#[gpui_kit::test]
fn copying_indented_code_after_a_thematic_break(cx: &mut TestAppContext) {
    assert_code_copy(cx, "* * *\n\n    $$x$$\n\n$$y$$", "copy-block-7", "$$x$$");
}

#[gpui_kit::test]
fn copying_indented_code_after_a_divider_within_an_item(cx: &mut TestAppContext) {
    assert_code_copy(
        cx,
        "1. * * *\n\n       $$x$$\n\n$$y$$",
        "copy-block-13",
        "$$x$$",
    );
}
