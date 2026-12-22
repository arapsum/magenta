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
