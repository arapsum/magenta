use super::*;
use gpui_kit::{Modifiers, VisualTestContext};

#[cfg(target_os = "macos")]
const FIND: &str = "cmd-f";
#[cfg(not(target_os = "macos"))]
const FIND: &str = "ctrl-f";

const THREAD: ConversationId = ConversationId(7);

fn match_page(message: u64, has_older: bool, has_newer: bool) -> ConversationPage {
    let mut loaded = page(THREAD.0);
    let sequence = MessageSequence(message.cast_signed());
    loaded.conversation.mode = ConversationMode::Agent;
    loaded.conversation.workspace_root = Some("/example/project".into());
    loaded.page.has_older = has_older;
    loaded.page.has_newer = has_newer;
    loaded.page.older_cursor = Some(sequence);
    loaded.page.newer_cursor = Some(sequence);
    loaded.page.messages.push(StoredMessage {
        message: Message {
            id: MessageId(message),
            conversation_id: THREAD,
            role: MessageRole::User,
            command_id: None,
            content: format!("Find the needle in message {message}."),
            status: MessageStatus::Complete,
            attachments: Vec::new(),
            generation_outcome: None,
            failure: None,
            assistant_trace: AssistantTrace::default(),
        },
        sequence,
        created_at: Timestamp(0),
        generation: loaded.conversation.generation.clone(),
        omitted_context_messages: 0,
    });
    loaded
}

fn queue_page(ports: &TestPorts, loaded: ConversationPage) {
    ports.loads.lock().push_back(Box::pin(async { Ok(loaded) }));
}

fn stored_hits() -> Vec<ConversationMatch> {
    [3, 200]
        .into_iter()
        .map(|id| ConversationMatch {
            message_id: MessageId(id),
            message_sequence: MessageSequence(id.cast_signed()),
            snippet: format!("Find the needle in message {id}."),
            snippet_highlights: std::iter::once(9..15).collect(),
        })
        .collect()
}

fn open_thread(cx: &mut TestAppContext, ports: Arc<TestPorts>, width: f32) -> TestWindow {
    ports
        .summaries
        .lock()
        .push(summary(THREAD.0, "Development"));
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_with_projects_at(cx, ports, size(px(width), px(780.)));
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| main.navigate(Some(THREAD), window, cx));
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
fn thread_find_shortcut_pages_through_hits_without_resetting_the_draft_or_editor(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    *ports.thread_matches.lock() = stored_hits();
    for (id, has_older, has_newer) in [
        (201, true, false),
        (3, false, true),
        (200, true, false),
        (3, false, true),
    ] {
        let mut loaded = match_page(id, has_older, has_newer);
        if id == 200 {
            loaded.page.messages[0].message.role = MessageRole::Assistant;
        }
        queue_page(&ports, loaded);
    }
    let (window, view) = open_thread(cx, ports.clone(), 1480.);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.show_workspace_change(
                    THREAD,
                    AgentWorkspaceChange {
                        call_id: "sample-change".into(),
                        path: "src/main.rs".into(),
                        kind: WorkspaceChangeKind::Modify,
                        content: "fn main() {}".into(),
                        diff: "@@ -1 +1 @@\n-fn old() {}\n+fn main() {}".into(),
                        state: WorkspaceChangeState::Staged,
                        error: None,
                    },
                    window,
                    cx,
                );
                main.tab.composer.update(cx, |composer, cx| {
                    composer.prepare_continuation("Keep this draft", window, cx);
                });
            });
        })
        .unwrap();
    let tab = view.read_with(cx, |main, _| main.tab.key());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_keystrokes(FIND);
    visual.run_until_parked();
    assert!(visual.debug_bounds("thread-find-status").is_some());
    visual.simulate_input("needle");
    visual.run_until_parked();
    assert_eq!(*ports.thread_searches.lock(), [(THREAD, "needle".into())]);
    assert_eq!(
        view.read_with(cx, |main, _| main.thread_find.current_hit()),
        Some(MessageId(3))
    );
    assert!(visual.debug_bounds("thread-find-current-message").is_some());
    assert!(visual.debug_bounds("thread-find-You").is_some());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, _| main.thread_find.current_hit()),
        Some(MessageId(200))
    );
    assert!(visual.debug_bounds("thread-find-Magenta").is_some());
    visual.simulate_keystrokes("shift-enter");
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, _| main.thread_find.current_hit()),
        Some(MessageId(3))
    );
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("thread-find-current-message").is_none());
    assert!(visual.debug_bounds("thread-find-status").is_none());
    assert_eq!(
        *ports.around_loads.lock(),
        [
            (THREAD, MessageSequence(3)),
            (THREAD, MessageSequence(200)),
            (THREAD, MessageSequence(3)),
        ]
    );
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.key(), tab);
        assert!(main.tab.workbench_open);
        assert_eq!(
            main.tab.workbench.as_ref().unwrap().read(app).tab_count(),
            1
        );
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep this draft"
        );
    });
    let workbench = visual.debug_bounds("agent-workbench").unwrap();
    let editor = gpui_kit::point(workbench.right() - px(90.), workbench.center().y);
    visual.simulate_click(editor, Modifiers::default());
    visual.simulate_keystrokes(FIND);
    visual.run_until_parked();
    assert!(visual.debug_bounds("thread-find-status").is_none());
}

#[gpui_kit::test]
fn switching_tabs_discards_a_pending_find_page(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    queue_page(&ports, match_page(201, true, false));
    *ports.thread_matches.lock() = stored_hits();
    let (release, pending) = futures_channel::oneshot::channel();
    ports.loads.lock().push_back(Box::pin(async move {
        pending.await.unwrap();
        Ok(match_page(3, false, true))
    }));
    let (window, view) = open_thread(cx, ports.clone(), 1000.);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(FIND);
    visual.simulate_input("needle");
    visual.run_until_parked();
    assert_eq!(*ports.around_loads.lock(), [(THREAD, MessageSequence(3))]);
    click(&mut visual, "new-conversation-tab");
    _ = release.send(());
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert!(main.tab.id.is_none());
        assert!(main.thread_find.conversation.is_none());
    });
    assert!(visual.debug_bounds("thread-find-current-message").is_none());
}

#[gpui_kit::test]
fn archive_filter_and_restore_keep_the_open_thread_and_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    queue_page(&ports, match_page(201, false, false));
    let (window, view) = open_thread(cx, ports.clone(), 1000.);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.composer.update(cx, |composer, cx| {
                    composer.prepare_continuation("Keep this draft", window, cx);
                });
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "conversation-tab-menu");
    visual.simulate_keystrokes("down down down down enter");
    visual.run_until_parked();
    assert!(ports.summaries.lock().is_empty());
    assert_eq!(ports.archived.lock()[0].id, THREAD);
    assert!(visual.debug_bounds("sidebar-conversation-7").is_none());
    view.read_with(cx, |main, app| {
        assert!(!main.tab.composer.read(app).submission_is_ready());
        assert_eq!(main.tab.id, Some(THREAD));
        assert_eq!(
            main.tab.conversation.read(app).snapshot().unwrap().messages[0].id,
            MessageId(201)
        );
        assert_eq!(main.sidebar.read(app).matching_conversations(""), vec![]);
    });
    click(&mut visual, "archived-conversations-filter");
    assert!(visual.debug_bounds("sidebar-conversation-7").is_some());
    click(&mut visual, "restore-conversation");
    assert!(visual.debug_bounds("sidebar-conversation-7").is_none());
    click(&mut visual, "active-conversations-filter");
    assert!(visual.debug_bounds("sidebar-conversation-7").is_some());
    assert!(ports.archived.lock().is_empty());
    assert_eq!(ports.summaries.lock()[0].id, THREAD);
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep this draft"
        );
        assert!(main.tab.composer.read(app).submission_is_ready());
    });
}

#[derive(Clone, Copy)]
enum Jump {
    Prompt,
    Heading,
    Latest,
}

#[gpui_kit::test]
fn prompt_jump_discards_a_pending_find_page(cx: &mut TestAppContext) {
    discard_pending_find_page(cx, Jump::Prompt);
}

#[gpui_kit::test]
fn heading_jump_discards_a_pending_find_page(cx: &mut TestAppContext) {
    discard_pending_find_page(cx, Jump::Heading);
}

#[gpui_kit::test]
fn latest_jump_discards_a_pending_find_page(cx: &mut TestAppContext) {
    discard_pending_find_page(cx, Jump::Latest);
}

fn discard_pending_find_page(cx: &mut TestAppContext, jump: Jump) {
    use gpui_kit::test::TestWindowExt as _;
    let ports = Arc::new(TestPorts::default());
    let mut loaded = match_page(201, true, false);
    let answer = super::reuse_prompt::stored_message(
        &loaded,
        202,
        MessageRole::Assistant,
        &format!(
            "## Overview\n\n{}",
            "A long paragraph for navigation.\n\n".repeat(30)
        ),
    );
    loaded.page.messages.push(answer);
    queue_page(&ports, loaded);
    *ports.thread_matches.lock() = stored_hits();
    let (release, pending) = futures_channel::oneshot::channel();
    ports.loads.lock().push_back(Box::pin(async move {
        pending.await.unwrap();
        Ok(match_page(3, false, true))
    }));
    let (window, view) = open_thread(cx, ports.clone(), 1000.);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(1100.), px(900.)));
    visual.run_until_parked();
    visual.simulate_input("Keep");
    if matches!(jump, Jump::Latest) {
        visual.update(|w, cx| {
            w.hover("prompt-rail", cx);
            w.render_frame(cx);
        });
        visual.run_until_parked();
        click(&mut visual, "prompt-mark-201");
    }
    visual.simulate_keystrokes(FIND);
    visual.simulate_input("needle");
    visual.run_until_parked();
    assert_eq!(*ports.around_loads.lock(), [(THREAD, MessageSequence(3))]);
    match jump {
        Jump::Prompt => {
            visual.update(|w, cx| {
                w.hover("prompt-rail", cx);
                w.render_frame(cx);
            });
            visual.run_until_parked();
            click(&mut visual, "prompt-mark-201");
        }
        Jump::Latest => click(&mut visual, "jump-to-latest-message"),
        Jump::Heading => {
            // Find shortens the viewport. Bring the reply footer back
            // into view before opening the real heading menu.
            visual.simulate_event(gpui_kit::ScrollEvent {
                position: gpui_kit::point(px(640.), px(360.)),
                delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-1600.))),
                ..Default::default()
            });
            visual.run_until_parked();
            click(&mut visual, "reply-actions-202");
            visual.simulate_keystrokes("down down right down enter");
            visual.run_until_parked();
        }
    }
    _ = release.send(());
    visual.run_until_parked();
    assert!(visual.debug_bounds("thread-find-current-message").is_none());
    match jump {
        Jump::Prompt => assert!(visual.debug_bounds("current-question-201").is_some()),
        Jump::Latest => assert!(visual.debug_bounds("jump-to-latest-message").is_none()),
        Jump::Heading => {
            let top = visual.debug_bounds("reply-heading-0").unwrap().top();
            assert!((px(52.)..px(200.)).contains(&top), "{top:?}");
        }
    }
    visual.simulate_input(" this");
    view.read_with(cx, |main, app| {
        assert!(main.thread_find.conversation.is_none());
        assert_eq!(main.tab.composer.read(app).prompt_text(app), "Keep this");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
