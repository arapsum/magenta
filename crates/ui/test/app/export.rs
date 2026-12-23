use super::*;
use gpui_kit::{Modifiers, VisualTestContext};

#[cfg(target_os = "macos")]
const EXPORT: &str = "cmd-shift-s";
#[cfg(not(target_os = "macos"))]
const EXPORT: &str = "ctrl-shift-s";

fn fixture(cx: &mut TestAppContext) -> TestWindow {
    let ports = Arc::new(TestPorts::default());
    ports
        .summaries
        .lock()
        .extend([summary(7, "Release plan"), summary(8, "Unavailable")]);
    ports.transcripts.lock().insert(
        ConversationId(7),
        ConversationTranscript {
            title: "Release plan".into(),
            messages: vec![
                TranscriptMessage {
                    role: MessageRole::User,
                    status: MessageStatus::Complete,
                    content: "From an older page".into(),
                    image_count: 2,
                },
                TranscriptMessage {
                    role: MessageRole::Assistant,
                    status: MessageStatus::Stopped,
                    content: "Latest text".into(),
                    image_count: 0,
                },
            ],
        },
    );
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(7)) }));
    let (window, view) = setup_at(cx, ports, size(px(420.), px(650.)));
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            window.activate_window();
            view.update(cx, |main, cx| {
                main.navigate(Some(ConversationId(7)), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    (window, view)
}

fn click(visual: &mut VisualTestContext, id: &'static str) {
    let bounds = visual
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("missing {id}"));
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn copying_and_saving_use_the_same_durable_snapshot_and_leave_the_draft_alone(
    cx: &mut TestAppContext,
) {
    let (window, view) = fixture(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Unsent draft");
    visual.simulate_keystrokes(EXPORT);
    visual.run_until_parked();
    let bounds = visual.debug_bounds("export-dialog").unwrap();
    assert!(bounds.left() >= px(0.) && bounds.right() <= px(420.));
    click(&mut visual, "copy-export");
    visual.run_until_parked();
    let copied = cx.read_from_clipboard().unwrap().text().unwrap();
    assert!(copied.starts_with("# Release plan"));
    assert!(copied.contains("From an older page"));
    assert!(copied.contains("2 images omitted"));
    assert!(copied.contains("Magenta (stopped)"));
    assert!(!copied.contains("Unsent draft"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("transcript.md");
    visual.simulate_keystrokes(EXPORT);
    visual.run_until_parked();
    click(&mut visual, "save-export");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    visual.run_until_parked();
    assert_eq!(std::fs::read_to_string(path).unwrap(), copied);
    view.read_with(cx, |main, cx| {
        assert!(main.export.is_none());
        assert!(main.tab.composer.read(cx).has_draft(cx));
        assert_eq!(main.open_tabs().count(), 1);
    });
}

#[gpui_kit::test]
fn canceling_or_colliding_keeps_the_dialog_available_for_a_json_retry(cx: &mut TestAppContext) {
    let (window, _) = fixture(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("existing.json");
    std::fs::write(&path, "original").unwrap();
    visual.simulate_keystrokes(EXPORT);
    visual.run_until_parked();
    assert!(
        visual
            .debug_bounds("export-name-magenta-chat-7.md")
            .is_some()
    );
    visual.simulate_keystrokes("right");
    visual.run_until_parked();
    assert!(
        visual
            .debug_bounds("export-name-magenta-chat-7.json")
            .is_some()
    );
    click(&mut visual, "save-export");
    assert!(cx.did_prompt_for_new_path());
    cx.simulate_new_path_selection(|_| None);
    visual.run_until_parked();
    assert!(visual.debug_bounds("export-dialog").is_some());
    assert!(visual.debug_bounds("export-error").is_none());
    click(&mut visual, "save-export");
    cx.simulate_new_path_selection(|_| Some(path.clone()));
    visual.run_until_parked();
    assert!(visual.debug_bounds("export-error").is_some());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "original");
    let new_path = dir.path().join("chat.json");
    click(&mut visual, "save-export");
    cx.simulate_new_path_selection(|_| Some(new_path.clone()));
    visual.run_until_parked();
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(new_path).unwrap()).unwrap();
    assert_eq!(doc["version"], 1);
    assert_eq!(doc["messages"][0]["image_count"], 2);
    assert_eq!(doc["messages"][1]["content"], "Latest text");
}

#[gpui_kit::test]
fn a_sidebar_export_stays_with_its_source_and_a_failed_read_preserves_the_clipboard(
    cx: &mut TestAppContext,
) {
    let (window, view) = fixture(cx);
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("unchanged".into()));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let sidebar = view.read_with(cx, |main, _| main.sidebar.clone());
    sidebar.update(cx, |_, cx| {
        cx.emit(super::super::SidebarEvent::ExportConversation(
            ConversationId(8),
        ));
    });
    visual.run_until_parked();
    click(&mut visual, "export-json");
    click(&mut visual, "copy-export");
    visual.run_until_parked();
    assert!(visual.debug_bounds("export-error").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert_eq!(
        cx.read_from_clipboard().unwrap().text().unwrap(),
        "unchanged"
    );
    view.read_with(cx, |main, _| {
        assert!(main.export.is_none());
        assert_eq!(main.tab.id, Some(ConversationId(7)));
    });
}

#[gpui_kit::test]
fn keyboard_export_from_the_tab_menu_can_change_format_and_return_to_the_chat(
    cx: &mut TestAppContext,
) {
    let (window, view) = fixture(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "conversation-tab-menu");
    visual.simulate_keystrokes("down down enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("export-dialog").is_some());
    visual.simulate_keystrokes("right tab tab");
    // The native button activates on release.
    let keystroke = gpui_kit::Keystroke::parse("enter").unwrap();
    visual.simulate_event(gpui_kit::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    visual.simulate_event(gpui_kit::KeyUpEvent { keystroke });
    assert!(!cx.did_prompt_for_new_path());
    assert!(visual.debug_bounds("export-error").is_none());
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.export.is_none()));
    let text = cx.read_from_clipboard().unwrap().text().unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["title"], "Release plan");
    visual.simulate_keystrokes(EXPORT);
    visual.simulate_keystrokes("tab escape");
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.export.is_none()));
}

#[gpui_kit::test]
fn an_inactive_window_keeps_the_clipboard_and_can_retry_when_focused(cx: &mut TestAppContext) {
    let (window, _) = fixture(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("another app".into()));
    visual.simulate_keystrokes(EXPORT);
    visual.deactivate_window();
    click(&mut visual, "copy-export");
    assert!(visual.debug_bounds("export-error").is_some());
    assert_eq!(
        cx.read_from_clipboard().unwrap().text().unwrap(),
        "another app"
    );
    window
        .update(cx, |_, window, _| window.activate_window())
        .unwrap();
    visual.run_until_parked();
    click(&mut visual, "copy-export");
    assert!(
        cx.read_from_clipboard()
            .unwrap()
            .text()
            .unwrap()
            .starts_with("# Release plan")
    );
}

#[gpui_kit::test]
fn a_live_or_unsaved_reply_only_blocks_its_own_export(cx: &mut TestAppContext) {
    use super::super::runs::RunSaveState;

    let (window, view) = fixture(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string("unchanged".into()));
    let message = Message {
        id: MessageId(88),
        conversation_id: ConversationId(8),
        role: MessageRole::Assistant,
        command_id: None,
        content: "Partial".into(),
        status: MessageStatus::Streaming,
        attachments: Vec::new(),
        generation_outcome: None,
        failure: None,
        assistant_trace: AssistantTrace::default(),
    };
    let id = message.id;
    let sidebar = view.update(cx, |main, _| {
        main.response_runs
            .insert_terminal(message, page(8).conversation);
        main.sidebar.clone()
    });
    for state in [
        RunSaveState::Pending,
        RunSaveState::Saving,
        RunSaveState::Failed,
    ] {
        view.update(cx, |main, _| {
            let run = main.response_runs.runs.get_mut(&id).unwrap();
            run.streaming = state == RunSaveState::Pending;
            run.save_state = state;
        });
        sidebar.update(cx, |_, cx| {
            cx.emit(super::super::SidebarEvent::ExportConversation(
                ConversationId(8),
            ));
        });
        visual.run_until_parked();
        assert!(view.read_with(cx, |main, _| main.export.is_none()));
    }
    assert_eq!(
        cx.read_from_clipboard().unwrap().text().unwrap(),
        "unchanged"
    );
    assert!(!cx.did_prompt_for_new_path());
    visual.simulate_keystrokes(EXPORT);
    click(&mut visual, "copy-export");
    assert!(
        cx.read_from_clipboard()
            .unwrap()
            .text()
            .unwrap()
            .starts_with("# Release plan")
    );
}

#[gpui_kit::test]
fn small_export_keeps_the_format_and_destination_controls_reachable(cx: &mut TestAppContext) {
    let (window, _) = fixture(cx);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(344.), px(360.)));
    visual.simulate_keystrokes(EXPORT);
    visual.run_until_parked();
    let popup = visual.debug_bounds("export-dialog").unwrap();
    assert!(popup.top() >= px(0.) && popup.bottom() <= px(360.));
    let save = visual.debug_bounds("save-export").unwrap();
    let copy = visual.debug_bounds("copy-export").unwrap();
    let json = visual.debug_bounds("export-json").unwrap();
    let privacy = visual.debug_bounds("export-privacy").unwrap();
    assert!(privacy.bottom() <= save.top());
    assert!(json.bottom() <= privacy.top());
    assert!(copy.right() <= save.left());
    assert!(save.right() <= popup.right());
    assert!(save.bottom() <= popup.bottom());
    click(&mut visual, "export-json");
    assert!(
        visual
            .debug_bounds("export-name-magenta-chat-7.json")
            .is_some()
    );
    visual.simulate_keystrokes("escape");
    assert!(!cx.did_prompt_for_new_path());
}
