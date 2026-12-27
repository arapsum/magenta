use super::*;

fn populate(
    m: &mut MainView,
    root: &std::path::Path,
    w: &mut Window,
    cx: &mut Context<'_, MainView>,
) {
    populate_projects(m, root, [(301, "first/api"), (302, "second/api")], w, cx);
}

fn populate_projects(
    m: &mut MainView,
    root: &std::path::Path,
    entries: [(u64, &str); 2],
    w: &mut Window,
    cx: &mut Context<'_, MainView>,
) {
    let projects = entries.map(|(id, label)| {
        let path = root.join(label);
        std::fs::create_dir_all(&path).unwrap();
        super::super::tasks::seed(m.task_store.as_ref(), &path);
        let message = background(m, &path, id, w, cx);
        // Give keyboard traversal a stable newest-first order even when
        // both pending requests arrive within a single clock tick.
        let reply = &mut m.response_runs.runs.get_mut(&message).unwrap().assistant;
        reply.created_at = magenta_core::Timestamp(id.cast_signed());
        reply.generation.provider = magenta_core::ProviderId::new("decision-provider");
        pause(m, message, cx);
        m.project_for_history(path, cx)
    });
    m.sidebar
        .update(cx, |s, cx| s.set_projects(projects.into(), cx));
    m.open_review_inbox(w, cx);
}

pub(super) fn capture() {
    use AppearanceMode::{Dark, Light};
    for (width, mode, inbox, sessions) in [
        (
            360.,
            Dark,
            Some(("Inbox-narrow", Some("Inbox-narrow-last"))),
            None,
        ),
        (1149., Light, Some(("Inbox-compact", None)), None),
        (452., Dark, None, Some("Sessions-compact-dark")),
        (1159., Light, None, Some("Sessions-compact-light")),
        (1160., Light, None, Some("Sessions-edge-light")),
        (1160., Dark, None, Some("Sessions-edge-dark")),
        (
            1200.,
            Dark,
            Some(("Inbox-wide", Some("Inbox-last"))),
            Some("Sessions-duplicate-projects"),
        ),
        (1200., Light, None, Some("Sessions-medium-light")),
        (1280., Light, None, Some("Sessions-laptop-light")),
        (1280., Dark, None, Some("Sessions-laptop-dark")),
    ] {
        let (mut cx, h, v) = preview(mode, (width, 800.), false);
        let root = tempfile::tempdir().unwrap();
        cx.update_window(h.into(), |_, w, cx| {
            v.update(cx, |m, cx| populate(m, root.path(), w, cx));
        })
        .unwrap();
        cx.run_until_parked();
        if let Some((name, last)) = inbox {
            save(&mut cx, h, name);
            if let Some(name) = last {
                cx.update_window(h.into(), |_, w, cx| {
                    for _ in 0..3 {
                        w.press("tab", cx);
                    }
                })
                .unwrap();
                save(&mut cx, h, name);
            }
        }
        if let Some(name) = sessions {
            cx.update_window(h.into(), |_, w, cx| {
                w.press("escape", cx);
                v.update(cx, |m, cx| {
                    m.on_tab_action(crate::app::tabs::TabAction::SessionBoard, w, cx);
                });
            })
            .unwrap();
            cx.run_until_parked();
            save(&mut cx, h, name);
        }
    }
}

#[gpui_kit::test]
fn inbox_separates_two_permissions_with_matching_project_titles(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestQueryExt as _;
    let ports = super::super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports, size(px(1200.), px(800.)));
    cx.run_until_parked();
    let original = view.read_with(cx, |m, _| m.tab.composer.clone());
    let root = tempfile::tempdir().unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.update(|w, cx| {
        w.activate_window();
        view.update(cx, |m, cx| {
            original.update(cx, |c, cx| c.insert_prompt("Local draft", w, cx));
            for (id, label) in [(301, "first/api"), (302, "second/api")] {
                let path = root.path().join(label);
                std::fs::create_dir_all(&path).unwrap();
                let message = background(m, &path, id, w, cx);
                let run = m.response_runs.runs.get_mut(&message).unwrap();
                run.assistant.generation.provider =
                    magenta_core::ProviderId::new("decision-provider");
                pause(m, message, cx);
            }
        });
    });
    visual.run_until_parked();
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-shift-i"
    } else {
        "ctrl-shift-i"
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        w.render_frame(cx);
        for label in ["first/api", "second/api"] {
            w.find_by_label(&format!(
                "{TITLE} · {label} · decision-provider · Permission needed"
            ));
        }
    });
    // Enter previews the focused request. Neither choice grants permission.
    let selected = |w: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
        w.render_frame(cx);
        ["first/api", "second/api"]
            .into_iter()
            .find(|label| {
                w.try_find_by_label(&format!("Review permission · {label} · decision-provider"))
                    .is_some()
            })
            .unwrap()
    };
    visual.update(|w, cx| w.press("enter", cx));
    visual.run_until_parked();
    let first = visual.update(selected);
    visual.update(|w, cx| {
        w.press("tab", cx);
        w.render_frame(cx);
        w.press("enter", cx);
    });
    visual.run_until_parked();
    let second = visual.update(selected);
    assert_ne!(first, second);
    visual.simulate_keystrokes("escape");
    view.read_with(&visual, |m, cx| {
        assert!(m.review_inbox.is_none());
        let items = m.response_runs.inbox_items();
        assert_eq!(items.len(), 2);
        for id in [301, 302] {
            assert!(
                items
                    .iter()
                    .any(|item| item.target.conversation == ConversationId(id)
                        && item.target.message == MessageId(id * 2)
                        && item.state == crate::app::runs::ReviewState::Approval)
            );
        }
        assert_eq!(original.read(cx).prompt_text(cx), "Local draft");
    });
}

#[gpui_kit::test]
fn duplicate_plans_and_permissions_keep_their_origins_across_inbox_layouts(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::test::TestQueryExt as _;
    let ports = super::super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports, size(px(1149.), px(800.)));
    cx.run_until_parked();
    let root = tempfile::tempdir().unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    let draft = visual.update(|w, cx| {
        w.activate_window();
        let composer = view.read(cx).tab.composer.clone();
        composer.update(cx, |c, cx| {
            c.insert_prompt("Local draft", w, cx);
            c.focus(w, cx);
        });
        let focus = w.focused(cx).unwrap();
        view.update(cx, |m, cx| populate(m, root.path(), w, cx));
        focus
    });
    visual.run_until_parked();
    let second = visual.update(|w, cx| {
        w.press("tab", cx);
        w.focused(cx).unwrap()
    });
    for width in [1149., 1200., 360., 1150., 360.] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            assert!(second.is_focused(w), "Permission lost focus at {width}px");
            let mut focused = 0;
            for label in ["first/api", "second/api"] {
                w.find_by_label(&format!("Task plan · {label} · #4   Add task updates"));
                let row = w.find_by_label(&format!(
                    "{TITLE} · {label} · decision-provider · Permission needed"
                ));
                focused += usize::from(row.focused() == Some(true));
            }
            assert_eq!(focused, 1, "Expected a focused permission at {width}px");
        });
        if width < 1150. {
            let role = visual.update(|w, _| w.find_by_label("Needs attention · 4").role());
            assert_eq!(role, Some(gpui_kit::Role::Heading));
            assert!(visual.debug_bounds("review-section-true-4").is_some());
            let last = visual.debug_bounds("inbox-plan-1").unwrap();
            let dialog = visual.debug_bounds("review-inbox").unwrap();
            assert!(last.bottom() + px(4.) <= dialog.bottom());
        }
    }
    visual.update(|w, cx| {
        w.press("tab", cx);
        w.press("tab", cx);
    });
    for width in [360., 1200., 360.] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(
                w.find_by_label("Task plan · second/api · #4   Add task updates")
                    .focused(),
                Some(true),
                "Plan lost focus at {width}px"
            );
        });
    }
    visual.update(|w, cx| {
        w.press("escape", cx);
        assert!(draft.is_focused(w));
    });
    view.read_with(&visual, |m, cx| {
        assert!(m.review_inbox.is_none());
        assert_eq!(m.tab.composer.read(cx).prompt_text(cx), "Local draft");
        assert_eq!(m.response_runs.inbox_items().len(), 2);
    });
}

#[gpui_kit::test]
fn compact_inbox_enter_opens_the_identified_project_plan(cx: &mut gpui_kit::TestAppContext) {
    let ports = super::super::super::super::temporary::connected();
    let root = tempfile::tempdir().unwrap();
    ports.projects.lock().extend(
        ["first/api", "second/api"].map(|label| magenta_core::Project {
            name: "api".into(),
            root: root.path().join(label),
            added_at: Timestamp(1),
            last_opened_at: Timestamp(2),
        }),
    );
    let (window, view) = setup_with_projects_at(cx, ports, size(px(360.), px(800.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.update(|w, cx| {
        w.activate_window();
        view.update(cx, |m, cx| populate(m, root.path(), w, cx));
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        for key in ["tab", "tab", "tab", "enter"] {
            w.press(key, cx);
        }
    });
    visual.run_until_parked();
    view.read_with(&visual, |m, _| {
        assert!(m.review_inbox.is_none());
        let (origin, tasks) = m.project_tasks.as_ref().unwrap().inbox_tasks().unwrap();
        assert_eq!(
            origin,
            root.path().join("second/api").canonicalize().unwrap()
        );
        let task = tasks.iter().find(|task| task.id() == 4).unwrap();
        assert_eq!(
            task.stage(),
            magenta_core::project_tasks::Stage::NeedsDecision
        );
        assert_eq!(m.response_runs.inbox_items().len(), 2);
    });
    assert!(visual.debug_bounds("task-approve").is_some());
}

#[gpui_kit::test]
fn session_monitor_labels_disambiguate_duplicate_folders(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestQueryExt as _;
    let ports = super::super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports, size(px(1200.), px(800.)));
    cx.run_until_parked();
    let root = tempfile::tempdir().unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.update(|w, cx| {
        view.update(cx, |m, cx| populate(m, root.path(), w, cx));
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        w.press("escape", cx);
        view.update(cx, |m, cx| {
            m.on_tab_action(crate::app::tabs::TabAction::SessionBoard, w, cx);
        });
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        w.render_frame(cx);
        let elements = w.elements();
        for folder in ["first/api", "second/api"] {
            let start = format!("{folder} · {TITLE} · Permission needed");
            assert!(
                elements
                    .iter()
                    .any(|e| e.label().is_some_and(|s| s.starts_with(&start))),
                "Missing {start}"
            );
        }
    });
    // Move keyboard focus to the other request without implicitly following it.
    visual.update(|w, cx| {
        w.press("tab", cx);
        w.press("tab", cx);
    });
    for width in [1200., 1159., 452., 1160.] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            let row = w
                .elements()
                .into_iter()
                .find(|e| {
                    e.label()
                        .is_some_and(|name| name.starts_with("first/api · "))
                })
                .expect("first project permission");
            assert_eq!(row.focused(), Some(true), "Row focus at {width}");
            w.find_by_label(&format!("Open conversation · second/api · {TITLE}"));
        });
    }
    visual.update(|w, cx| w.press("enter", cx));
    for width in [1200., 1159., 452., 1200.] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            w.find_by_label(&format!("Open conversation · first/api · {TITLE}"));
            w.find_by_label(&format!("Stop · first/api · {TITLE}"));
        });
    }
    visual.update(|w, cx| w.press("escape", cx));
    view.read_with(&visual, |m, _| {
        assert_eq!(m.response_runs.inbox_items().len(), 2);
    });
}

#[gpui_kit::test]
fn session_monitor_keeps_close_visible_and_restores_the_draft(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestQueryExt as _;
    let ports = super::super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports, size(px(1200.), px(800.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    let draft = visual.update(|w, cx| {
        w.activate_window();
        view.read(cx).tab.composer.clone().update(cx, |c, cx| {
            c.insert_prompt("Return here", w, cx);
            c.focus(w, cx);
        });
        w.focused(cx).unwrap()
    });
    for close in ["click", "enter", "escape"] {
        visual.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-alt-b"
        } else {
            "ctrl-alt-b"
        });
        visual.run_until_parked();
        for width in [1160., 1200., 1280., 1366., 1600., 1159., 1200.] {
            visual.simulate_resize(size(px(width), px(800.)));
            visual.run_until_parked();
            visual.update(|w, cx| {
                w.render_frame(cx);
                assert_eq!(
                    w.find_by_label("Close session board").focused(),
                    Some(true),
                    "Close lost focus at {width}"
                );
            });
            if width >= 1160. {
                let reader = visual.debug_bounds("session-reader").unwrap();
                let count = visual.debug_bounds("session-count").unwrap();
                assert!(count.size.width >= px(50.), "Count collapsed at {width}");
                for id in [
                    "close-session-board",
                    "session-prepare-drafts",
                    "session-agents",
                    "session-jump-attention",
                ] {
                    let control = visual.debug_bounds(id).unwrap();
                    assert!(
                        control.right() + px(4.) <= reader.left(),
                        "{id} at {width}: {control:?}, reader {reader:?}"
                    );
                }
            }
        }
        if close == "click" {
            super::super::super::super::reuse_prompt::click(&mut visual, "close-session-board");
        } else {
            // GPUI Kit buttons activate on release. Send both halves of the key press.
            visual.update(|w, cx| w.press(close, cx));
            visual.run_until_parked();
        }
        assert!(visual.debug_bounds("session-board").is_none(), "{close}");
        visual.update(|w, cx| {
            assert!(draft.is_focused(w), "{close}");
            assert_eq!(
                view.read(cx).tab.composer.read(cx).prompt_text(cx),
                "Return here"
            );
        });
    }
}

#[gpui_kit::test]
fn session_monitor_stop_only_cancels_the_followed_run(cx: &mut gpui_kit::TestAppContext) {
    check_stop(cx, [301, 302], 1200., false);
}

#[gpui_kit::test]
fn session_monitor_stop_preserves_identity_on_timestamp_ties(cx: &mut gpui_kit::TestAppContext) {
    check_stop(cx, [301, 301], 452., false);
}

#[gpui_kit::test]
fn session_monitor_stop_tracks_an_earlier_request_after_reordering(
    cx: &mut gpui_kit::TestAppContext,
) {
    check_stop(cx, [302, 301], 344., true);
}

fn select_permission(visual: &mut gpui_kit::VisualTestContext, folder: &str) {
    use gpui_kit::test::TestQueryExt as _;
    let target = visual.update(|w, cx| {
        w.render_frame(cx);
        let name = format!("{folder} · {TITLE} · Permission needed");
        w.elements()
            .into_iter()
            .find(|row| row.label().is_some_and(|s| s.starts_with(&name)))
            .expect("selected project permission")
            .bounds()
            .center()
    });
    visual.simulate_click(target, gpui_kit::Modifiers::default());
    visual.run_until_parked();
}

fn check_stop(cx: &mut gpui_kit::TestAppContext, times: [i64; 2], final_width: f32, reverse: bool) {
    use gpui_kit::test::TestQueryExt as _;
    let ports = super::super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports, size(px(1200.), px(800.)));
    cx.run_until_parked();
    let root = tempfile::tempdir().unwrap();
    let (folder, stopped, remaining) = if reverse || times[0] == times[1] {
        ("second/api", 302, 602)
    } else {
        ("first/api", 301, 604)
    };
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.update(|w, cx| {
        w.activate_window();
        view.update(cx, |m, cx| {
            let mut projects = [(301, "first/api"), (302, "second/api")];
            if reverse {
                projects.reverse();
            }
            populate_projects(m, root.path(), projects, w, cx);
            for run in m.response_runs.runs.values_mut() {
                let index = usize::from(run.conversation.id == ConversationId(302));
                run.assistant.created_at = magenta_core::Timestamp(times[index]);
            }
        });
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        w.press("escape", cx);
        view.update(cx, |m, cx| {
            m.on_tab_action(crate::app::tabs::TabAction::SessionBoard, w, cx);
        });
    });
    visual.run_until_parked();
    select_permission(&mut visual, folder);
    visual.update(|w, cx| {
        if reverse {
            view.update(cx, |main, cx| {
                let run = main
                    .response_runs
                    .runs
                    .get_mut(&MessageId(stopped * 2))
                    .unwrap();
                run.assistant.created_at = magenta_core::Timestamp(501);
                cx.notify();
            });
        }
        w.render_frame(cx);
        w.find_by_label(&format!("Open conversation · {folder} · {TITLE}"));
        w.find_by_label(&format!("Stop · {folder} · {TITLE}"));
    });
    visual.update(|w, cx| {
        for _ in 0..16 {
            if w.find_by_label(&format!("Stop · {folder} · {TITLE}"))
                .focused()
                == Some(true)
            {
                return;
            }
            w.press("tab", cx);
            w.render_frame(cx);
        }
        panic!("Could not tab to Stop");
    });
    for width in [1159., 452., 1160., final_width] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(
                w.find_by_label(&format!("Stop · {folder} · {TITLE}"))
                    .focused(),
                Some(true)
            );
        });
    }
    if reverse {
        visual.update(|w, cx| w.press("enter", cx));
        visual.run_until_parked();
    } else {
        super::super::super::super::reuse_prompt::click(&mut visual, "session-stop");
    }
    view.read_with(&visual, |m, _| {
        let runs = &m.response_runs;
        assert!(!runs.has_active_for(Some(ConversationId(stopped))));
        let other = runs.run_for_message(MessageId(remaining)).unwrap();
        assert!(other.is_active() && other.is_awaiting_approval());
    });
    visual.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find_by_label("Close session board").focused(), Some(true));
        assert!(
            w.try_find_by_label(&format!("Stop · {folder} · {TITLE}"))
                .is_none()
        );
    });
}

#[gpui_kit::test]
fn session_monitor_keeps_closed_unread_projects_on_resize(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestQueryExt as _;
    let ports = super::super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports.clone(), size(px(1200.), px(800.)));
    cx.run_until_parked();
    let root = tempfile::tempdir().unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.update(|w, cx| {
        w.activate_window();
        view.update(cx, |m, cx| {
            let history = [(301, "first/api"), (302, "second/api")].map(|(id, label)| {
                let path = root.path().join(label);
                std::fs::create_dir_all(&path).unwrap();
                let message = background(m, &path, id, w, cx);
                m.complete_response_run(
                    message,
                    GenerationOutcome::new(FinishReason::Stop, None),
                    w,
                    cx,
                );
                let mut row = summary(id, TITLE);
                row.workspace_root = Some(path);
                row
            });
            *ports.summaries.lock() = history.to_vec();
            m.sidebar
                .update(cx, |s, cx| s.set_history(history.into(), cx));
        });
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        view.update(cx, |m, cx| {
            m.on_tab_action(crate::app::tabs::TabAction::SessionBoard, w, cx);
        });
    });
    visual.run_until_parked();
    for width in [1200., 1159., 452., 1160.] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            w.render_frame(cx);
            for folder in ["first/api", "second/api"] {
                let prefix = format!("{folder} · {TITLE}");
                assert!(
                    w.elements()
                        .iter()
                        .any(|e| e.label().is_some_and(|s| s.starts_with(&prefix))),
                    "{width} {prefix} {:?}",
                    w.elements()
                        .iter()
                        .filter_map(|e| e.label().map(str::to_owned))
                        .collect::<Vec<_>>()
                );
            }
        });
        assert!(visual.debug_bounds("session-stop").is_none());
        view.read_with(&visual, |m, _| {
            for id in [301, 302] {
                assert!(m.response_runs.is_unread(ConversationId(id)));
            }
        });
    }
}

#[gpui_kit::test]
fn session_monitor_stop_focus_survives_natural_completion(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestQueryExt as _;
    let ports = super::super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports, size(px(1160.), px(800.)));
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
            m.on_tab_action(crate::app::tabs::TabAction::SessionBoard, w, cx);
            id
        })
    });
    visual.run_until_parked();
    for width in [1160., 1159., 1160.] {
        visual.simulate_resize(size(px(width), px(800.)));
        visual.run_until_parked();
        let attention = visual.debug_bounds("session-group-Attention").unwrap();
        let running = visual.debug_bounds("session-group-InProgress").unwrap();
        assert!(attention.top() < running.top());
    }
    visual.update(|w, cx| {
        for _ in 0..16 {
            if w.find("session-stop").focused() == Some(true) {
                return;
            }
            w.press("tab", cx);
        }
        panic!("Stop button unreachable");
    });
    visual.update(|w, cx| {
        view.update(cx, |m, cx| {
            m.complete_response_run(id, GenerationOutcome::new(FinishReason::Stop, None), w, cx);
        });
    });
    visual.run_until_parked();
    visual.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find_by_label("Close session board").focused(), Some(true));
        w.press("escape", cx);
    });
    visual.run_until_parked();
    visual.simulate_input(" safely");
    view.read_with(&visual, |m, cx| {
        assert!(!m.session_board_is_open());
        assert_eq!(
            m.tab.composer.read(cx).prompt_text(cx),
            "Return here safely"
        );
    });
}

#[gpui_kit::test]
fn expired_inbox_detail_never_activates_a_different_request(cx: &mut gpui_kit::TestAppContext) {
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
            if w.find("review-open").focused() == Some(true) {
                return;
            }
            w.press("tab", cx);
        }
        panic!("Open conversation is unreachable");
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
