use super::*;
use gpui_kit::{Modifiers, VisualTestContext};

#[cfg(target_os = "macos")]
const SELECT_ALL: &str = "cmd-a";
#[cfg(not(target_os = "macos"))]
const SELECT_ALL: &str = "ctrl-a";
#[cfg(target_os = "macos")]
const COPY: &str = "cmd-c";
#[cfg(not(target_os = "macos"))]
const COPY: &str = "ctrl-c";

pub(super) fn stored_message(
    page: &ConversationPage,
    id: u64,
    role: MessageRole,
    content: &str,
) -> StoredMessage {
    StoredMessage {
        message: Message {
            id: MessageId(id),
            conversation_id: page.conversation.id,
            role,
            command_id: None,
            content: content.into(),
            status: MessageStatus::Complete,
            attachments: Vec::new(),
            generation_outcome: None,
            failure: None,
            assistant_trace: AssistantTrace::default(),
        },
        sequence: MessageSequence(id.cast_signed()),
        created_at: Timestamp(0),
        generation: page.conversation.generation.clone(),
        omitted_context_messages: 0,
    }
}

pub(super) fn load_page(
    cx: &mut TestAppContext,
    ports: Arc<TestPorts>,
    loaded: ConversationPage,
) -> TestWindow {
    let id = loaded.conversation.id;
    ports
        .loads
        .lock()
        .push_back(Box::pin(async move { Ok(loaded) }));
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_with_projects_at(cx, ports, size(px(1100.), px(900.)));
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| main.navigate(Some(id), window, cx));
        })
        .unwrap();
    cx.run_until_parked();
    (window, view)
}

pub(super) fn click(visual: &mut VisualTestContext, id: &'static str) {
    let bounds = visual
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("missing {id}"));
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn reuse_prompt_from_a_paged_project_opens_an_editable_text_only_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports.models.lock().push(model("gpt-test"));
    let mut loaded = page(7);
    let project = std::path::PathBuf::from("/demo/project");
    loaded.conversation.mode = ConversationMode::Agent;
    loaded.conversation.workspace_root = Some(project.clone());
    loaded.page.has_newer = true;
    loaded.page.newer_cursor = Some(MessageSequence(70));
    let prompt = "  Inspect `x` in this file.\n\n  Keep the café example.  ";
    let mut stored = stored_message(&loaded, 70, MessageRole::User, prompt);
    stored.message.command_id = Some(CommandId::new("review"));
    stored.message.attachments.push(Attachment {
        name: "screenshot.png".into(),
        path: std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/magenta-conversation.png"),
        mime_type: "image/png".into(),
        byte_size: 0,
        managed: false,
    });
    let original = stored.message.clone();
    loaded.page.messages = vec![stored];
    let (window, view) = load_page(cx, ports.clone(), loaded);
    let source = view.read_with(cx, |main, _| main.tab.key());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.composer.update(cx, |composer, cx| {
                    composer.prepare_continuation("Keep this source draft", window, cx);
                    composer.prepare_model_retry(MessageId(71), window, cx);
                });
            });
        })
        .unwrap();
    visual.run_until_parked();
    click(&mut visual, "question-actions-70");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();

    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 2);
        assert_ne!(main.tab.key(), source);
        assert!(main.tab.id.is_none());
        assert!(!main.tab.workbench_open);
        assert!(main.tab.conversation.read(cx).snapshot().is_none());
        let composer = main.tab.composer.read(cx);
        let request = composer.request(cx).unwrap();
        assert_eq!(request.prompt.as_ref(), prompt.trim());
        assert!(request.command_id.is_none());
        assert_eq!(request.attachments.len(), 0);
        assert!(request.workspace_root.is_none());
        assert!(request.retry_target.is_none());
        assert!(composer.inline_error().is_none());
    });

    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_keystrokes(COPY);
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), prompt);
    visual.simulate_input("Edited in the new tab");
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, cx| main.tab.composer.read(cx).draft_title(cx)),
        "Edited in the new tab"
    );
    click(&mut visual, "conversation-tab-0");
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.key(), source);
        let conversation = main.tab.conversation.read(cx);
        assert!(conversation.is_viewing_older_messages());
        assert_eq!(conversation.snapshot().unwrap().messages, vec![original]);
        let composer = main.tab.composer.read(cx);
        assert_eq!(composer.draft_title(cx), "Keep this source draft");
        assert_eq!(composer.workspace_root(), Some(project));
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn reuse_prompt_waits_for_pending_navigation_and_excludes_empty_or_assistant_text(
    cx: &mut TestAppContext,
) {
    let mut loaded = page(7);
    loaded.page.messages = vec![
        stored_message(&loaded, 70, MessageRole::User, "Reuse this"),
        stored_message(&loaded, 71, MessageRole::Assistant, "Assistant reply"),
        stored_message(&loaded, 72, MessageRole::User, "  \n  "),
    ];
    let (window, view) = load_page(cx, Arc::new(TestPorts::default()), loaded);
    window
        .update(cx, |_, _, cx| {
            view.update(cx, |main, _| main.operation = Operation::Preparing);
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("question-actions-71").is_none());
    assert!(visual.debug_bounds("question-actions-72").is_none());
    click(&mut visual, "question-actions-70");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(main.tab.id, Some(ConversationId(7)));
    });
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.operation = Operation::Idle;
                main.continue_navigation(window, cx);
            });
        })
        .unwrap();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 2);
        assert!(main.tab.id.is_none());
        assert_eq!(main.tab.composer.read(cx).draft_title(cx), "Reuse this");
    });
}

#[gpui_kit::test]
fn save_to_library_copies_only_the_question_and_keeps_the_page_and_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let mut loaded = page(7);
    let question = "  Explain {{topic}}.\n\nInclude examples.  ";
    let mut message = stored_message(&loaded, 19, MessageRole::User, question);
    message.message.command_id = Some(CommandId::new("review"));
    loaded.page.messages = vec![
        message,
        stored_message(&loaded, 20, MessageRole::Assistant, "Private response"),
        stored_message(&loaded, 21, MessageRole::User, "  "),
    ];
    let (window, view) = load_page(cx, ports.clone(), loaded);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Preserve this draft");
    assert!(visual.debug_bounds("question-actions-20").is_none());
    assert!(visual.debug_bounds("question-actions-21").is_none());
    click(&mut visual, "question-actions-19");
    visual.simulate_keystrokes("up enter");
    visual.run_until_parked();
    visual.simulate_input("Teaching");
    click(&mut visual, "library-save");
    assert_eq!(
        *ports.prompts.lock(),
        [PromptTemplate {
            name: "Teaching".into(),
            body: question.into(),
        }]
    );
    click(&mut visual, "library-close");
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Preserve this draft"
        );
        assert_eq!(main.open_tabs().count(), 1);
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn quote_reply_appends_markdown_after_a_selected_draft_and_undo_restores_it(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let mut thread = page(7);
    thread.page.messages.push(stored_message(
        &thread,
        77,
        MessageRole::Assistant,
        "**Answer**\n\n/plan λ",
    ));
    let (window, view) = load_page(cx, ports.clone(), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Existing draft");
    visual.simulate_keystrokes(SELECT_ALL);
    visual.run_until_parked();
    click(&mut visual, "quote-reply-77");
    view.read_with(cx, |main, cx| {
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Existing draft\n\n> **Answer**\n>\n> /plan λ\n\n"
        );
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(main.open_tabs().count(), 1);
    });
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-z"
    } else {
        "ctrl-z"
    });
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Existing draft");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn quote_keeps_the_mouse_selection_when_the_toolbar_takes_focus(cx: &mut TestAppContext) {
    use gpui_kit::{MouseButton, point};
    let mut thread = page(7);
    let answer = "Selected words at the beginning\n\nLeave this paragraph out";
    thread
        .page
        .messages
        .push(stored_message(&thread, 77, MessageRole::Assistant, answer));
    let (window, view) = load_page(cx, Arc::new(TestPorts::default()), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let control = visual.debug_bounds("quote-reply-77").unwrap();
    // Select a portion of the last paragraph just above the action row.
    let start = point(control.left() - px(19.), control.top() - px(29.));
    let end = start + point(px(83.), px(0.));
    visual.simulate_mouse_move(start, None, Modifiers::default());
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    visual.run_until_parked();
    visual.simulate_mouse_move(control.center(), None, Modifiers::default());
    visual.run_until_parked();
    click(&mut visual, "quote-reply-77");
    let draft = view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx));
    assert!(draft.starts_with("> "), "{draft:?}");
    assert!(!draft.contains("beginning"), "{draft:?}");
    assert!(draft.contains("eave"), "{draft:?}");
}
