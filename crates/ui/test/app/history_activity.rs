use super::*;
use gpui_kit::{Modifiers, VisualTestContext};
use magenta_core::activity::{ReplyActivity, ToolActivity};

fn click(visual: &mut VisualTestContext, id: &'static str) {
    let rect = visual
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("Missing {id}"));
    visual.simulate_click(rect.center(), Modifiers::default());
    visual.run_until_parked();
}

pub(super) fn seed_history(ports: &TestPorts) {
    let now = chrono::Local::now();
    for (days, count) in [7, 3, 11, 5, 8, 2, 6, 4].into_iter().enumerate() {
        let date = now - chrono::Duration::days(i64::try_from(days).unwrap());
        for n in 0..count {
            ports.reply_log.lock().push(ReplyActivity {
                created_at: Timestamp(date.timestamp_millis()),
                provider: ProviderId::new("openai"),
                model: ModelId::new(if n % 3 == 0 {
                    "gpt-6.2-sol"
                } else {
                    "gpt-6.3-astra"
                }),
                workspace_root: (n % 3 != 0).then(|| {
                    if n % 2 == 0 {
                        "/dev/storefront".into()
                    } else {
                        "/dev/payments".into()
                    }
                }),
                usage: (n % 3 != 0).then_some(TokenUsage {
                    input_tokens: 3438,
                    output_tokens: 824,
                }),
                status: if n == 6 {
                    MessageStatus::Failed
                } else {
                    MessageStatus::Complete
                },
            });
        }
    }
    for (index, (tool, title, status)) in [
        ("read_file", "Read app.rs", AssistantTraceStatus::Completed),
        (
            "create_file",
            "Create integration test",
            AssistantTraceStatus::Failed,
        ),
        (
            "list_files",
            "Inspect source tree",
            AssistantTraceStatus::Completed,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        ports.tool_log.lock().push(ToolActivity {
            conversation_id: ConversationId(3),
            message_id: MessageId(73),
            sequence: MessageSequence(43),
            conversation_title: "Checkout validation".into(),
            tool: tool.into(),
            title: title.into(),
            status,
            time: Timestamp(now.timestamp_millis() - i64::try_from(index).unwrap() * 60_000),
        });
    }
}

#[gpui_kit::test]
fn activity_opens_from_finder_and_jumps_to_filtered_tool_source(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    seed_history(&ports);
    ports
        .summaries
        .lock()
        .push(summary(3, "Checkout validation"));
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(3)) }));
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(OpenConversationFinder);
    visual.run_until_parked();
    click(&mut visual, "finder-activity");
    click(&mut visual, "activity-month");
    assert!(visual.debug_bounds("activity-report").is_some());
    click(&mut visual, "activity-tools");
    assert!(visual.debug_bounds("activity-tool-2").is_some());
    click(&mut visual, "activity-problems");
    assert!(visual.debug_bounds("activity-tool-1").is_none());
    visual.simulate_input("create");
    visual.run_until_parked();
    let filter = ports.tool_filters.lock().last().unwrap().clone();
    assert_eq!(filter.query, "create");
    assert!(filter.problems_only);
    click(&mut visual, "activity-tool-0");
    assert_eq!(
        *ports.around_loads.lock(),
        [(ConversationId(3), MessageSequence(43))]
    );
    assert!(view.read_with(cx, |main, _| main.activity.is_none()));
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn compact_history_has_an_escape_route_and_preserves_the_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_at(cx, ports, size(px(388.), px(602.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-t"
    } else {
        "ctrl-t"
    });
    visual.run_until_parked();
    visual.simulate_input("Keep my draft");
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep my draft"
        );
    });
    visual.simulate_keystrokes("f1");
    visual.simulate_input("activity insights");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    let panel = visual.debug_bounds("activity-panel").unwrap();
    for id in ["activity-tools", "activity-month", "activity-close"] {
        assert!(panel.contains(&visual.debug_bounds(id).unwrap().center()));
    }
    click(&mut visual, "activity-tools");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert!(main.activity.is_none());
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep my draft"
        );
    });
}

fn open_in_draft(visual: &mut VisualTestContext, action: &str) {
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-t"
    } else {
        "ctrl-t"
    });
    visual.run_until_parked();
    visual.simulate_input("Keep my draft");
    visual.run_until_parked();
    visual.simulate_keystrokes("f1");
    visual.simulate_input(action);
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("activity-panel").is_some());
}

pub(super) fn seed_reference(ports: &TestPorts) {
    let mut chat = summary(39, "Checkout design");
    chat.workspace_root = Some("/private/source".into());
    ports.summaries.lock().push(chat);
    ports.transcripts.lock().insert(
        ConversationId(39),
        ConversationTranscript {
            title: "Checkout design".into(),
            messages: vec![
                TranscriptMessage {
                    role: MessageRole::User,
                    status: MessageStatus::Complete,
                    content: "What should happen after a payment fails?".into(),
                    image_count: 1,
                },
                TranscriptMessage {
                    role: MessageRole::Assistant,
                    status: MessageStatus::Complete,
                    content: "Keep the **cart** intact and offer a retry.".into(),
                    image_count: 0,
                },
            ],
        },
    );
}

#[gpui_kit::test]
fn saved_chat_preview_returns_to_the_list_and_only_quotes_on_request(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    seed_reference(&ports);
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    open_in_draft(&mut visual, "Reference another chat");
    click(&mut visual, "reference-match-0");
    click(&mut visual, "reference-raw");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("reference-preview").is_none());
    assert!(visual.debug_bounds("reference-match-0").is_some());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    click(&mut visual, "reference-copy");
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep my draft"
        );
    });
    click(&mut visual, "reference-quote");
    view.read_with(cx, |main, app| {
        assert!(main.activity.is_none());
        let composer = main.tab.composer.read(app);
        let text = composer.prompt_text(app);
        assert!(
            text.starts_with("Keep my draft\n\n> From chat “Checkout design”"),
            "{text}"
        );
        assert!(text.contains("> Keep the **cart** intact"));
        assert!(!text.contains("/private/source"));
        assert_eq!(composer.workspace_root(), None);
        assert_eq!(main.tab.id, None);
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn a_changed_draft_destination_blocks_reference_insertion(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    seed_reference(&ports);
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    open_in_draft(&mut visual, "Reference another chat");
    click(&mut visual, "reference-match-0");
    // Simulate a pending navigation finishing after the preview was shown.
    view.update(cx, |main, _| main.tab.id = Some(ConversationId(91)));
    click(&mut visual, "reference-quote");
    view.read_with(cx, |main, app| {
        assert!(main.activity.is_some());
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep my draft"
        );
    });
    click(&mut visual, "activity-close");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

fn codex_line(text: &str) -> String {
    serde_json::json!({"type":"event_msg","payload":{"type":"agent_message","message":text}})
        .to_string()
}

#[gpui_kit::test]
fn external_session_pages_searches_and_quotes_only_the_visible_part(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("private-rollout.jsonl");
    let mut lines = (0..24)
        .map(|index| codex_line(&format!("Message {index}")))
        .collect::<Vec<_>>();
    lines.push(codex_line(&format!(
        "{}Needle in the final part",
        "λ".repeat(4096)
    )));
    std::fs::write(&path, lines.join("\n")).unwrap();
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_at(cx, ports.clone(), size(px(388.), px(602.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    open_in_draft(&mut visual, "Open external session");
    click(&mut visual, "session-choose");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec![path]));
    visual.run_until_parked();
    assert!(visual.debug_bounds("session-result-0").is_some());
    click(&mut visual, "session-next");
    click(&mut visual, "session-result-24");
    click(&mut visual, "session-next-part");
    click(&mut visual, "session-previous-part");
    click(&mut visual, "reference-back");
    visual.simulate_input("needle");
    visual.run_until_parked();
    assert!(visual.debug_bounds("session-result-0").is_none());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    click(&mut visual, "reference-quote");
    view.read_with(cx, |main, app| {
        let text = main.tab.composer.read(app).prompt_text(app);
        assert!(
            text.starts_with(
                "Keep my draft\n\n> From Codex · Assistant · message 25 · part 2 of 2"
            ),
            "{text}"
        );
        assert!(text.contains("Needle in the final part"));
        assert!(!text.contains('λ'));
        assert!(!text.contains("private-rollout"));
        assert!(main.activity.is_none());
        assert_eq!(main.tab.id, None);
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn cancelling_a_session_picker_or_switching_views_leaves_the_draft_alone(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    open_in_draft(&mut visual, "Open external session");
    click(&mut visual, "session-choose");
    cx.simulate_path_prompt_response(|_| None);
    visual.run_until_parked();
    click(&mut visual, "activity-chats");
    click(&mut visual, "activity-session");
    assert!(visual.debug_bounds("session-choose").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert!(main.activity.is_none());
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep my draft"
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
