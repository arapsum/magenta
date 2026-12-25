//! Render the real launch and approval flows with a scripted, offline ACP peer.
use super::*;
use std::time::{Duration, Instant};

#[test]
#[ignore = "Exports CLI sessions through the native GPU renderer"]
fn export_coding_agent_previews() {
    for (appearance, theme) in [
        (AppearanceMode::Dark, "dark"),
        (AppearanceMode::Light, "light"),
    ] {
        for (size, label) in [((360., 700.), "compact"), ((1280., 840.), "wide")] {
            let name = format!("{theme}-{label}");
            let (mut cx, handle, view) = preview(appearance.clone(), size, false);
            cx.update(|cx| crate::settings::update(|s| s.reduce_motion = true, cx));
            cx.update_window(handle.into(), |_, w, cx| {
                view.update(cx, |main, cx| main.open_coding_agents(w, cx));
            })
            .unwrap();
            save(&mut cx, handle, &format!("{name}-agents"));
            let dir = tempfile::tempdir().unwrap();
            let east = dir.path().join("magenta-service-integration-east");
            let west = dir.path().join("magenta-service-integration-west");
            std::fs::create_dir(&east).unwrap();
            std::fs::create_dir(&west).unwrap();
            cx.update_window(handle.into(), |_, w, cx| {
                view.update(cx, |main, cx| {
                    main.review_test_agent(&east, false, w, cx);
                });
            })
            .unwrap();
            save(&mut cx, handle, &format!("{name}-review"));
            cx.allow_parking();
            cx.update_window(handle.into(), |_, w, cx| w.click("agent-confirm", cx))
                .unwrap();
            let start = Instant::now();
            loop {
                advance(&cx, start);
                if view.read_with(&cx, |main, _| {
                    main.coding_agents.rows().any(|s| s.status == "Ready")
                }) {
                    break;
                }
            }
            save(&mut cx, handle, &format!("{name}-ready"));
            cx.update_window(handle.into(), |_, w, cx| w.click("agent-send", cx))
                .unwrap();
            while !view.read_with(&cx, |main, _| main.has_attention()) {
                advance(&cx, start);
            }
            save(&mut cx, handle, &format!("{name}-decision"));
            cx.update(|cx| view.update(cx, MainView::extend_test_permission));
            save(&mut cx, handle, &format!("{name}-long-decision"));
            cx.update_window(handle.into(), |_, w, cx| w.click("agents-hide", cx))
                .unwrap();
            save(&mut cx, handle, &format!("{name}-folded"));
            cx.update_window(handle.into(), |_, w, cx| {
                view.update(cx, |main, cx| {
                    main.review_test_agent(&west, true, w, cx);
                });
            })
            .unwrap();
            save(&mut cx, handle, &format!("{name}-terminal-review"));
            cx.update_window(handle.into(), |_, w, cx| w.click("agent-confirm", cx))
                .unwrap();
            let start = Instant::now();
            while !view.read_with(&cx, |main, _| {
                main.test_agent_output()
                    .is_some_and(|text| text.contains("Ready"))
            }) {
                advance(&cx, start);
            }
            save(&mut cx, handle, &format!("{name}-terminal"));
        }
    }
}

fn advance(cx: &HeadlessAppContext, start: Instant) {
    assert!(
        start.elapsed() < Duration::from_secs(30),
        "agent preview timeout"
    );
    std::thread::sleep(Duration::from_millis(15));
    cx.advance_clock(Duration::from_millis(30));
    cx.run_until_parked();
}
