use super::{reuse_prompt::click, *};
use gpui_kit::VisualTestContext;

#[gpui_kit::test]
fn workspace_agent_launcher_is_inline_and_returns_to_chat(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_at(cx, ports.clone(), size(px(1220.), px(760.)));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "sidebar-agents");
    let panel = visual.debug_bounds("coding-agents").unwrap();
    assert!(panel.origin.x >= px(248.));
    assert!(panel.size.height > px(670.));
    assert!(view.read_with(cx, |main, _| !main.has_dialog()));
    let tab = view.read_with(cx, |main, _| main.tab.key());
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-w"
    } else {
        "ctrl-w"
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_none());
    assert_eq!(view.read_with(cx, |main, _| main.tab.key()), tab);
    click(&mut visual, "sidebar-agents");
    click(&mut visual, "sidebar-new-chat");
    assert!(visual.debug_bounds("coding-agents").is_none());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[cfg(unix)]
#[gpui_kit::test]
fn switching_terminal_presentations_keeps_one_process_and_never_auto_sends(
    cx: &mut TestAppContext,
) {
    use std::time::{Duration, Instant};
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_at(cx, ports.clone(), size(px(1200.), px(780.)));
    let folder = tempfile::tempdir().unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    cx.executor().allow_parking();
    visual.update(|w, cx| {
        view.update(cx, |main, cx| {
            main.review_test_agent(folder.path(), true, w, cx)
        })
    });
    visual.run_until_parked();
    click(&mut visual, "agent-confirm");
    let wait_for = |cx: &mut TestAppContext, text: &str| {
        let start = Instant::now();
        while !view.read_with(cx, |main, _| {
            main.test_agent_output().is_some_and(|s| s.contains(text))
        }) {
            assert!(start.elapsed() < Duration::from_secs(10), "missing {text}");
            std::thread::sleep(Duration::from_millis(12));
            cx.background_executor
                .advance_clock(Duration::from_millis(24));
            cx.run_until_parked();
        }
    };
    wait_for(cx, "Ready");
    visual.simulate_keystrokes("alt-g");
    visual.run_until_parked();
    assert!(visual.debug_bounds("terminal-chat").is_some());
    let draft = view.read_with(cx, MainView::test_agent_draft).unwrap();
    assert!(draft.contains("health endpoint"));
    visual.simulate_keystrokes("alt-g");
    visual.run_until_parked();
    assert!(visual.debug_bounds("terminal-chat").is_none());
    click(&mut visual, "agent-show-chat");
    click(&mut visual, "agents-hide");
    click(&mut visual, "sidebar-agent-1");
    assert!(visual.debug_bounds("terminal-chat").is_some());
    assert!(view.read_with(cx, |main, _| {
        !main
            .test_agent_output()
            .unwrap()
            .contains("health endpoint")
    }));
    click(&mut visual, "agent-send");
    wait_for(cx, &format!("Received {draft}"));
    click(&mut visual, "agent-show-terminal");
    assert_eq!(
        view.read_with(cx, |main, _| main.coding_agents.rows().count()),
        1
    );
    assert!(view.read_with(cx, |main, _| {
        main.test_agent_output().unwrap().contains("Received")
    }));
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    click(&mut visual, "agent-end");
    click(&mut visual, "agent-end-now");
}
