use super::reuse_prompt::{click, load_page, stored_message};
use super::*;
use futures_channel::mpsc;
use gpui_kit::VisualTestContext;

fn connected() -> Arc<TestPorts> {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports
        .models
        .lock()
        .extend([model("left"), model("right"), model("third")]);
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    ports
}

#[gpui_kit::test]
fn compare_requires_confirmation_and_stopping_one_model_preserves_the_other(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    let (a, first) = mpsc::unbounded();
    let (b, second) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(first));
    ports.streams.lock().push_back(Box::pin(second));
    let mut original = page(7);
    original.conversation.mode = ConversationMode::Agent;
    original.conversation.workspace_root = Some(std::env::temp_dir());
    let mut prompt = stored_message(&original, 1, MessageRole::User, "Question");
    prompt.message.command_id = Some(CommandId::new("review"));
    original.page.messages = vec![
        prompt,
        stored_message(&original, 2, MessageRole::Assistant, "Sensitive answer"),
    ];
    let (window, view) = load_page(cx, ports.clone(), original);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Unrelated draft");
    click(&mut visual, "compare-prompt-1");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    visual.simulate_keystrokes("ctrl-t");
    visual.run_until_parked();
    assert_eq!(view.read_with(cx, |main, _| main.open_tabs().count()), 1);
    click(&mut visual, "compare-start");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    let captured = ports.captured.lock().clone();
    assert_ne!(captured[0].generation.model, captured[1].generation.model);
    for request in captured {
        assert!(request.instructions.is_none());
        assert_eq!(request.messages.len(), 1);
        let message = &request.messages[0];
        assert_eq!(message.content, "Question");
        assert!(message.command_id.is_none() && message.attachments.is_empty());
    }
    a.unbounded_send(Ok(GenerationEvent::TextDelta("Partial".into())))
        .unwrap();
    b.unbounded_send(Ok(GenerationEvent::TextDelta("Answer".into())))
        .unwrap();
    visual.run_until_parked();
    click(&mut visual, "compare-stop-0");
    assert!(a.is_closed());
    assert!(!b.is_closed());
    b.unbounded_send(Ok(GenerationEvent::TextDelta(" B".into())))
        .unwrap();
    b.unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
        FinishReason::Stop,
        None,
    ))))
    .unwrap();
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        let answers = main.comparison.as_ref().unwrap().answers.as_ref().unwrap();
        assert_eq!(answers[0].status.label(), "Stopped");
        assert_eq!(answers[0].text, "Partial");
        assert_eq!(answers[1].status.label(), "Complete");
        assert_eq!(answers[1].text, "Answer B");
    });
    click(&mut visual, "compare-close");
    view.read_with(cx, |main, cx| {
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Unrelated draft"
        );
        assert!(main.tab.composer.read(cx).workspace_root().is_some());
    });
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn compare_from_add_menu_allows_editing_before_sending_and_closing_stops_both(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    let (a, first) = mpsc::unbounded();
    let (b, second) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(first));
    ports.streams.lock().push_back(Box::pin(second));
    let (window, view) = setup_at(cx, ports.clone(), size(px(420.), px(710.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "prompt-add-menu-trigger");
    click(&mut visual, "prompt-compare");
    click(&mut visual, "compare-start");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    click(&mut visual, "compare-question");
    visual.simulate_input("New question");
    click(&mut visual, "compare-start");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    assert_eq!(ports.captured.lock()[0].messages[0].content, "New question");
    click(&mut visual, "compare-close");
    assert!(a.is_closed() && b.is_closed());
    assert!(view.read_with(cx, |main, _| main.comparison.is_none()));
}
