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
    assert!(visual.debug_bounds("reply-actions-20").is_none());
    click(&mut visual, "reply-actions-21");
    visual.simulate_keystrokes("down down enter");
    visual.run_until_parked();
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
    click(&mut visual, "reply-actions-9");
    visual.simulate_keystrokes("down down enter");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.operation, Operation::Idle);
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Unsent");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn editing_an_older_question_keeps_its_source_and_opens_a_detached_branch(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports.models.lock().push(model("model"));
    let mut original = page(7);
    let root = std::env::temp_dir();
    original.conversation.mode = ConversationMode::Agent;
    original.conversation.workspace_root = Some(root.clone());
    original.page.has_newer = true;
    original.page.newer_cursor = Some(MessageSequence(31));
    let prompt = "/review this example\n\nKeep the details.";
    let mut question = stored_message(&original, 30, MessageRole::User, prompt);
    question.message.command_id = Some(CommandId::new("review"));
    question.message.attachments.push(Attachment {
        name: "screenshot.png".into(),
        path: std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/magenta-conversation.png"),
        mime_type: "image/png".into(),
        byte_size: 0,
        managed: false,
    });
    original.page.messages = vec![
        question,
        stored_message(&original, 31, MessageRole::Assistant, "Original answer"),
    ];
    let mut branch = page(8);
    branch.page.messages = vec![
        stored_message(&branch, 20, MessageRole::User, "Earlier question"),
        stored_message(&branch, 21, MessageRole::Assistant, "Earlier answer"),
    ];
    *ports.edit_branch_result.lock() = Some(Box::pin(async { Ok((Some(branch), prompt.into())) }));
    let (window, view) = load_page(cx, ports.clone(), original.clone());
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.composer.update(cx, |composer, cx| {
                    composer.prepare_continuation("Source draft", window, cx);
                });
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("edit-branch-message-31").is_none());
    click(&mut visual, "edit-branch-message-30");
    assert_eq!(
        *ports.edit_branches.lock(),
        [(ConversationId(7), MessageId(30))]
    );
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 2);
        assert_eq!(main.tab.id, Some(ConversationId(8)));
        let thread = main.tab.conversation.read(cx).snapshot().unwrap();
        assert_eq!(thread.conversation.mode, ConversationMode::Chat);
        assert_eq!(thread.messages.len(), 2);
        assert_eq!(thread.messages[1].content, "Earlier answer");
        let composer = main.tab.composer.read(cx);
        assert_eq!(composer.prompt_text(cx), prompt);
        let request = composer.request(cx).unwrap();
        assert!(request.workspace_root.is_none());
        assert!(request.command_id.is_none());
        assert_eq!(request.attachments, [] as [std::path::PathBuf; 0]);
        assert_eq!(
            request.project_excerpts,
            [] as [magenta_application::ProjectExcerpt; 0]
        );
    });
    visual.simulate_input(" Add a test.");
    assert_eq!(
        view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx)),
        format!("{prompt} Add a test.")
    );
    click(&mut visual, "conversation-tab-0");
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        let conversation = main.tab.conversation.read(cx);
        assert!(conversation.is_viewing_older_messages());
        let expected: Vec<_> = original
            .page
            .messages
            .into_iter()
            .map(|row| row.message)
            .collect();
        assert_eq!(conversation.snapshot().unwrap().messages, expected);
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Source draft");
        assert_eq!(main.tab.composer.read(cx).workspace_root(), Some(root));
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn editing_a_first_question_opens_a_plain_draft_and_excludes_blank_messages(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let mut original = page(7);
    original.page.messages = vec![
        stored_message(&original, 1, MessageRole::User, "First question"),
        stored_message(&original, 2, MessageRole::Assistant, "First answer"),
        stored_message(&original, 3, MessageRole::User, "  \n  "),
    ];
    *ports.edit_branch_result.lock() =
        Some(Box::pin(async { Ok((None, "First question".into())) }));
    let (window, view) = load_page(cx, ports.clone(), original);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Keep this draft");
    assert!(visual.debug_bounds("edit-branch-message-3").is_none());
    click(&mut visual, "edit-branch-message-1");
    view.read_with(cx, |main, cx| {
        assert!(main.tab.id.is_none());
        assert_eq!(main.open_tabs().count(), 2);
        assert!(main.tab.conversation.read(cx).snapshot().is_none());
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "First question");
    });
    click(&mut visual, "conversation-tab-0");
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Keep this draft"
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn editing_during_a_reply_or_store_conflict_keeps_the_source_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let mut original = page(7);
    original.page.messages = vec![stored_message(&original, 1, MessageRole::User, "Question")];
    let mut response = stored_message(&original, 2, MessageRole::Assistant, "Reply").message;
    response.status = MessageStatus::Streaming;
    let conversation = original.conversation.clone();
    let (window, view) = load_page(cx, ports.clone(), original);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Keep this draft");
    window
        .update(cx, |_, _, cx| {
            view.update(cx, |main, _| {
                main.response_runs.insert_terminal(response, conversation);
                main.response_runs
                    .runs
                    .get_mut(&MessageId(2))
                    .unwrap()
                    .streaming = true;
            });
        })
        .unwrap();
    click(&mut visual, "edit-branch-message-1");
    assert!(ports.edit_branches.lock().is_empty());

    window
        .update(cx, |_, _, cx| {
            view.update(cx, |main, _| {
                assert!(main.response_runs.mark_saved(MessageId(2)));
            });
        })
        .unwrap();
    *ports.edit_branch_result.lock() = Some(Box::pin(async {
        Err(StorageError::new(
            StorageErrorKind::Conflict,
            std::io::Error::other("Conversation changed"),
        ))
    }));
    click(&mut visual, "edit-branch-message-1");
    assert_eq!(
        *ports.edit_branches.lock(),
        [(ConversationId(7), MessageId(1))]
    );
    view.read_with(cx, |main, cx| {
        assert_eq!(main.operation, Operation::Idle);
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Keep this draft"
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
