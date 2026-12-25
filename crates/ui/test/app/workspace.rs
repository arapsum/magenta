use super::{reuse_prompt::click, *};
use gpui_kit::VisualTestContext;

#[test]
fn agent_state_and_view_icons_are_bundled() {
    use gpui_kit::{
        AssetSource as _,
        assets::{Assets, IconName},
    };
    for icon in [
        IconName::Bot,
        IconName::Terminal,
        IconName::Loader,
        IconName::CircleAlert,
        IconName::MessageSquare,
        IconName::Globe,
    ] {
        let path = icon.path();
        assert!(
            crate::UiIcons.load(&path).unwrap().is_some()
                || Assets.load(&path).is_ok_and(|icon| icon.is_some()),
            "missing {path}"
        );
    }
}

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
fn an_agent_decision_stays_reachable_behind_a_full_width_tool(cx: &mut TestAppContext) {
    use std::time::{Duration, Instant};

    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_at(cx, ports.clone(), size(px(1280.), px(800.)));
    let folder = tempfile::tempdir().unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    cx.executor().allow_parking();
    visual.update(|w, cx| {
        view.update(cx, |main, cx| {
            main.review_test_agent(folder.path(), false, w, cx);
        });
    });
    visual.run_until_parked();
    click(&mut visual, "agent-confirm");
    let wait_for = |cx: &mut TestAppContext, decision| {
        let start = Instant::now();
        while !view.read_with(cx, |main, _| {
            main.coding_agents.rows().any(|row| {
                if decision {
                    row.attention
                } else {
                    row.status == "Ready"
                }
            })
        }) {
            assert!(start.elapsed() < Duration::from_secs(12));
            std::thread::sleep(Duration::from_millis(12));
            cx.background_executor
                .advance_clock(Duration::from_millis(30));
            cx.run_until_parked();
        }
    };
    wait_for(cx, false);
    click(&mut visual, "agent-send");
    wait_for(cx, true);
    for width in [1280., 360.] {
        visual.simulate_resize(size(px(width), px(760.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            view.update(cx, |main, cx| main.open_notes(None, w, cx));
        });
        visual.run_until_parked();
        if width > 1000. {
            assert!(visual.debug_bounds("agent-restore").is_none());
            click(&mut visual, "dock-expand");
        }
        assert!(visual.debug_bounds("coding-agents").is_none());
        assert!(visual.debug_bounds("working-notes").is_some());
        assert!(visual.debug_bounds("agent-restore").is_some());
        click(&mut visual, "agent-restore");
        assert!(visual.debug_bounds("agent-decline").is_some());
        assert!(visual.debug_bounds("agent-restore").is_none());
    }
    click(&mut visual, "agent-decline");
    wait_for(cx, false);
    click(&mut visual, "agent-end");
    click(&mut visual, "agent-end-now");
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
            main.review_test_agent(folder.path(), true, w, cx);
        });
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

#[gpui_kit::test]
fn configuration_search_and_provider_selection_leave_the_workspace_intact(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_at(cx, ports.clone(), size(px(1250.), px(820.)));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "sidebar-agents");
    click(&mut visual, "sidebar-configuration");
    assert!(visual.debug_bounds("coding-agents").is_none());
    assert!(visual.debug_bounds("configuration").is_some());
    // A late conversation callback must not steal the search field.
    visual.update(|w, cx| {
        view.update(cx, |main, cx| main.focus_conversation_input(w, cx));
    });
    visual.update(|_, cx| {
        view.update(cx, |main, cx| {
            main.configuration.as_mut().unwrap().use_sample_programs();
            cx.notify();
        });
    });
    visual.simulate_input("omp");
    visual.run_until_parked();
    visual.simulate_keystrokes("down up down");
    visual.run_until_parked();
    click(&mut visual, "config-default");
    view.read_with(cx, |main, _| {
        let profile = main.coding_agents.preferred().unwrap();
        assert_eq!(profile.name, "Oh My Pi");
        assert_eq!(profile.transport, magenta_agents::Transport::Terminal);
        assert_eq!(main.coding_agents.rows().count(), 0);
    });
    click(&mut visual, "config-providers");
    click(&mut visual, "config-provider-anthropic");
    assert_eq!(ports.settings.lock().chat_backend, ChatBackend::Anthropic);
    let owner = view.read_with(cx, |main, _| main.settings_view.clone().unwrap());
    click(&mut visual, "config-back");
    assert!(visual.debug_bounds("coding-agents").is_some());
    click(&mut visual, "sidebar-configuration");
    assert!(view.read_with(cx, |main, _| main.settings_view.as_ref() == Some(&owner)));
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn compact_configuration_preserves_pending_template_work(cx: &mut TestAppContext) {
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
    visual.simulate_input("Configuration");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("configuration").is_some());
    visual.update(|_, cx| {
        view.update(cx, |main, cx| {
            main.configuration.as_mut().unwrap().use_sample_programs();
            cx.notify();
        });
    });
    visual.run_until_parked();
    visual.simulate_input("omp");
    visual.run_until_parked();
    assert!(visual.debug_bounds("config-agent-0").is_none());
    assert!(visual.debug_bounds("config-agent-2").is_some());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("agent-details").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("agent-details").is_none());
    visual.simulate_input(" unknown");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("agent-details").is_none());
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-a backspace"
    } else {
        "ctrl-a backspace"
    });
    visual.run_until_parked();
    click(&mut visual, "config-agent-0");
    assert!(visual.debug_bounds("agent-details").is_some());
    click(&mut visual, "config-list");
    click(&mut visual, "config-prompts");
    assert!(view.read_with(cx, |main, _| !main.has_dialog()));
    click(&mut visual, "library-new");
    visual.simulate_input("Scope");
    visual.simulate_keystrokes("enter");
    visual.simulate_input("Review each open task.");
    click(&mut visual, "config-providers");
    assert!(visual.debug_bounds("library-error").is_some());
    click(&mut visual, "library-save");
    assert_eq!(ports.prompts.lock()[0].name, "Scope");
    click(&mut visual, "library-close");
    assert!(visual.debug_bounds("configuration").is_none());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
