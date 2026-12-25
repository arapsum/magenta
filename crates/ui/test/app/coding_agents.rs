use super::{reuse_prompt::click, *};
use gpui_kit::VisualTestContext;
use std::time::{Duration, Instant};

fn wait(cx: &mut TestAppContext, mut done: impl FnMut(&mut TestAppContext) -> bool) {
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
fn coding_agents_open_without_an_account(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_at(cx, ports.clone(), size(px(360.), px(700.)));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();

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
    assert!(!view.read_with(cx, |main, _| main.coding_agents.visible()));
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
    ports
        .checkout_changes
        .lock()
        .push(magenta_core::RepositoryChange {
            path: "src/main.rs".into(),
            original_path: None,
            unstaged: Some(magenta_core::RepositoryChangeKind::Modified),
            staged: None,
        });
    *ports.checkout_patch.lock() =
        "--- a/src/main.rs\n+++ b/src/main.rs\n@@ -1 +1 @@\n-old\n+new\n".into();
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(1200.), px(800.)));
    cx.run_until_parked();
    let folder = tempfile::tempdir().unwrap();
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |main, cx| {
                main.review_test_agent(folder.path(), false, w, cx);
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    cx.executor().allow_parking();
    click(&mut visual, "agent-confirm");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.coding_agents.rows().any(|s| s.status == "Ready")
        })
    });
    assert_eq!(
        view.read_with(cx, MainView::test_agent_draft).as_deref(),
        Some("Review the new health endpoint.")
    );
    assert_eq!(view.read_with(cx, |main, _| main.test_agent_output()), None);
    click(&mut visual, "agent-changes");
    wait(cx, |_| visual.debug_bounds("agent-Unstaged-0").is_some());
    click(&mut visual, "agent-Unstaged-0");
    wait(cx, |_| visual.debug_bounds("agent-diff").is_some());
    click(&mut visual, "agent-return");
    assert_eq!(view.read_with(cx, |main, _| main.test_agent_bookmarks()), 0);
    click(&mut visual, "agent-send");
    wait(cx, |cx| view.read_with(cx, |main, _| main.has_attention()));
    assert_eq!(view.read_with(cx, |main, _| main.test_agent_bookmarks()), 1);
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
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |main, cx| {
                assert!(!main.request_close(w, cx));
                assert!(main.coding_agents.closing());
            });
        })
        .unwrap();
    wait(cx, |cx| {
        !view.read_with(cx, |main, _| main.coding_agents.closing())
    });
    assert!(window.update(cx, |_, _, _| ()).is_err());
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
                main.review_test_agent(folder.path(), true, w, cx);
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    cx.executor().allow_parking();
    click(&mut visual, "agent-confirm");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.test_agent_output()
                .is_some_and(|s| s.contains("Ready"))
        })
    });
    visual.simulate_keystrokes("h i escape enter");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.test_agent_output().is_some_and(|s| {
                s.contains("Received hi<Escape>") && !s.contains("health endpoint")
            })
        })
    });
    visual.simulate_keystrokes("shift-escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_none());
    click(&mut visual, "agent-restore");
    click(&mut visual, "agent-end");
    click(&mut visual, "agent-end-now");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.coding_agents.rows().any(|s| s.status == "Ended")
        })
    });
}

#[gpui_kit::test]
fn folding_coding_agents_restores_the_chat_draft_and_cursor(cx: &mut TestAppContext) {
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
    ports.models.lock().push(model("test"));
    let (window, view) = setup_at(cx, ports, size(px(1000.), px(740.)));
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| main.focus_conversation_input(window, cx));
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_input("Keep");
    assert_eq!(
        view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx)),
        "Keep"
    );
    visual.simulate_keystrokes("f1");
    visual.simulate_input("Coding agents");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    visual.simulate_input(" this");
    assert_eq!(
        view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx)),
        "Keep this"
    );
}
