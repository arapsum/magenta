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
        let input = w.find_by_label("What should change?");
        assert_eq!(input.value(), Some("Keep this draft"));
        assert_eq!(input.focused(), Some(true));
        assert_eq!(w.find("task-save").disabled().unwrap_or(false), !enabled);
    });
}

fn review_while_editing(cx: &mut TestAppContext, finish: Finish) {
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
    click(&mut v, "kanban-card-3");
    click(&mut v, "task-run");
    click(&mut v, "task-back-board");
    click(&mut v, "kanban-card-2");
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
            click(v, "task-cancel-feedback");
            assert!(v.update(|w, _| w.find("task-approve").disabled().unwrap_or(false)));
        }
        Finish::Stop => unreachable!(),
    }
}
