use super::super::history::Navigation;
use super::*;

#[cfg(target_os = "macos")]
const NEW: &str = "cmd-t";
#[cfg(not(target_os = "macos"))]
const NEW: &str = "ctrl-t";
#[cfg(target_os = "macos")]
const CLOSE: &str = "cmd-w";
#[cfg(not(target_os = "macos"))]
const CLOSE: &str = "ctrl-w";
#[cfg(target_os = "macos")]
const REOPEN: &str = "cmd-shift-t";
#[cfg(not(target_os = "macos"))]
const REOPEN: &str = "ctrl-shift-t";

#[gpui_kit::test]
fn drafts_cycle_in_visual_order_and_closing_selects_a_neighbor(cx: &mut TestAppContext) {
    let (window, view) = setup(cx, Arc::new(TestPorts::default()));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    let mut order = Vec::new();
    for i in 0..4 {
        if i > 0 {
            visual.simulate_keystrokes(NEW);
            visual.run_until_parked();
        }
        order.push(view.read_with(cx, |main, _| main.tab.key()));
    }
    assert_ne!(order[0], order[1]);
    visual.simulate_input("Independent draft");
    visual.simulate_keystrokes("ctrl-tab");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.key(), order[0]);
        assert!(!main.tab.composer.read(cx).has_draft(cx));
        assert_eq!(
            main.open_tabs()
                .map(super::super::ConversationTab::key)
                .collect::<Vec<_>>(),
            order
        );
    });
    visual.simulate_keystrokes("ctrl-shift-tab");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.key(), order[3]);
        assert!(main.tab.composer.read(cx).has_draft(cx));
    });
    visual.simulate_keystrokes(CLOSE);
    visual.run_until_parked();
    assert_eq!(view.read_with(cx, |main, _| main.tab.key()), order[2]);
    visual.simulate_keystrokes(REOPEN);
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert!(main.tab.composer.read(cx).has_draft(cx))
    });
    visual.simulate_keystrokes("ctrl-shift-tab");
    visual.simulate_keystrokes(CLOSE);
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert!(main.tab.composer.read(cx).has_draft(cx));
        assert_eq!(main.open_tabs().count(), 2);
    });
}

#[gpui_kit::test]
fn closing_the_last_chat_keeps_history_and_reopening_restores_its_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    for _ in 0..2 {
        ports
            .loads
            .lock()
            .push_back(Box::pin(async { Ok(page(7)) }));
    }
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.navigate(Some(ConversationId(7)), window, cx)
            });
        })
        .unwrap();
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("remember my question");
    visual.simulate_keystrokes(CLOSE);
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 1);
        assert!(main.tab.id.is_none());
        assert!(!main.tab.composer.read(cx).has_draft(cx));
    });
    visual.simulate_keystrokes(REOPEN);
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert!(main.tab.composer.read(cx).has_draft(cx));
    });
    assert!(ports.deleted.lock().is_empty());
}

#[gpui_kit::test]
fn delayed_history_and_background_file_changes_cannot_replace_the_selected_tab(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(3)) }));
    let (window, view) = setup_with_projects(cx, ports);
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.id = Some(ConversationId(1));
                let first = main.tab.key();
                main.navigate(None, window, cx);
                let second = main.tab.key();
                main.navigate(Some(ConversationId(3)), window, cx);
                main.start_navigation(Navigation::SelectTab(second), window, cx);
                main.show_workspace_change(
                    ConversationId(1),
                    AgentWorkspaceChange {
                        call_id: "background".into(),
                        path: "README.md".into(),
                        kind: WorkspaceChangeKind::Modify,
                        content: "Project one".into(),
                        diff: String::new(),
                        state: WorkspaceChangeState::Committed,
                        error: None,
                    },
                    window,
                    cx,
                );
                assert!(!main.tab.workbench_open);
                assert_eq!(main.tab.workbench.as_ref().unwrap().read(cx).tab_count(), 0);
                main.start_navigation(Navigation::SelectTab(first), window, cx);
                assert!(main.tab.workbench_open);
                assert_eq!(main.tab.workbench.as_ref().unwrap().read(cx).tab_count(), 1);
            });
        })
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab.id, Some(ConversationId(1)));
        assert_eq!(main.open_tabs().count(), 2);
        assert!(main.loading_conversation.is_none());
    });
}
