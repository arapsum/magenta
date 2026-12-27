use super::*;
use gpui_kit::test::TestQueryExt as _;

#[gpui_kit::test]
fn expired_inbox_detail_never_activates_a_different_request(cx: &mut gpui_kit::TestAppContext) {
    check_expired_request(cx, FocusedRequest::Detail);
}

#[gpui_kit::test]
fn expired_inbox_row_keeps_keyboard_focus_inside_the_inbox(cx: &mut gpui_kit::TestAppContext) {
    check_expired_request(cx, FocusedRequest::Other);
}

#[gpui_kit::test]
fn expired_inbox_entry_does_not_transfer_enter_to_close(cx: &mut gpui_kit::TestAppContext) {
    check_expired_request(cx, FocusedRequest::Initial);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FocusedRequest {
    Initial,
    Other,
    Detail,
}

fn check_expired_request(cx: &mut gpui_kit::TestAppContext, target: FocusedRequest) {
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
            if target == FocusedRequest::Initial {
                pending
            } else {
                id
            }
        })
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        if target == FocusedRequest::Initial {
            w.render_frame(cx);
            assert_eq!(w.find(("review-inbox-message", id.0)).focused(), Some(true));
        } else {
            w.click(("review-inbox-message", id.0), cx);
        }
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        for _ in 0..16 {
            let focused = if target == FocusedRequest::Detail {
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
    visual.simulate_keystrokes("tab escape");
    view.read_with(&visual, |m, _| assert!(m.review_inbox.is_none()));
}

#[gpui_kit::test]
fn inbox_names_the_file_for_each_request_in_one_project(cx: &mut gpui_kit::TestAppContext) {
    review_pair(cx, RequestPair::Files, 302, "session-stop");
}

#[gpui_kit::test]
fn inbox_disambiguates_same_project_commands_without_exporting_arguments(
    cx: &mut gpui_kit::TestAppContext,
) {
    review_pair(cx, RequestPair::Commands, 302, "session-stop");
}

#[gpui_kit::test]
fn matching_writes_keep_the_open_and_stop_targets_after_reordering(
    cx: &mut gpui_kit::TestAppContext,
) {
    for id in [301, 302] {
        for action in ["session-open", "session-stop"] {
            review_pair(cx, RequestPair::SameFile, id, action);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RequestPair {
    Files,
    Commands,
    SameFile,
}

fn review_pair(
    cx: &mut gpui_kit::TestAppContext,
    pair: RequestPair,
    selected: u64,
    action: &'static str,
) {
    let ports = super::super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports.clone(), size(px(1280.), px(800.)));
    cx.run_until_parked();
    let root = tempfile::tempdir().unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    let first = if pair == RequestPair::SameFile {
        "config.toml"
    } else {
        "notes.txt"
    };
    let files = [(301, first), (302, "config.toml")];
    visual.update(|w, cx| {
        w.activate_window();
        view.update(cx, |m, cx| {
            for (n, path) in files {
                let id = background(m, root.path(), n, w, cx);
                pause(m, id, cx);
                let run = m.response_runs.runs.get_mut(&id).unwrap();
                run.assistant.created_at = magenta_core::Timestamp(n.cast_signed());
                let (_, request) = run.pending_approval.as_mut().unwrap();
                if pair == RequestPair::Commands {
                    if let AgentApprovalSubject::Command(cmd) = &mut request.subject {
                        cmd.args = vec!["--test".into(), format!("test/{path}.js")];
                    }
                    continue;
                }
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
    check_inbox(&mut visual, pair, files);
    view.read_with(&visual, |m, _| {
        assert_eq!(m.response_runs.inbox_items().len(), 2);
    });
    visual.update(|w, cx| {
        w.press("escape", cx);
        view.update(cx, |m, cx| {
            m.on_tab_action(crate::app::tabs::TabAction::SessionBoard, w, cx);
        });
    });
    visual.run_until_parked();
    let operation = format!("#{}", selected * 2);
    select_operation(&mut visual, &operation);
    visual.update(|_, cx| {
        view.update(cx, |m, cx| {
            m.response_runs
                .runs
                .get_mut(&MessageId(602))
                .unwrap()
                .assistant
                .created_at = magenta_core::Timestamp(501);
            cx.notify();
        });
    });
    check_actions(&mut visual, &operation);
    // Hold the asynchronous load so the requested conversation can be checked
    // independently of any page a test store could return.
    ports
        .loads
        .lock()
        .push_back(Box::pin(std::future::pending()));
    super::super::super::super::reuse_prompt::click(&mut visual, action);
    view.read_with(&visual, |m, _| {
        if action == "session-open" {
            assert_eq!(m.loading_conversation, Some(ConversationId(selected)));
            assert!(
                m.response_runs
                    .has_active_for(Some(ConversationId(selected)))
            );
        } else {
            assert!(
                !m.response_runs
                    .has_active_for(Some(ConversationId(selected)))
            );
        }
        let sibling = if selected == 301 { 302 } else { 301 };
        let other = m
            .response_runs
            .run_for_message(MessageId(sibling * 2))
            .unwrap();
        assert!(other.is_active() && other.pending_approval.is_some());
    });
}

fn check_inbox(
    visual: &mut gpui_kit::VisualTestContext,
    pair: RequestPair,
    files: [(u64, &str); 2],
) {
    for width in [1280., 360., 1150.] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("background-chat").is_none());
            for (n, path) in files {
                let row = ("review-inbox-message", n * 2);
                let needle = if pair == RequestPair::Commands {
                    format!("node · #{}", n * 2)
                } else {
                    format!("#{} · write_file · {path}", n * 2)
                };
                let label = w.find(row).label().unwrap().to_owned();
                assert!(label.contains(&needle));
                assert!(!label.contains("--test"));
                if width >= 1150. {
                    w.click(row, cx);
                    w.render_frame(cx);
                    assert!(w.find("review-open").label().unwrap().contains(&needle));
                }
            }
        });
    }
}

fn select_operation(visual: &mut gpui_kit::VisualTestContext, operation: &str) {
    let point = visual.update(|w, cx| {
        w.render_frame(cx);
        w.elements()
            .into_iter()
            .find(|r| {
                r.label().is_some_and(|label| {
                    label.contains(operation) && label.contains("Permission needed")
                })
            })
            .unwrap()
            .bounds()
            .center()
    });
    visual.simulate_click(point, gpui_kit::Modifiers::default());
    visual.run_until_parked();
}

fn check_actions(visual: &mut gpui_kit::VisualTestContext, operation: &str) {
    for width in [1200., 1159., 452., 1160.] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            for action in ["Open conversation · ", "Stop · "] {
                assert!(
                    w.elements().iter().any(|r| r.label().is_some_and(|label| {
                        label.starts_with(action) && label.contains(operation)
                    })),
                    "missing {action}{operation} at {width}px"
                );
            }
        });
    }
}
