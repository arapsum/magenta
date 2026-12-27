use super::*;

#[gpui_kit::test]
fn expired_inbox_detail_never_activates_a_different_request(cx: &mut gpui_kit::TestAppContext) {
    check_expired_request(cx, true);
}

#[gpui_kit::test]
fn expired_inbox_row_keeps_keyboard_focus_inside_the_inbox(cx: &mut gpui_kit::TestAppContext) {
    check_expired_request(cx, false);
}

fn check_expired_request(cx: &mut gpui_kit::TestAppContext, detail: bool) {
    let ports = super::super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports, size(px(1200.), px(800.)));
    cx.run_until_parked();
    let root = tempfile::tempdir().unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Return here");
    let id = visual.update(|w, cx| {
        w.activate_window();
        view.update(cx, |m, cx| {
            let id = background(m, root.path(), 301, w, cx);
            let path = root.path().join("other");
            std::fs::create_dir_all(&path).unwrap();
            let pending = background(m, &path, 302, w, cx);
            pause(m, pending, cx);
            m.open_review_inbox(w, cx);
            id
        })
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        w.click(("review-inbox-message", id.0), cx);
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        for _ in 0..16 {
            let focused = if detail {
                w.find("review-open").focused()
            } else {
                w.find(("review-inbox-message", id.0)).focused()
            };
            if focused == Some(true) {
                return;
            }
            w.press("tab", cx);
        }
        panic!("Could not reach the expiring request");
    });
    visual.update(|w, cx| {
        view.update(cx, |m, cx| {
            m.complete_response_run(id, GenerationOutcome::new(FinishReason::Stop, None), w, cx);
        });
    });
    visual.run_until_parked();
    for width in [1200., 1149., 1150.] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("review-open").is_none());
            assert!(w.focused(cx).is_some(), "Lost keyboard focus at {width}px");
            w.press("enter", cx);
        });
        visual.run_until_parked();
        view.read_with(&visual, |m, app| {
            assert!(m.review_inbox.is_some());
            assert_eq!(m.response_runs.inbox_items().len(), 1);
            assert_eq!(m.tab.composer.read(app).prompt_text(app), "Return here");
        });
    }
    visual.simulate_keystrokes("escape");
    view.read_with(&visual, |m, _| assert!(m.review_inbox.is_none()));
}

#[gpui_kit::test]
fn inbox_names_the_file_for_each_request_in_one_project(cx: &mut gpui_kit::TestAppContext) {
    let ports = super::super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports, size(px(1280.), px(800.)));
    cx.run_until_parked();
    let root = tempfile::tempdir().unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    let files = [(301, "notes.txt"), (302, "config.toml")];
    visual.update(|w, cx| {
        w.activate_window();
        view.update(cx, |m, cx| {
            for (n, path) in files {
                let id = background(m, root.path(), n, w, cx);
                pause(m, id, cx);
                let run = m.response_runs.runs.get_mut(&id).unwrap();
                let (_, request) = run.pending_approval.as_mut().unwrap();
                request.tool_name = "write_file".into();
                request.subject = AgentApprovalSubject::Workspace {
                    path: path.into(),
                    diff: None,
                    protected_read: false,
                };
            }
            m.open_review_inbox(w, cx);
        });
    });
    for width in [1280., 360., 1150.] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("background-chat").is_none());
            for (n, path) in files {
                let row = ("review-inbox-message", n * 2);
                let needle = format!("write_file · {path}");
                assert!(w.find(row).label().unwrap().contains(&needle));
                if width >= 1150. {
                    w.click(row, cx);
                    w.render_frame(cx);
                    assert!(w.find("review-open").label().unwrap().contains(&needle));
                }
            }
        });
    }
    view.read_with(&visual, |m, _| {
        assert_eq!(m.response_runs.inbox_items().len(), 2);
    });
}
