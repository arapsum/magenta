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
