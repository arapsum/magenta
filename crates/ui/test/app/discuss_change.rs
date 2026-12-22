use super::reuse_prompt::click;
use super::*;
use gpui_kit::VisualTestContext;

fn change(path: &str, diff: &str) -> AgentWorkspaceChange {
    AgentWorkspaceChange {
        call_id: "review".into(),
        path: path.into(),
        kind: WorkspaceChangeKind::Modify,
        state: WorkspaceChangeState::Proposed,
        content: "whole file must stay out".into(),
        diff: diff.into(),
        error: None,
    }
}

fn show(
    window: WindowHandle<Root>,
    view: &Entity<MainView>,
    cx: &mut TestAppContext,
    change: AgentWorkspaceChange,
) {
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.workbench_open = true;
                main.tab
                    .workbench
                    .as_ref()
                    .unwrap()
                    .update(cx, |workbench, cx| {
                        workbench.show_change(change, window, cx);
                    });
                cx.notify();
            });
        })
        .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn side_chat_previews_and_sends_only_the_selected_hunk_on_request(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports.models.lock().push(model("model"));
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = quick_open::setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Original thoughts");
    show(
        window,
        &view,
        cx,
        change(
            "src/main.rs",
            "--- a/src/main.rs\n+++ b/src/main.rs\n@@ -1 +1 @@\n-previous\n+unrelated\n@@ -4 +4 @@\n-old\n+new\n@@ -8 +8 @@\n-before\n+after\n",
        ),
    );
    click(&mut visual, "workbench-next-hunk");
    click(&mut visual, "discuss-workbench-change");
    assert!(visual.debug_bounds("side-passage").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    visual.simulate_input("Explain the change");
    click(&mut visual, "temporary-send");
    let captured = ports.captured.lock().clone();
    assert_eq!(captured.len(), 1);
    assert!(captured[0].instructions.is_none());
    assert_eq!(captured[0].messages.len(), 1);
    assert_eq!(
        captured[0].messages[0].content,
        "> src/main.rs · Change 2 of 3\n>\n> @@ -4 +4 @@\n> -old\n> +new\n\nExplain the change"
    );
    assert!(ports.saves.lock().is_empty());
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Original thoughts"
        );
        assert!(main.tab.workbench_open);
    });
}

#[gpui_kit::test]
fn missing_oversized_and_protected_diff_hunks_cannot_be_shared(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = quick_open::setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    for change in [
        change("src/.env.local", "@@ -1 +1 @@\n-private\n+still private\n"),
        change("cert.PEM", "@@ -1 +1 @@\n-private\n+still private\n"),
        change("path.bin", "Binary files differ"),
        change(
            "src/lib.rs",
            &format!("@@ -1 +1 @@\n-old\n+{}", "a".repeat(8192)),
        ),
    ] {
        show(window, &view, cx, change);
        click(&mut visual, "discuss-workbench-change");
        assert!(view.read_with(cx, |main, _| main.temporary.is_none()));
    }
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
