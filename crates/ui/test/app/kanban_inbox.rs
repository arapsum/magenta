use super::*;

#[gpui_kit::test]
fn inbox_failed_discovery_is_not_empty_success(cx: &mut TestAppContext) {
    let ports = connected();
    let (window, view) = setup_files(cx, &ports);
    let mut v = VisualTestContext::from_window(window.into(), cx);
    v.simulate_resize(size(px(420.), px(680.)));
    v.run_until_parked();
    ports.fail_task_load.store(true, Ordering::SeqCst);
    v.update(|w, cx| view.update(cx, |main, cx| main.open_review_inbox(w, cx)));
    v.run_until_parked();
    assert!(v.debug_bounds("review-inbox-empty").is_none());
    assert!(v.debug_bounds("inbox-plan-error").is_some());
}

#[gpui_kit::test]
fn inbox_preserves_feedback_copy_while_another_review_runs(cx: &mut TestAppContext) {
    copy_obsolete_feedback(cx, false);
}

#[gpui_kit::test]
fn inbox_replaces_retry_with_copy_after_failed_feedback(cx: &mut TestAppContext) {
    copy_obsolete_feedback(cx, true);
}

fn copy_obsolete_feedback(cx: &mut TestAppContext, failed: bool) {
    let ports = connected();
    seed(&ports);
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let mut v = open_review(cx, &ports);
    v.simulate_resize(size(px(420.), px(680.)));
    v.run_until_parked();
    click(&mut v, "task-feedback");
    v.simulate_input("Keep this draft");
    v.run_until_parked();
    let root = Path::new("/test-project");
    if failed {
        ports.fail_task_save.store(true, Ordering::SeqCst);
        click(&mut v, "task-save");
        ports.fail_task_save.store(false, Ordering::SeqCst);
        assert!(v.debug_bounds("task-error").is_some());
    }
    let board = external_decision(&ports, root, !failed);
    v.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-shift-i"
    } else {
        "ctrl-shift-i"
    });
    v.run_until_parked();
    assert_eq!(v.debug_bounds("inbox-plan-0").is_some(), !failed);
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    if failed {
        // Saving deliberately moves focus to the panel. Tab back without
        // a pointer, even though the task can no longer accept feedback.
        for _ in 0..24 {
            if v.update(|w, _| w.find_by_label("Feedback, task #2, revision 1").focused())
                == Some(true)
            {
                break;
            }
            v.simulate_keystrokes("tab");
            v.run_until_parked();
        }
    }
    check_draft(&mut v, false);
    v.update(|w, _| {
        let input = w.find_by_label("Feedback, task #2, revision 1");
        assert_ne!(input.disabled(), Some(true));
        if failed {
            assert_eq!(
                w.find("task-error").label(),
                Some("Plan changed. Copy your unsaved feedback before leaving.")
            );
        }
    });
    v.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-a cmd-c"
    } else {
        "ctrl-a ctrl-c"
    });
    v.run_until_parked();
    assert_eq!(
        cx.read_from_clipboard()
            .and_then(|item| item.text())
            .as_deref(),
        Some("Keep this draft")
    );
    assert!(!sender.is_closed());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    assert_eq!(TaskStore::load(&*ports, root).unwrap(), board);
}

#[gpui_kit::test]
fn inbox_reports_clean_external_approval(cx: &mut TestAppContext) {
    clean_decision_changed(cx, false);
}

#[gpui_kit::test]
fn inbox_checks_the_cached_plan_before_activation(cx: &mut TestAppContext) {
    clean_decision_changed(cx, true);
}

fn clean_decision_changed(cx: &mut TestAppContext, pending: bool) {
    let ports = connected();
    seed(&ports);
    let (window, view) = setup_files(cx, &ports);
    let mut v = VisualTestContext::from_window(window.into(), cx);
    open_second_plan(&mut v, false);
    let root = Path::new("/test-project");
    let board = external_decision(&ports, root, false);
    v.update(|w, cx| {
        view.update(cx, |main, cx| main.open_review_inbox(w, cx));
        if pending {
            // Hold the window update so the background read cannot complete.
            w.render_frame(cx);
            let id = ("inbox-plan", 0_usize);
            assert_eq!(w.find(id).disabled(), Some(true));
            w.click(id, cx);
            w.press("tab", cx);
            assert_ne!(w.find(id).focused(), Some(true));
            assert!(view.read(cx).review_inbox.is_some());
        }
    });
    v.run_until_parked();
    assert!(v.debug_bounds("inbox-plan-0").is_none());
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    assert!(v.debug_bounds("task-error").is_some());
    click(&mut v, "task-back-board");
    assert!(
        v.debug_bounds("task-error").is_none(),
        "Old decision warning persists after reload"
    );
    assert!(v.debug_bounds("kanban-card-2").is_some());
    view.read_with(cx, |main, _| {
        let (_, tasks) = main.project_tasks.as_ref().unwrap().inbox_tasks().unwrap();
        assert_eq!(tasks[1].stage(), Stage::Approved);
    });
    assert_eq!(TaskStore::load(&*ports, root).unwrap(), board);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn inbox_external_approval_during_a_run_refreshes_the_board(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let (window, view) = setup_files(cx, &ports);
    let mut v = VisualTestContext::from_window(window.into(), cx);
    open_second_plan(&mut v, true);
    let root = Path::new("/test-project");
    external_decision(&ports, root, false);
    click(&mut v, "task-back-board");
    v.update(|w, cx| view.update(cx, |m, cx| m.open_review_inbox(w, cx)));
    v.run_until_parked();
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    assert!(v.debug_bounds("task-stop").is_some());
    assert!(v.debug_bounds("task-error").is_some());
    sender
        .unbounded_send(Ok(GenerationEvent::TextDelta("Review complete".into())))
        .unwrap();
    sender
        .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))))
        .unwrap();
    v.run_until_parked();
    assert!(
        v.debug_bounds("task-error").is_none(),
        "Plan notice persisted after successful review"
    );
    assert!(v.debug_bounds("kanban-card-2").is_some());
    view.read_with(cx, |main, _| {
        let (_, tasks) = main.project_tasks.as_ref().unwrap().inbox_tasks().unwrap();
        assert_eq!(tasks[1].stage(), Stage::Approved);
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    assert_eq!(
        TaskStore::load(&*ports, root).unwrap().tasks()[2].stage(),
        Stage::NeedsDecision
    );
}

#[gpui_kit::test]
fn inbox_retires_the_board_inspector_and_chat_link(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (window, view) = setup_files(cx, &ports);
    let mut v = VisualTestContext::from_window(window.into(), cx);
    view.update(cx, |main, _| {
        main.tab.id = Some(magenta_core::ConversationId(1));
    });
    v.simulate_resize(size(px(1600.), px(900.)));
    v.run_until_parked();
    open(&mut v);
    click(&mut v, "task-board");
    v.simulate_keystrokes("right right enter");
    v.run_until_parked();
    for id in ["review-plan", "chat-task-link"] {
        assert!(v.debug_bounds(id).is_some(), "missing before change {id}");
    }
    for _ in 0..24 {
        if v.update(|w, _| w.find("review-plan").focused()) == Some(true) {
            break;
        }
        v.simulate_keystrokes("tab");
        v.run_until_parked();
    }
    v.update(|w, _| assert_eq!(w.find("review-plan").focused(), Some(true)));
    // Closing an unchanged inbox returns to the actual inspector button.
    v.update(|w, cx| view.update(cx, |m, cx| m.open_review_inbox(w, cx)));
    v.run_until_parked();
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    v.update(|w, _| assert_eq!(w.find("review-plan").focused(), Some(true)));
    let root = Path::new("/test-project");
    let board = external_decision(&ports, root, false);
    v.update(|w, cx| view.update(cx, |m, cx| m.open_review_inbox(w, cx)));
    v.run_until_parked();
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    for id in [
        "review-plan",
        "chat-task-link",
        "task-full-plan",
        "task-approve",
    ] {
        assert!(v.debug_bounds(id).is_none(), "stale {id}");
    }
    v.update(|w, _| assert_eq!(w.find(("kanban-card", 2_u64)).focused(), Some(true)));
    v.simulate_keystrokes("left");
    v.run_until_parked();
    v.update(|w, _| assert_eq!(w.find(("kanban-card", 3_u64)).focused(), Some(true)));
    v.simulate_keystrokes("right enter");
    v.run_until_parked();
    click(&mut v, "kanban-card-2");
    v.run_until_parked();
    v.update(|w, _| {
        let card = w.find(("kanban-card", 2_u64));
        assert_eq!(card.role(), Some(gpui_kit::Role::Group));
        assert!(card.label().unwrap().contains("Reopen board"));
    });
    click(&mut v, "dock-expand");
    assert!(v.debug_bounds("task-full-plan").is_none());
    click(&mut v, "task-close");
    open(&mut v);
    v.update(|w, _| {
        let card = w.find(("kanban-card", 2_u64));
        assert_eq!(card.role(), Some(gpui_kit::Role::Button));
        assert!(card.label().unwrap().contains("Plan approved"));
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert_eq!(TaskStore::load(&*ports, root).unwrap(), board);
}

#[gpui_kit::test]
fn inbox_returns_to_the_draft_when_the_chat_link_disappears(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (window, view) = setup_files(cx, &ports);
    let mut v = VisualTestContext::from_window(window.into(), cx);
    v.simulate_resize(size(px(1600.), px(900.)));
    let draft = v.update(|w, cx| {
        view.update(cx, |main, cx| {
            main.tab.id = Some(magenta_core::ConversationId(1));
            main.tab.composer.update(cx, |c, cx| {
                c.insert_prompt("Private draft", w, cx);
                c.focus(w, cx);
            });
        });
        w.focused(cx).unwrap()
    });
    v.run_until_parked();
    open(&mut v);
    click(&mut v, "task-board");
    v.simulate_keystrokes("right right enter");
    v.run_until_parked();
    for _ in 0..64 {
        if v.update(|w, _| w.find("chat-task-link").focused()) == Some(true) {
            break;
        }
        v.simulate_keystrokes("tab");
        v.run_until_parked();
    }
    v.update(|w, _| assert_eq!(w.find("chat-task-link").focused(), Some(true)));
    let root = Path::new("/test-project");
    let board = external_decision(&ports, root, false);
    v.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-shift-i"
    } else {
        "ctrl-shift-i"
    });
    v.run_until_parked();
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    assert!(v.debug_bounds("chat-task-link").is_none());
    v.update(|w, cx| {
        assert_eq!(
            view.read(cx).tab.composer.read(cx).prompt_text(cx),
            "Private draft"
        );
        assert!(draft.is_focused(w), "missing keyboard focus in chat");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert_eq!(TaskStore::load(&*ports, root).unwrap(), board);
}
