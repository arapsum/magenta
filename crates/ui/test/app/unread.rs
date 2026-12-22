use super::super::runs::RunIndicator;
use super::*;

const UNREAD: &str = if cfg!(target_os = "macos") {
    "cmd-shift-u"
} else {
    "ctrl-shift-u"
};

fn streaming(
    main: &mut MainView,
    id: u64,
    window: &mut gpui_kit::Window,
    cx: &mut gpui_kit::Context<'_, MainView>,
) -> MessageId {
    main.navigate(None, window, cx);
    let thread = page(id);
    main.tab.id = Some(thread.conversation.id);
    let mut message =
        reuse_prompt::stored_message(&thread, id * 10, MessageRole::Assistant, "Background reply")
            .message;
    message.status = MessageStatus::Streaming;
    let message_id = message.id;
    main.response_runs
        .insert_terminal(message, thread.conversation);
    main.response_runs
        .runs
        .get_mut(&message_id)
        .unwrap()
        .streaming = true;
    main.sync_run(message_id, cx);
    message_id
}

#[gpui_kit::test]
fn unread_jumps_follow_completion_order_and_leave_user_stops_alone(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let first = streaming(main, 1, window, cx);
                let second = streaming(main, 2, window, cx);
                let third = streaming(main, 3, window, cx);
                let fourth = streaming(main, 4, window, cx);
                assert!(!main.idle_tab(main.tab_for_conversation(ConversationId(1)).unwrap(), cx));
                let outcome = GenerationOutcome::new(FinishReason::Stop, None);
                main.complete_response_run(fourth, outcome.clone(), window, cx);
                main.stop_run(third, window, cx);
                assert_eq!(main.response_runs.latest_unread(), None);
                main.complete_response_run(first, outcome, window, cx);
                main.fail_response_run(
                    second,
                    &ProviderError::with_kind(
                        ProviderId::new("openai"),
                        ProviderErrorKind::ServiceUnavailable,
                        std::io::Error::other("server unavailable"),
                    ),
                    window,
                    cx,
                );
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert_eq!(ports.saves.lock().len(), 4);
    view.read_with(cx, |main, app| {
        assert!(main.response_runs.runs.is_empty());
        for id in [1, 2] {
            assert!(!main.idle_tab(main.tab_for_conversation(ConversationId(id)).unwrap(), app));
        }
        assert_eq!(
            main.response_runs.indicator(ConversationId(1)),
            Some(RunIndicator::NewReply)
        );
        assert_eq!(
            main.response_runs.indicator(ConversationId(2)),
            Some(RunIndicator::FailedReply)
        );
        assert_eq!(main.tab.id, Some(ConversationId(4)));
    });
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    for id in [2, 1, 1] {
        visual.simulate_keystrokes(UNREAD);
        visual.run_until_parked();
        view.read_with(cx, |main, _| {
            assert_eq!(main.tab.id, Some(ConversationId(id)));
            assert_eq!(main.response_runs.indicator(ConversationId(id)), None);
        });
    }
    assert_eq!(
        view.read_with(cx, |main, _| main.response_runs.latest_unread()),
        None
    );
}

#[gpui_kit::test]
fn opening_a_reply_clears_its_badge_but_keeps_save_recovery_visible(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.fail_save.store(true, Ordering::SeqCst);
    let (window, view) = setup(cx, ports);
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let message = streaming(main, 1, window, cx);
                main.navigate(None, window, cx);
                main.complete_response_run(
                    message,
                    GenerationOutcome::new(FinishReason::Stop, None),
                    window,
                    cx,
                );
            });
        })
        .unwrap();
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(UNREAD);
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab.id, Some(ConversationId(1)));
        assert_eq!(main.response_runs.latest_unread(), None);
        assert_eq!(
            main.response_runs.indicator(ConversationId(1)),
            Some(RunIndicator::Unsaved)
        );
    });
}

#[gpui_kit::test]
fn unread_survives_closing_a_running_tab_and_a_failed_reopen(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let message = streaming(main, 9, window, cx);
                main.close_tab(main.tab.key(), true, window, cx);
                main.complete_response_run(
                    message,
                    GenerationOutcome::new(FinishReason::Stop, None),
                    window,
                    cx,
                );
            });
        })
        .unwrap();
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(UNREAD);
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab.id, None);
        assert_eq!(main.response_runs.latest_unread(), Some(ConversationId(9)));
    });
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(9)) }));
    visual.simulate_keystrokes(UNREAD);
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab.id, Some(ConversationId(9)));
        assert_eq!(main.response_runs.latest_unread(), None);
    });
}
