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
            cx.update_window(handle.into(), |_, w, cx| {
                w.dispatch_keystroke(gpui_kit::Keystroke::parse("pagedown").unwrap(), cx);
            })
            .unwrap();
            assert!(view.read_with(&cx, |main, _| main.test_permission_offset()) < px(0.));
            save(&mut cx, handle, &format!("{name}-paged-decision"));
            cx.update_window(handle.into(), |_, w, cx| w.click("agents-hide", cx))
                .unwrap();
            save(&mut cx, handle, &format!("{name}-folded"));
            cx.update_window(handle.into(), |_, w, cx| {
                view.update(cx, |main, cx| {
                    main.review_test_agent(
                        if label == "wide" { &east } else { &west },
                        true,
                        w,
                        cx,
                    );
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
            cx.update_window(handle.into(), |_, w, cx| {
                w.dispatch_keystroke(gpui_kit::Keystroke::parse("ctrl-tab").unwrap(), cx);
            })
            .unwrap();
            save(&mut cx, handle, &format!("{name}-terminal-controls"));
            cx.update_window(handle.into(), |_, w, cx| {
                view.update(cx, |main, cx| {
                    main.review_test_agent(&west, false, w, cx);
                    main.start_agent_setup(
                        Some(east.clone()),
                        "Check the new endpoint.".into(),
                        w,
                        cx,
                    );
                });
            })
            .unwrap();
            save(&mut cx, handle, &format!("{name}-replace-draft"));
            session_decision(&mut cx, handle, &view, &name, label == "compact");
        }
    }
}

fn session_decision(
    cx: &mut HeadlessAppContext,
    handle: WindowHandle<Root>,
    view: &Entity<MainView>,
    name: &str,
    compact: bool,
) {
    cx.update_window(handle.into(), |_, w, cx| {
        view.update(cx, |main, cx| {
            let id = main.coding_agents.rows().find(|s| s.attention).unwrap().id;
            main.visit_agent(id, w, cx);
            main.on_tab_action(crate::app::tabs::TabAction::SessionBoard, w, cx);
        });
    })
    .unwrap();
    save(cx, handle, &format!("{name}-agent-sessions"));
    if compact {
        cx.update_window(handle.into(), |_, w, cx| {
            w.dispatch_keystroke(gpui_kit::Keystroke::parse("escape").unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| {
            w.resize(gpui_kit::size(px(344.), px(456.)));
            w.bounds_changed(cx);
            view.update(cx, |main, cx| main.test_question_error(w, cx));
        })
        .unwrap();
        save(cx, handle, &format!("{name}-short-typo"));
        cx.update_window(handle.into(), |_, w, cx| {
            w.dispatch_keystroke(gpui_kit::Keystroke::parse("pagedown").unwrap(), cx);
        })
        .unwrap();
        save(cx, handle, &format!("{name}-short-paged"));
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

#[test]
#[ignore = "Shows recovery of the first message after the fixture exits"]
fn export_coding_agent_exit_previews() {
    for (appearance, theme) in [
        (AppearanceMode::Dark, "dark"),
        (AppearanceMode::Light, "light"),
    ] {
        let (mut cx, handle, view) = preview(appearance, (360., 740.), false);
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(".simulate-startup-failure"), "").unwrap();
        cx.allow_parking();
        cx.update_window(handle.into(), |_, w, cx| {
            view.update(cx, |main, cx| {
                main.review_test_agent(folder.path(), false, w, cx);
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, w, cx| w.click("agent-confirm", cx))
            .unwrap();
        let start = Instant::now();
        while !view.read_with(&cx, |main, _| {
            main.coding_agents.rows().any(|s| s.status == "Ended")
        }) {
            advance(&cx, start);
        }
        save(&mut cx, handle, &format!("{theme}-agent-recover-draft"));
        cx.update_window(handle.into(), |_, w, cx| w.click("agent-end", cx))
            .unwrap();
        save(&mut cx, handle, &format!("{theme}-agent-discard-draft"));
        cx.update_window(handle.into(), |_, w, cx| {
            w.resize(gpui_kit::size(px(1120.), px(720.)));
            w.bounds_changed(cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{theme}-wide-discard-draft"));
    }
}
