use super::reuse_prompt::{click, load_page, stored_message};
use super::*;
use gpui_kit::VisualTestContext;

#[gpui_kit::test]
fn branching_a_saved_reply_preserves_the_source_and_can_return_to_the_exact_turn(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let mut original = page(7);
    let root = std::env::temp_dir();
    original.conversation.mode = ConversationMode::Agent;
    original.conversation.workspace_root = Some(root.clone());
    original.page.messages = vec![
        stored_message(&original, 20, MessageRole::User, "Design a test"),
        stored_message(&original, 21, MessageRole::Assistant, "Use a fixture"),
    ];
    let mut branch = page(8);
    branch.page.messages = vec![
        stored_message(&branch, 60, MessageRole::User, "Design a test"),
        stored_message(&branch, 61, MessageRole::Assistant, "Use a fixture"),
    ];
    ports
        .summaries
        .lock()
        .extend([summary(7, "Testing"), summary(8, "Branch of Testing")]);
    *ports.branch_result.lock() = Some(branch);
    ports.origins.lock().insert(
        ConversationId(8),
        BranchOrigin {
            conversation_id: ConversationId(7),
            message_id: MessageId(21),
            message_sequence: MessageSequence(21),
            title: "Testing".into(),
        },
    );
    let (window, view) = load_page(cx, ports.clone(), original.clone());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Keep me");
    assert!(visual.debug_bounds("branch-message-20").is_none());
    click(&mut visual, "branch-message-21");
    assert_eq!(*ports.branches.lock(), [(ConversationId(7), MessageId(21))]);
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 2);
        assert_eq!(main.tab.id, Some(ConversationId(8)));
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "");
        assert!(main.tab.composer.read(cx).workspace_root().is_none());
        assert_eq!(
            main.tab
                .conversation
                .read(cx)
                .snapshot()
                .unwrap()
                .messages
                .len(),
            2
        );
    });
    assert!(visual.debug_bounds("branch-origin").is_some());
    ports
        .loads
        .lock()
        .push_back(Box::pin(async move { Ok(original) }));
    click(&mut visual, "branch-source");
    assert_eq!(
        *ports.around_loads.lock(),
        [(ConversationId(7), MessageSequence(21))]
    );
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 2);
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Keep me");
        assert_eq!(main.tab.composer.read(cx).workspace_root(), Some(root));
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn failed_branch_leaves_the_page_and_draft_alone(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let mut original = page(7);
    original.page.messages.push(stored_message(
        &original,
        9,
        MessageRole::Assistant,
        "Response",
    ));
    let (window, view) = load_page(cx, ports.clone(), original);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Unsent");
    click(&mut visual, "branch-message-9");
    view.read_with(cx, |main, cx| {
        assert_eq!(main.operation, Operation::Idle);
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Unsent");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
