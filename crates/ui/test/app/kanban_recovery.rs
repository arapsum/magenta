use super::*;
use gpui_kit::test::TestWindowExt as _;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Finish {
    Stop,
    Retry,
    OtherChanged,
    DraftChanged,
}

#[gpui_kit::test]
fn other_review_stop_keeps_feedback(cx: &mut TestAppContext) {
    review_while_editing(cx, Finish::Stop);
}

#[gpui_kit::test]
fn other_review_retry_keeps_feedback(cx: &mut TestAppContext) {
    review_while_editing(cx, Finish::Retry);
}

#[gpui_kit::test]
fn other_review_conflict_keeps_feedback(cx: &mut TestAppContext) {
    review_while_editing(cx, Finish::OtherChanged);
}

#[gpui_kit::test]
fn other_review_detects_a_superseded_feedback_target(cx: &mut TestAppContext) {
    review_while_editing(cx, Finish::DraftChanged);
}

fn check_draft(v: &mut VisualTestContext, enabled: bool) {
    let panel = v.debug_bounds("project-tasks").unwrap();
    for id in ["task-input", "task-save"] {
        assert!(
            v.debug_bounds(id)
                .is_some_and(|bounds| bounds.is_contained_within(&panel)),
            "{id} {:?} outside {panel:?}",
            v.debug_bounds(id)
        );
    }
    v.update(|w, cx| {
        w.render_frame(cx);
        let input = w.find_by_label("Feedback, task #2, revision 1");
        assert_eq!(input.value(), Some("Keep this draft"));
        assert_eq!(input.focused(), Some(true));
        assert_eq!(
            w.find_by_label("Save feedback, task #2, revision 1")
                .disabled()
                .unwrap_or(false),
            !enabled
        );
    });
}

fn stop_from_keyboard(v: &mut VisualTestContext) {
    for _ in 0..12 {
        if v.update(|w, _| w.find_by_label("Stop task #3").focused()) == Some(true) {
            break;
        }
        v.simulate_keystrokes("shift-tab");
        v.run_until_parked();
    }
    v.update(|w, _| assert_eq!(w.find_by_label("Stop task #3").focused(), Some(true)));
    // GPUI buttons activate when Enter is released.
    let keystroke = gpui_kit::Keystroke::parse("enter").unwrap();
    v.simulate_event(gpui_kit::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    v.simulate_event(gpui_kit::KeyUpEvent { keystroke });
    v.run_until_parked();
}

fn open_second_plan(v: &mut VisualTestContext, run_other: bool) {
    v.simulate_resize(size(px(420.), px(680.)));
    v.run_until_parked();
    open(v);
    click(v, "task-menu");
    v.simulate_keystrokes("down enter");
    v.run_until_parked();
    if run_other {
        click(v, "kanban-card-3");
        click(v, "task-run");
        click(v, "task-back-board");
    }
    click(v, "kanban-card-2");
}

fn review_while_editing(cx: &mut TestAppContext, finish: Finish) {
    let ports = connected();
    seed(&ports);
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let (window, view) = setup_files(cx, &ports);
    let mut v = VisualTestContext::from_window(window.into(), cx);
    open_second_plan(&mut v, true);
    click(&mut v, "task-feedback");
    v.simulate_input("Keep this draft");
    v.run_until_parked();
    check_draft(&mut v, true);
    v.simulate_resize(size(px(344.), px(456.)));
    v.run_until_parked();
    check_draft(&mut v, true);
    let root = Path::new("/test-project");
    if finish == Finish::Stop {
        for id in ["task-stop", "task-minimize"] {
            assert!(
                v.debug_bounds(id)
                    .is_some_and(|bounds| bounds
                        .is_contained_within(&v.debug_bounds("project-tasks").unwrap())),
                "{id}"
            );
        }
        stop_from_keyboard(&mut v);
        assert!(sender.is_closed());
    } else {
        let board = TaskStore::load(&*ports, root).unwrap();
        let changed = match finish {
            Finish::OtherChanged => Some(Change::Delete(board.tasks()[2].version())),
            Finish::DraftChanged => Some(Change::Append(board.tasks()[1].version(), Step::Approve)),
            _ => None,
        };
        if let Some(change) = changed {
            TaskStore::update(&*ports, root, change).unwrap();
        }
        ports
            .fail_task_save
            .store(finish == Finish::Retry, Ordering::SeqCst);
        sender
            .unbounded_send(Ok(GenerationEvent::TextDelta("Background complete".into())))
            .unwrap();
        sender
            .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
                FinishReason::Stop,
                None,
            ))))
            .unwrap();
        v.run_until_parked();
        assert!(v.debug_bounds("task-error").is_some());
        check_draft(&mut v, false);
        if finish == Finish::DraftChanged {
            view.read_with(cx, |main, _| {
                let pending = main
                    .pending_plans()
                    .map(|(_, t)| t.id())
                    .collect::<Vec<_>>();
                assert_eq!(pending, [3]);
            });
        }
        recover(&mut v, &ports, finish);
    }
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    if finish == Finish::DraftChanged {
        assert_eq!(
            TaskStore::load(&*ports, root).unwrap().tasks()[1].stage(),
            Stage::Approved
        );
        return;
    }
    check_draft(&mut v, true);
    click(&mut v, "task-save");
    let board = TaskStore::load(&*ports, root).unwrap();
    assert!(
        matches!(board.tasks()[1].steps().last(),Some(Step::RequestChanges(text)) if text=="Keep this draft")
    );
}

fn recover(v: &mut VisualTestContext, ports: &TestPorts, finish: Finish) {
    match finish {
        Finish::Retry => {
            v.update(|w, _| {
                for label in [
                    "Copy unsaved review #3",
                    "Retry save for review #3",
                    "Discard review #3",
                ] {
                    assert!(w.find_by_label(label).visible());
                }
            });
            ports.fail_task_save.store(false, Ordering::SeqCst);
            click(v, "task-retry-save");
            assert_eq!(
                TaskStore::load(ports, Path::new("/test-project"))
                    .unwrap()
                    .tasks()[2]
                    .stage(),
                Stage::NeedsDecision
            );
        }
        Finish::OtherChanged => {
            assert!(v.debug_bounds("task-retry-save").is_none());
            click(v, "task-back-board");
            click(v, "task-cancel");
            check_draft(v, false);
            click(v, "task-discard-review");
            assert!(v.debug_bounds("task-confirm").is_some());
            click(v, "task-confirm");
        }
        Finish::DraftChanged => {
            click(v, "task-save");
            check_draft(v, false);
            discard_feedback(v);
            assert!(v.update(|w, _| w.find("task-approve").disabled().unwrap_or(false)));
        }
        Finish::Stop => unreachable!(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum WhileReading {
    Interrupted,
    Retry,
    Reselect,
    Removed,
}

#[gpui_kit::test]
fn review_interruption_preserves_the_reading_position(cx: &mut TestAppContext) {
    background_result(cx, WhileReading::Interrupted);
}
#[gpui_kit::test]
fn review_save_failure_preserves_the_reading_position(cx: &mut TestAppContext) {
    background_result(cx, WhileReading::Retry);
}
#[gpui_kit::test]
fn review_survives_reselection_after_feedback_is_cancelled(cx: &mut TestAppContext) {
    background_result(cx, WhileReading::Reselect);
}
#[gpui_kit::test]
fn review_keeps_its_identity_when_another_writer_deletes_the_owner(cx: &mut TestAppContext) {
    background_result(cx, WhileReading::Removed);
}

fn background_result(cx: &mut TestAppContext, mode: WhileReading) {
    let ports = connected();
    seed_with_text(
        &ports,
        &"A paragraph about the proposed change.\n\n".repeat(28),
    );
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let mut v = open_review(cx, &ports);
    let reading = matches!(mode, WhileReading::Retry | WhileReading::Interrupted);
    let root = Path::new("/test-project");
    if reading {
        focus_part(&mut v, "Reviewer feedback");
        v.simulate_keystrokes("end");
    } else {
        click(&mut v, "task-feedback");
        v.simulate_input("Keep this draft");
    }
    v.run_until_parked();
    let heading = v.debug_bounds("task-review-heading");
    if mode == WhileReading::Removed {
        let board = TaskStore::load(&*ports, root).unwrap();
        TaskStore::update(&*ports, root, Change::Delete(board.tasks()[2].version())).unwrap();
        click(&mut v, "task-save");
        assert_eq!(
            TaskStore::load(&*ports, root).unwrap().tasks()[1].stage(),
            Stage::NeedsPlan
        );
    }
    if mode == WhileReading::Interrupted {
        drop(sender);
    } else {
        ports
            .fail_task_save
            .store(mode != WhileReading::Removed, Ordering::SeqCst);
        sender
            .unbounded_send(Ok(GenerationEvent::TextDelta("Review three".into())))
            .unwrap();
        sender
            .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
                FinishReason::Stop,
                None,
            ))))
            .unwrap();
    }
    v.run_until_parked();
    if reading {
        assert!(heading.is_some());
        assert_eq!(heading, v.debug_bounds("task-review-heading"));
        v.update(|w, _| assert_eq!(w.find_by_label("Reviewer feedback").focused(), Some(true)));
    }
    if mode == WhileReading::Interrupted {
        assert!(v.debug_bounds("task-interrupted").is_some());
        click(&mut v, "task-back-board");
        click(&mut v, "kanban-card-3");
        assert!(v.debug_bounds("task-run").is_some());
    } else {
        if mode == WhileReading::Reselect {
            cancel_and_reselect(&mut v);
        }
        v.update(|w, _| {
            for label in ["Copy unsaved review #3", "Discard review #3"] {
                assert!(w.find_by_label(label).visible());
            }
        });
        assert_eq!(
            v.debug_bounds("task-retry-save").is_some(),
            mode != WhileReading::Removed
        );
        if mode != WhileReading::Removed {
            ports.fail_task_save.store(false, Ordering::SeqCst);
            click(&mut v, "task-retry-save");
            assert_eq!(
                TaskStore::load(&*ports, root).unwrap().tasks()[2].stage(),
                Stage::NeedsDecision
            );
        }
    }
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
}

fn open_review(cx: &mut TestAppContext, ports: &Arc<TestPorts>) -> VisualTestContext {
    let (window, _) = setup_files(cx, ports);
    let mut v = VisualTestContext::from_window(window.into(), cx);
    open_second_plan(&mut v, true);
    v.simulate_resize(size(px(1600.), px(900.)));
    v.run_until_parked();
    if v.debug_bounds("project-tasks").unwrap().size.width < px(1260.) {
        click(&mut v, "dock-expand");
    }
    v
}

fn cancel_and_reselect(v: &mut VisualTestContext) {
    click(v, "task-discard-review");
    let keep = v.debug_bounds("task-cancel").unwrap().center();
    // A second click in the same spot must not erase the restored draft.
    for _ in 0..2 {
        v.simulate_click(keep, gpui_kit::Modifiers::default());
        v.run_until_parked();
    }
    if v.debug_bounds("task-confirm").is_some() {
        click(v, "task-cancel");
    }
    check_draft(v, false);
    discard_feedback(v);
    click(v, "task-back-board");
    click(v, "task-close");
    assert!(v.debug_bounds("task-confirm-review").is_some());
    click(v, "task-cancel");
    for keyboard in [false, true] {
        if keyboard {
            v.simulate_keystrokes("enter");
            v.run_until_parked();
        } else {
            click(v, "kanban-card-2");
        }
        assert!(v.debug_bounds("task-confirm-review").is_some());
        click(v, "task-cancel");
        assert!(v.debug_bounds("task-retry-save").is_some());
    }
}

fn discard_feedback(v: &mut VisualTestContext) {
    click(v, "task-cancel-feedback");
    assert!(v.debug_bounds("task-confirm-review").is_none());
    click(v, "task-confirm");
}

#[gpui_kit::test]
fn successful_review_keeps_a_failed_feedback_save_visible(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let mut v = open_review(cx, &ports);
    click(&mut v, "task-feedback");
    v.simulate_input("Keep this draft");
    v.run_until_parked();
    ports.fail_task_save.store(true, Ordering::SeqCst);
    click(&mut v, "task-save");
    assert!(v.debug_bounds("task-error").is_some());
    ports.fail_task_save.store(false, Ordering::SeqCst);
    sender
        .unbounded_send(Ok(GenerationEvent::TextDelta("Ready to review".into())))
        .unwrap();
    sender
        .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))))
        .unwrap();
    v.run_until_parked();
    assert!(v.debug_bounds("task-error").is_some());
    assert_eq!(
        TaskStore::load(&*ports, Path::new("/test-project"))
            .unwrap()
            .tasks()[2]
            .stage(),
        Stage::NeedsDecision
    );
    click(&mut v, "task-save");
    assert!(v.debug_bounds("task-error").is_none());
    assert_eq!(
        TaskStore::load(&*ports, Path::new("/test-project"))
            .unwrap()
            .tasks()[1]
            .stage(),
        Stage::NeedsPlan
    );
}

#[gpui_kit::test]
fn deleted_plan_offers_copy_and_discard_without_retry(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let (window, _) = setup_files(cx, &ports);
    let mut v = VisualTestContext::from_window(window.into(), cx);
    v.simulate_resize(size(px(420.), px(680.)));
    v.run_until_parked();
    open(&mut v);
    click(&mut v, "task-menu");
    v.simulate_keystrokes("down enter");
    v.run_until_parked();
    click(&mut v, "kanban-card-4");
    click(&mut v, "task-run");
    let root = Path::new("/test-project");
    let board = TaskStore::load(&*ports, root).unwrap();
    TaskStore::update(&*ports, root, Change::Delete(board.tasks()[3].version())).unwrap();
    sender
        .unbounded_send(Ok(GenerationEvent::TextDelta("Draft plan".into())))
        .unwrap();
    sender
        .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))))
        .unwrap();
    v.run_until_parked();
    assert!(v.debug_bounds("task-error").is_some());
    assert!(v.debug_bounds("task-retry-save").is_none());
    v.update(|w, _| assert!(w.find_by_label("Copy unsaved plan #4").visible()));
    ports.fail_task_load.store(true, Ordering::SeqCst);
    click(&mut v, "task-discard-review");
    click(&mut v, "task-confirm");
    assert!(v.debug_bounds("task-kanban").is_some());
    v.simulate_keystrokes("enter");
    v.run_until_parked();
    if v.debug_bounds("task-run").is_some() {
        click(&mut v, "task-run");
    }
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    assert!(v.debug_bounds("task-run").is_none());
    ports.fail_task_load.store(false, Ordering::SeqCst);
    click(&mut v, "task-close");
    open(&mut v);
    assert!(v.debug_bounds("kanban-card-4").is_none());
    assert_eq!(TaskStore::load(&*ports, root).unwrap().tasks().len(), 3);
}

#[gpui_kit::test]
fn decision_conflict_leaves_no_outdated_inbox_item(cx: &mut TestAppContext) {
    check_external_decision(cx, false, false);
}

#[gpui_kit::test]
fn inbox_uses_the_replacement_revision_once(cx: &mut TestAppContext) {
    check_external_decision(cx, true, false);
}

#[gpui_kit::test]
fn inbox_detects_external_approval_before_submit(cx: &mut TestAppContext) {
    check_external_decision(cx, false, true);
}

#[gpui_kit::test]
fn inbox_detects_external_replacement_before_submit(cx: &mut TestAppContext) {
    check_external_decision(cx, true, true);
}

fn external_decision(ports: &TestPorts, root: &Path, replace: bool) -> TaskBoard {
    let mut board = TaskStore::load(ports, root).unwrap();
    let task = &board.tasks()[1];
    let changes = if replace {
        vec![
            Step::RequestChanges("External changes".into()),
            task.steps()[0].clone(),
            task.steps()[1].clone(),
        ]
    } else {
        vec![Step::Approve]
    };
    for step in changes {
        board = TaskStore::update(
            ports,
            root,
            Change::Append(board.tasks()[1].version(), step),
        )
        .unwrap();
    }
    board
}

#[gpui_kit::test]
fn inbox_rechecks_a_clean_board_and_recovers_from_a_failed_read(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (window, view) = setup_files(cx, &ports);
    let mut v = VisualTestContext::from_window(window.into(), cx);
    open_second_plan(&mut v, false);
    let root = Path::new("/test-project");
    let board = external_decision(&ports, root, true);
    ports.fail_task_load.store(true, Ordering::SeqCst);
    v.update(|w, cx| view.update(cx, |main, cx| main.open_review_inbox(w, cx)));
    v.run_until_parked();
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    // An unsuccessful read alone cannot invalidate the editor's version.
    v.update(|w, cx| {
        w.render_frame(cx);
        assert!(
            !w.find_by_label("Approve plan, task #2, revision 1")
                .disabled()
                .unwrap_or(false)
        );
    });
    ports.fail_task_load.store(false, Ordering::SeqCst);
    v.update(|w, cx| view.update(cx, |main, cx| main.open_review_inbox(w, cx)));
    v.run_until_parked();
    click(&mut v, "inbox-plan-0");
    v.update(|w, cx| {
        w.render_frame(cx);
        assert!(
            w.find_by_label("Approve plan, task #2, revision 2")
                .visible()
        );
    });
    assert_eq!(TaskStore::load(&*ports, root).unwrap(), board);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

fn check_external_decision(cx: &mut TestAppContext, replace: bool, before_save: bool) {
    let ports = connected();
    seed(&ports);
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let (window, view) = setup_files(cx, &ports);
    let mut v = VisualTestContext::from_window(window.into(), cx);
    open_second_plan(&mut v, true);
    let stop = v.debug_bounds("task-stop").unwrap();
    click(&mut v, "task-feedback");
    click(&mut v, "task-cancel-feedback");
    assert!(v.debug_bounds("task-confirm").is_none());
    assert_eq!(v.debug_bounds("task-stop"), Some(stop));
    click(&mut v, "task-feedback");
    v.simulate_input("Keep this draft");
    v.run_until_parked();

    let root = Path::new("/test-project");
    let board = external_decision(&ports, root, replace);
    if !before_save {
        click(&mut v, "task-save");
    }
    click(&mut v, "task-stop");
    assert!(sender.is_closed());
    check_draft(&mut v, before_save);
    if !before_save {
        view.read_with(cx, |main, _| assert!(main.pending_plans().next().is_none()));
    }
    v.update(|w, cx| view.update(cx, |main, cx| main.open_review_inbox(w, cx)));
    v.run_until_parked();
    view.read_with(cx, |main, _| {
        assert!(main.review_inbox.is_some());
        let versions = main
            .pending_plans()
            .map(|(_, p)| p.version())
            .collect::<Vec<_>>();
        let want = replace.then(|| board.tasks()[1].version());
        assert_eq!(versions, want.as_slice());
    });
    if replace {
        let label = v.update(|w, cx| {
            w.render_frame(cx);
            w.find(("inbox-plan", 0_usize)).label().unwrap().to_owned()
        });
        if before_save {
            focus_part(&mut v, &label);
            v.update(|w, cx| w.press("enter", cx));
        } else {
            click(&mut v, "inbox-plan-0");
        }
        v.run_until_parked();
        view.read_with(cx, |main, _| assert!(main.review_inbox.is_none()));
        check_draft(&mut v, false);
        assert!(v.debug_bounds("task-error").is_some());
        assert_eq!(label, "Task plan · test-project · #2 · revision 2   Task 2");
        click(&mut v, "task-back-board");
        assert!(v.debug_bounds("task-confirm").is_some());
        click(&mut v, "task-confirm");
        v.update(|w, cx| view.update(cx, |main, cx| main.open_review_inbox(w, cx)));
        v.run_until_parked();
        click(&mut v, "inbox-plan-0");
        v.update(|w, cx| {
            w.render_frame(cx);
            assert!(
                w.find_by_label("Approve plan, task #2, revision 2")
                    .visible()
            );
        });
        assert_eq!(TaskStore::load(&*ports, root).unwrap(), board);
        assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
        return;
    }
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    check_draft(&mut v, false);
    assert!(v.debug_bounds("task-error").is_some());
}

#[gpui_kit::test]
fn stopping_during_feedback_confirmation_keeps_escape_in_the_dialog(cx: &mut TestAppContext) {
    stop_during_confirmation(cx, false);
}

#[gpui_kit::test]
fn stopping_during_feedback_confirmation_with_the_keyboard(cx: &mut TestAppContext) {
    stop_during_confirmation(cx, true);
}

fn stop_during_confirmation(cx: &mut TestAppContext, keyboard: bool) {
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
    click(&mut v, "task-cancel-feedback");
    assert!(v.debug_bounds("task-confirm").is_some());
    if keyboard {
        stop_from_keyboard(&mut v);
    } else {
        click(&mut v, "task-stop");
    }
    assert!(sender.is_closed());
    v.simulate_keystrokes("escape");
    v.run_until_parked();
    check_draft(&mut v, true);
}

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
    assert!(v.debug_bounds("task-back-board").is_some());
    assert_eq!(TaskStore::load(&*ports, root).unwrap(), board);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
