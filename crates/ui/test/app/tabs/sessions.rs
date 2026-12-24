use gpui_kit::{VisualTestContext, Window};

use super::*;
use crate::app::tabs::TabAction;

const PROMPT: &str = "/check service output\nThen report the result.";

fn load_chats(cx: &mut TestAppContext) -> (TestWindow, Arc<TestPorts>) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports.models.lock().push(model("model"));
    let (window, view) = setup_at(cx, ports.clone(), size(px(1100.), px(760.)));
    cx.run_until_parked();
    for id in [7, 8, 9] {
        ports
            .loads
            .lock()
            .push_back(Box::pin(async move { Ok(page(id)) }));
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.navigate(Some(ConversationId(id)), window, cx);
                });
            })
            .unwrap();
        cx.run_until_parked();
    }
    ((window, view), ports)
}

fn draft(main: &MainView, id: u64, cx: &gpui_kit::App) -> String {
    main.tab_for_conversation(ConversationId(id))
        .unwrap()
        .composer
        .read(cx)
        .prompt_text(cx)
}

fn seed_reply(ports: &TestPorts, id: u64) {
    let thread = page(id);
    let user = reuse_prompt::stored_message(&thread, id * 10, MessageRole::User, PROMPT);
    let assistant = reuse_prompt::stored_message(&thread, id * 10 + 1, MessageRole::Assistant, "");
    *ports.prepared_turn.lock() = Some(PreparedTurn {
        conversation: thread.conversation,
        user_message: user.message.clone(),
        assistant_message: assistant.message,
        context: vec![user.message],
        agent_run_id: None,
        user_sequence: user.sequence,
        assistant_sequence: assistant.sequence,
        context_report: ContextBudgetReport::default(),
    });
    ports
        .streams
        .lock()
        .push_back(Box::pin(futures_util::stream::pending()));
}

fn choose_tab(
    main: &mut MainView,
    id: u64,
    window: &mut Window,
    cx: &mut gpui_kit::Context<'_, MainView>,
) {
    let key = main.tab_for_conversation(ConversationId(id)).unwrap().key();
    main.select_tab(key, window, cx);
}

#[gpui_kit::test]
fn multi_chat_drafts_require_recipients_and_separate_sends(cx: &mut TestAppContext) {
    let ((window, view), ports) = load_chats(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("My existing draft");
    visual.dispatch_action(TabAction::MultiChatDrafts);
    visual.run_until_parked();
    reuse_prompt::click(&mut visual, "new-conversation-tab");
    assert_eq!(view.read_with(cx, |main, _| main.open_tabs().count()), 3);
    visual.simulate_input(PROMPT);
    reuse_prompt::click(&mut visual, "prepare-multi-chat-drafts");
    reuse_prompt::click(&mut visual, "multi-chat-recipient-2");
    reuse_prompt::click(&mut visual, "prepare-multi-chat-drafts");
    assert!(visual.debug_bounds("multi-chat-draft-input").is_some());
    view.read_with(cx, |main, app| {
        assert_eq!(draft(main, 7, app), "");
        assert_eq!(draft(main, 8, app), "");
        assert_eq!(draft(main, 9, app), "My existing draft");
    });
    reuse_prompt::click(&mut visual, "multi-chat-recipient-0");
    reuse_prompt::click(&mut visual, "multi-chat-recipient-1");
    reuse_prompt::click(&mut visual, "prepare-multi-chat-drafts");
    assert!(visual.debug_bounds("multi-chat-drafts-prepared").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert!(ports.saves.lock().is_empty());
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.id, Some(ConversationId(9)));
        assert_eq!(draft(main, 7, app), PROMPT);
        assert_eq!(draft(main, 8, app), PROMPT);
        assert_eq!(draft(main, 9, app), "My existing draft");
    });

    visual.simulate_keystrokes("escape");
    for (id, count) in [(7, 1), (8, 2)] {
        seed_reply(&ports, id);
        visual.update(|window, cx| view.update(cx, |main, cx| choose_tab(main, id, window, cx)));
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        assert_eq!(ports.requests.load(Ordering::SeqCst), count);
        assert_eq!(view.read_with(cx, |main, app| draft(main, id, app)), "");
        if id == 7 {
            assert_eq!(view.read_with(cx, |main, app| draft(main, 8, app)), PROMPT);
        }
    }
}

#[gpui_kit::test]
fn a_stale_multi_chat_recipient_leaves_every_draft_intact(cx: &mut TestAppContext) {
    let ((window, view), ports) = load_chats(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(TabAction::MultiChatDrafts);
    visual.run_until_parked();
    visual.simulate_input(PROMPT);
    reuse_prompt::click(&mut visual, "multi-chat-recipient-0");
    reuse_prompt::click(&mut visual, "multi-chat-recipient-1");
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.tab_for_conversation(ConversationId(8))
                .unwrap()
                .composer
                .update(cx, |composer, cx| {
                    composer.prepare_draft("Newer draft", window, cx);
                });
            cx.notify();
        });
    });
    reuse_prompt::click(&mut visual, "prepare-multi-chat-drafts");
    assert!(visual.debug_bounds("multi-chat-draft-input").is_some());
    assert!(visual.debug_bounds("multi-chat-drafts-prepared").is_none());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    view.read_with(cx, |main, app| {
        assert_eq!(draft(main, 7, app), "");
        assert_eq!(draft(main, 8, app), "Newer draft");
    });
    reuse_prompt::click(&mut visual, "prepare-multi-chat-drafts");
    assert!(visual.debug_bounds("multi-chat-drafts-prepared").is_some());
    view.read_with(cx, |main, app| {
        assert_eq!(draft(main, 7, app), PROMPT);
        assert_eq!(draft(main, 8, app), "Newer draft");
        assert_eq!(draft(main, 9, app), "");
    });
}

#[gpui_kit::test]
fn session_board_keeps_a_closed_tab_visible_as_its_background_reply_finishes(
    cx: &mut TestAppContext,
) {
    let ((window, view), ports) = load_chats(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    seed_reply(&ports, 9);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.tab.composer.update(cx, |composer, cx| {
                composer.prepare_draft(PROMPT, window, cx);
                composer.focus(window, cx);
            });
        });
    });
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    visual.simulate_keystrokes(CLOSE);
    visual.dispatch_action(TabAction::SessionBoard);
    visual.run_until_parked();
    assert!(visual.debug_bounds("session-group-InProgress").is_some());
    assert!(visual.debug_bounds("session-group-Unread").is_none());
    assert!(view.read_with(cx, |main, _| {
        main.tab_for_conversation(ConversationId(9)).is_none()
    }));

    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.complete_response_run(
                MessageId(91),
                GenerationOutcome::new(FinishReason::Stop, None),
                window,
                cx,
            );
        });
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("session-group-InProgress").is_none());
    assert!(visual.debug_bounds("session-group-Unread").is_some());
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(9)) }));
    reuse_prompt::click(&mut visual, "session-row-0");
    assert_eq!(
        view.read_with(cx, |main, _| main.tab.id),
        Some(ConversationId(9))
    );
    assert!(visual.debug_bounds("session-board").is_none());
    assert_eq!(
        view.read_with(cx, |main, _| main.response_runs.latest_unread()),
        None
    );
}
