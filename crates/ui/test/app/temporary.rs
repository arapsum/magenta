use super::reuse_prompt::{click, load_page, stored_message};
use super::*;
use futures_channel::mpsc;
use gpui_kit::VisualTestContext;

#[cfg(target_os = "macos")]
const OPEN: &str = "cmd-shift-m";
#[cfg(not(target_os = "macos"))]
const OPEN: &str = "ctrl-shift-m";

#[cfg(target_os = "macos")]
const SEND: &str = "cmd-enter";
#[cfg(not(target_os = "macos"))]
const SEND: &str = "ctrl-enter";

pub(super) fn connected() -> Arc<TestPorts> {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports.models.lock().push(model("model"));
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    ports
}

type Sender = mpsc::UnboundedSender<Result<GenerationEvent, ProviderError>>;

pub(super) fn queue(ports: &TestPorts) -> Sender {
    let (sender, receiver) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(receiver));
    sender
}

fn send(visual: &mut VisualTestContext, message: &str) {
    visual.simulate_input(message);
    visual.simulate_keystrokes(SEND);
    visual.run_until_parked();
}

#[gpui_kit::test]
fn temporary_chat_keeps_completed_pairs_and_never_uses_the_open_project(cx: &mut TestAppContext) {
    let ports = connected();
    let first = queue(&ports);
    let second = queue(&ports);
    let third = queue(&ports);
    let mut original = page(23);
    original.conversation.mode = ConversationMode::Agent;
    original.conversation.workspace_root = Some(std::env::temp_dir());
    original.page.messages = vec![
        stored_message(&original, 1, MessageRole::User, "Saved question"),
        stored_message(&original, 2, MessageRole::Assistant, "Saved answer"),
    ];
    let (window, view) = load_page(cx, ports.clone(), original);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Saved draft");
    visual.simulate_keystrokes(OPEN);
    visual.run_until_parked();
    assert!(visual.debug_bounds("temporary-chat").is_some());
    visual.simulate_keystrokes("f1 ctrl-t");
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    send(&mut visual, "/review this");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    first
        .unbounded_send(Ok(GenerationEvent::TextDelta("First answer".into())))
        .unwrap();
    first
        .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))))
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("temporary-answer-0").is_some());
    send(&mut visual, "Second question");
    second
        .unbounded_send(Ok(GenerationEvent::TextDelta("Partial".into())))
        .unwrap();
    visual.run_until_parked();
    send(&mut visual, "Third question");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    click(&mut visual, "temporary-stop");
    assert!(second.is_closed());
    click(&mut visual, "temporary-send");
    let captured = ports.captured.lock().clone();
    assert_eq!(captured.len(), 3);
    assert_eq!(captured[0].messages.len(), 1);
    for request in &captured {
        assert!(request.instructions.is_none());
        assert!(
            request
                .messages
                .iter()
                .all(|message| message.command_id.is_none() && message.attachments.is_empty())
        );
    }
    assert_eq!(
        captured[2]
            .messages
            .iter()
            .map(|message| message.content.as_str())
            .collect::<Vec<_>>(),
        ["/review this", "First answer", "Third question"]
    );
    click(&mut visual, "temporary-close");
    assert!(!third.is_closed());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("temporary-input").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    click(&mut visual, "temporary-discard");
    assert!(third.is_closed());
    visual.simulate_input(" kept");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert!(main.temporary.is_none());
        assert_eq!(main.tab.id, Some(ConversationId(23)));
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Saved draft kept"
        );
        assert!(main.tab.composer.read(cx).workspace_root().is_some());
    });
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn palette_opens_a_blank_session_after_discard_even_on_a_small_window(cx: &mut TestAppContext) {
    let ports = connected();
    let (window, view) = setup_at(cx, ports.clone(), size(px(394.), px(470.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes("f1");
    visual.simulate_input("temporary");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    visual.simulate_input("Forget this draft");
    click(&mut visual, "temporary-close");
    click(&mut visual, "temporary-keep");
    click(&mut visual, "temporary-close");
    click(&mut visual, "temporary-discard");
    visual.simulate_keystrokes(OPEN);
    visual.run_until_parked();
    click(&mut visual, "temporary-send");
    assert!(ports.captured.lock().is_empty());
    send(&mut visual, "New");
    assert_eq!(ports.captured.lock()[0].messages[0].content, "New");
    assert!(view.read_with(cx, |main, _| main.tab.id.is_none()));
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn temporary_chat_cancels_on_sign_out_and_does_not_resume_after_reconnect(cx: &mut TestAppContext) {
    let ports = connected();
    let sender = queue(&ports);
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(OPEN);
    send(&mut visual, "Original account");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.run_account_action(super::super::AccountAction::Disconnect, window, cx);
            });
        })
        .unwrap();
    visual.run_until_parked();
    assert!(sender.is_closed());
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.run_account_action(super::super::AccountAction::Connect, window, cx);
            });
        })
        .unwrap();
    visual.run_until_parked();
    send(&mut visual, "Never send");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
}

#[gpui_kit::test]
fn signed_out_chat_blocks_submission_and_esc_closes_an_empty_session(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(OPEN);
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.temporary.is_some()));
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.temporary.is_none()));
    visual.simulate_keystrokes(OPEN);
    send(&mut visual, "Do not send");
    assert!(ports.captured.lock().is_empty());
}

fn complete_side_reply(sender: &Sender, content: &str, visual: &VisualTestContext) {
    sender
        .unbounded_send(Ok(GenerationEvent::TextDelta(content.into())))
        .unwrap();
    sender
        .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))))
        .unwrap();
    visual.run_until_parked();
}

#[gpui_kit::test]
fn side_chat_sends_only_reviewed_text_and_returns_a_quote_once(cx: &mut TestAppContext) {
    let ports = connected();
    let first = queue(&ports);
    let second = queue(&ports);
    let mut thread = page(12);
    thread.conversation.mode = ConversationMode::Agent;
    thread.conversation.workspace_root = Some(std::env::temp_dir());
    thread.page.messages = vec![
        stored_message(&thread, 1, MessageRole::User, "Unrelated work"),
        stored_message(&thread, 2, MessageRole::Assistant, "Answer\nwith context"),
    ];
    let (window, view) = load_page(cx, ports.clone(), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Unsent main draft");
    visual.run_until_parked();
    click(&mut visual, "ask-side-2");
    assert!(visual.debug_bounds("side-passage").is_some());
    visual.simulate_keystrokes(SEND);
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    send(&mut visual, "Explain");
    assert!(visual.debug_bounds("quote-body").is_some());
    assert!(visual.debug_bounds("side-bring-back-0").is_none());
    complete_side_reply(&first, "Short reply", &visual);
    send(&mut visual, "Elaborate");
    complete_side_reply(&second, "Another reply", &visual);
    let captured = ports.captured.lock().clone();
    assert_eq!(captured.len(), 2);
    assert_eq!(captured[0].messages.len(), 1);
    assert_eq!(
        captured[1]
            .messages
            .iter()
            .map(|m| m.content.as_str())
            .collect::<Vec<_>>(),
        [
            "> Answer\n> with context\n\nExplain",
            "Short reply",
            "Elaborate"
        ]
    );
    for request in &captured {
        assert!(request.instructions.is_none());
        assert!(
            request
                .messages
                .iter()
                .all(|message| message.command_id.is_none() && message.attachments.is_empty())
        );
    }
    click(&mut visual, "side-bring-back-0");
    click(&mut visual, "side-bring-back-0");
    click(&mut visual, "temporary-close");
    click(&mut visual, "temporary-discard");
    view.read_with(cx, |main, cx| {
        assert!(main.temporary.is_none());
        assert_eq!(main.tab.id, Some(ConversationId(12)));
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Unsent main draft\n\n> Short reply\n\n"
        );
        assert!(main.tab.composer.read(cx).workspace_root().is_some());
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn stopped_side_chat_retries_with_source_and_never_inserts_into_a_replaced_tab(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    let first = queue(&ports);
    let second = queue(&ports);
    let mut thread = page(23);
    thread
        .page
        .messages
        .push(stored_message(&thread, 2, MessageRole::Assistant, "Quoted"));
    let (window, view) = load_page(cx, ports.clone(), thread);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "ask-side-2");
    send(&mut visual, "Stopped");
    first
        .unbounded_send(Ok(GenerationEvent::TextDelta("Incomplete".into())))
        .unwrap();
    visual.run_until_parked();
    click(&mut visual, "temporary-stop");
    assert!(visual.debug_bounds("side-bring-back-0").is_none());
    send(&mut visual, "Again");
    complete_side_reply(&second, "Answer", &visual);
    assert_eq!(
        ports.captured.lock()[1].messages[0].content,
        "> Quoted\n\nAgain"
    );
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| main.new_tab(false, window, cx));
        })
        .unwrap();
    visual.run_until_parked();
    click(&mut visual, "side-bring-back-1");
    assert!(!view.read_with(cx, |main, cx| main.tab.composer.read(cx).has_draft(cx)));
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn long_quotes_expand_in_place_and_collapse_again(cx: &mut TestAppContext) {
    let mut page = page(7);
    page.page.messages.push(stored_message(
        &page,
        18,
        MessageRole::User,
        "> **First** paragraph\n>\n> ### Steps\n>\n> - Do this\n> - Then this\n\nElaborate",
    ));
    let (window, _) = load_page(cx, connected(), page);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let preview = visual.debug_bounds("quote-preview").unwrap();
    click(&mut visual, "toggle-quote");
    let full = visual.debug_bounds("quote-body").unwrap();
    assert!(full.size.height > preview.size.height);
    click(&mut visual, "toggle-quote");
    assert_eq!(
        visual.debug_bounds("quote-preview").unwrap().size,
        preview.size
    );
}

#[gpui_kit::test]
fn native_close_asks_before_discarding_a_temporary_draft(cx: &mut TestAppContext) {
    let ports = connected();
    let (window, view) = setup(cx, ports.clone());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_keystrokes(OPEN);
    visual.run_until_parked();
    visual.simulate_input("line one");
    visual.simulate_keystrokes("enter");
    visual.simulate_input("line two");
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |m, cx| {
                assert!(!m.request_close(w, cx));
            });
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("temporary-discard").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("temporary-input").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    click(&mut visual, "temporary-discard");
    assert!(visual.debug_bounds("temporary-chat").is_none());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
