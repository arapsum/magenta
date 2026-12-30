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
    let board = external_decision(&ports, root, true);
    v.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-shift-i"
    } else {
        "ctrl-shift-i"
    });
    v.run_until_parked();
    assert!(v.debug_bounds("inbox-plan-0").is_some());
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    check_draft(&mut v, false);
    v.update(|w, _| {
        let input = w.find_by_label("Feedback, task #2, revision 1");
        assert_ne!(input.disabled(), Some(true));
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
