use super::{reuse_prompt::click, *};
use gpui_kit::VisualTestContext;
use std::time::{Duration, Instant};

fn wait(cx: &mut TestAppContext, done: impl Fn(&mut TestAppContext) -> bool) {
    let start = Instant::now();
    while !done(cx) {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "agent did not reach the expected state"
        );
        std::thread::sleep(Duration::from_millis(12));
        cx.background_executor
            .advance_clock(Duration::from_millis(30));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn coding_agents_open_without_an_account_and_escape_returns_to_the_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_at(cx, ports.clone(), size(px(360.), px(700.)));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_input("Keep");
    visual.simulate_keystrokes("f1");
    visual.simulate_input("Coding agents");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_some());
    click(&mut visual, "agent-terminal");
    click(&mut visual, "agent-custom");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_none());
    visual.simulate_input(" this");
    assert_eq!(
        view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx)),
        "Keep this"
    );
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn coding_agent_waits_for_send_and_keeps_an_approval_while_folded(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_at(cx, ports.clone(), size(px(1200.), px(800.)));
    cx.run_until_parked();
    let folder = tempfile::tempdir().unwrap();
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |main, cx| {
                main.review_test_agent(folder.path(), false, w, cx)
            })
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "agent-confirm");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.coding_agents.rows().any(|s| s.status == "Ready")
        })
    });
    assert_eq!(
        view.read_with(cx, |main, cx| main.test_agent_draft(cx))
            .as_deref(),
        Some("Review the new health endpoint.")
    );
    assert_eq!(view.read_with(cx, |main, _| main.test_agent_output()), None);
    click(&mut visual, "agent-send");
    wait(cx, |cx| view.read_with(cx, |main, _| main.has_attention()));
    click(&mut visual, "agents-hide");
    assert!(visual.debug_bounds("agent-restore").is_some());
    visual.simulate_keystrokes("f8");
    visual.run_until_parked();
    click(&mut visual, "agent-decline");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.test_agent_output().as_deref() == Some("Skipped the test.")
        })
    });
    assert!(!view.read_with(cx, |main, _| main.has_attention()));
    click(&mut visual, "agent-handoff");
    assert!(visual.debug_bounds("agent-folder").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn terminal_routes_text_to_the_pty_without_inserting_a_handoff(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_at(cx, ports, size(px(920.), px(700.)));
    cx.run_until_parked();
    let folder = tempfile::tempdir().unwrap();
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |main, cx| {
                main.review_test_agent(folder.path(), true, w, cx)
            })
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "agent-confirm");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.test_agent_output()
                .is_some_and(|s| s.contains("Ready"))
        })
    });
    visual.simulate_keystrokes("h i enter");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.test_agent_output()
                .is_some_and(|s| s.contains("Received hi") && !s.contains("health endpoint"))
        })
    });
    click(&mut visual, "agent-end");
    click(&mut visual, "agent-end-now");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.coding_agents.rows().any(|s| s.status == "Ended")
        })
    });
}
