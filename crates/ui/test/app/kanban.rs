use super::*;
#[path = "kanban_recovery.rs"]
mod recovery;
use gpui_kit::test::TestQueryExt as _;
use magenta_core::project_tasks::{Contribution, Step};

#[test]
fn kanban_plan_paragraphs_preserve_unstructured_markdown_and_the_test_body() {
    let first = "01    Read — Check `id`.";
    let next = "02    Write — Apply **both** changes.";
    let test = "\n## Proposed regression test\n```js\nx()\ny()\n```";
    for tail in [
        "",
        test,
        "\n## Proposed regression test\nWe **start  here\nand end  here**",
    ] {
        let input = format!("{first}\n{next}{tail}");
        assert_eq!(
            crate::app::project_tasks::plan_markdown(&input),
            format!("{first}\n\n{next}{tail}")
        );
    }
    let cases = "POST /notes  Expect 201\nGET /notes   Expect 200";
    let input = format!("{first}\n## Proposed regression test\n{cases}");
    assert_eq!(
        crate::app::project_tasks::plan_markdown(&input),
        format!(
            "{first}\n\n**Proposed regression test** · Not run\n\nPOST /notes  Expect 201\n\nGET /notes   Expect 200"
        )
    );
    for input in [
        "a\nb",
        "01    Step — one\n03    Step — three",
        "```\n01    A — a\n02    B — b\n```",
    ] {
        assert_eq!(crate::app::project_tasks::plan_markdown(input), input);
    }
}

fn open(visual: &mut VisualTestContext) {
    visual.simulate_keystrokes("f1");
    visual.simulate_input("Kanban");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("project-tasks").is_some());
}

fn seed(ports: &TestPorts) {
    seed_with_text(ports, "A saved contribution");
}

fn seed_with_text(ports: &TestPorts, text: &str) {
    let root = Path::new("/test-project");
    let contribution = || Contribution {
        generation: GenerationConfig::new(
            ProviderId::new("openai"),
            ModelId::new("first"),
            magenta_core::EffortLevel::Medium,
        ),
        text: text.into(),
    };
    for count in (0..4).rev() {
        let mut board =
            TaskStore::update(ports, root, Change::Create(format!("Task {count}"))).unwrap();
        for step in [
            Step::Plan(contribution()),
            Step::Review(contribution()),
            Step::Approve,
        ]
        .into_iter()
        .take(count)
        {
            let version = board.tasks().last().unwrap().version();
            board = TaskStore::update(ports, root, Change::Append(version, step)).unwrap();
        }
    }
}

#[gpui_kit::test]
fn kanban_groups_saved_steps_and_traverses_cards_without_sending(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Keep this draft");
    open(&mut visual);
    click(&mut visual, "task-board");
    assert!(visual.debug_bounds("kanban-columns").is_some());
    for (card, lane) in [
        ("kanban-card-4", "kanban-lane-0"),
        ("kanban-card-3", "kanban-lane-1"),
        ("kanban-card-2", "kanban-lane-2"),
        ("kanban-card-1", "kanban-lane-3"),
    ] {
        let card = visual.debug_bounds(card).unwrap();
        let lane = visual.debug_bounds(lane).unwrap();
        assert!(lane.contains(&card.center()));
    }
    assert!(visual.debug_bounds("task-run").is_none());
    visual.simulate_keystrokes("right right enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-composer-surface").is_some());
    click(&mut visual, "review-plan");
    assert!(visual.debug_bounds("task-approve").is_some());
    click(&mut visual, "task-feedback");
    visual.simulate_input("Please test error cases");
    visual.run_until_parked();
    click(&mut visual, "task-back-board");
    assert!(visual.debug_bounds("task-confirm").is_some());
    click(&mut visual, "task-cancel");
    click(&mut visual, "task-save");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    let card = visual.debug_bounds("kanban-card-2").unwrap();
    assert!(
        visual
            .debug_bounds("kanban-lane-0")
            .unwrap()
            .contains(&card.center())
    );
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("task-previous").is_some());
    click(&mut visual, "task-back-board");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("project-tasks").is_none());
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep this draft"
        );
    });
    open(&mut visual);
    assert!(visual.debug_bounds("task-kanban").is_some());
    click(&mut visual, "task-list-view");
    assert!(visual.debug_bounds("task-list").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn kanban_expands_from_the_last_stage_without_clipping_the_first(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(1280.), px(830.)));
    visual.run_until_parked();
    open(&mut visual);
    click(&mut visual, "task-board");
    let fully_visible = |visual: &mut VisualTestContext, id: &'static str| {
        let viewport = visual.debug_bounds("kanban-columns").unwrap();
        let card = visual.debug_bounds(id).unwrap();
        assert!(
            card.left() >= viewport.left() && card.right() <= viewport.right(),
            "{id} at {card:?} clipped by {viewport:?}"
        );
    };
    click(&mut visual, "kanban-later");
    fully_visible(&mut visual, "kanban-card-1");
    click(&mut visual, "dock-expand");
    assert!(visual.debug_bounds("kanban-later").is_none());
    fully_visible(&mut visual, "kanban-card-4");
    fully_visible(&mut visual, "kanban-card-1");
    click(&mut visual, "dock-expand");
    click(&mut visual, "kanban-earlier");
    fully_visible(&mut visual, "kanban-card-4");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

fn check_detail_header(visual: &mut VisualTestContext, running: bool) {
    for width in [560., 559., 420., 344., 559., 560., 717., 833., 834.] {
        visual.simulate_resize(size(px(width), px(680.)));
        visual.run_until_parked();
        let back = visual.debug_bounds("task-back-board").unwrap();
        let names = [
            "task-detail-project",
            "task-compact-project",
            "task-header-project",
        ]
        .into_iter()
        .filter_map(|id| visual.debug_bounds(id))
        .collect::<Vec<_>>();
        assert_eq!(names.len(), 1, "project labels at {width} px");
        let panel = visual.debug_bounds("project-tasks").unwrap();
        assert!(names[0].left() >= back.right() && names[0].size.width > px(0.));
        assert!(names[0].right() <= panel.right());
        let run = visual.debug_bounds("task-running-indicator");
        assert_eq!(run.is_some(), running);
        if let Some(status) = run {
            assert!(status.left() >= names[0].right());
            assert!(status.right() <= panel.right());
            visual.update(|w, _| {
                for label in [
                    "Stop task #3",
                    "Request changes, task #2, revision 1",
                    "Approve plan, task #2, revision 1",
                ] {
                    w.find_by_label(label);
                }
            });
        }
    }
}

fn check_task_paging(visual: &mut VisualTestContext) {
    let button = visual.debug_bounds("task-approve").unwrap();
    let mut scroll = |key: &str| {
        visual.simulate_keystrokes(key);
        visual.run_until_parked();
        assert_eq!(visual.debug_bounds("task-approve"), Some(button));
        visual.debug_bounds("task-brief-title").unwrap().top()
    };
    let start = scroll("home");
    let page = scroll("pagedown");
    assert!(page < start);
    let end = scroll("end");
    assert!(end < page);
    assert!(scroll("pageup") > end);
    assert_eq!(scroll("home"), start);
}

#[gpui_kit::test]
fn kanban_keeps_reading_position_when_another_review_finishes(cx: &mut TestAppContext) {
    let ports = connected();
    seed_with_text(&ports, &"Inspect every change.\n\n".repeat(26));
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(420.), px(680.)));
    visual.run_until_parked();
    open(&mut visual);
    click(&mut visual, "task-menu");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    click(&mut visual, "kanban-card-3");
    click(&mut visual, "task-run");
    click(&mut visual, "task-back-board");
    click(&mut visual, "kanban-card-2");
    focus_part(&mut visual, "Task details");
    let top = visual.debug_bounds("task-brief-title").unwrap().top();
    visual.simulate_keystrokes("pagedown");
    visual.run_until_parked();
    let before = visual.debug_bounds("task-brief-title").unwrap().top();
    assert!(before < top);
    sender
        .unbounded_send(Ok(GenerationEvent::TextDelta("Review complete".into())))
        .unwrap();
    sender
        .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))))
        .unwrap();
    visual.run_until_parked();
    let board = TaskStore::load(&*ports, Path::new("/test-project")).unwrap();
    assert_eq!(board.tasks()[2].stage(), Stage::NeedsDecision);
    assert_eq!(
        visual.debug_bounds("task-brief-title").unwrap().top(),
        before
    );
    visual.update(|w, _| {
        assert_eq!(w.find_by_label("Task details").focused(), Some(true));
        assert!(
            w.find_by_label("Approve plan, task #2, revision 1")
                .visible()
        );
    });
}

fn focus_part(visual: &mut VisualTestContext, label: &str) {
    for _ in 0..24 {
        if visual.update(|w, _| w.find_by_label(label).focused()) == Some(true) {
            return;
        }
        visual.simulate_keystrokes("tab");
        visual.run_until_parked();
    }
    panic!("Tab did not reach {label}");
}

#[gpui_kit::test]
fn kanban_pages_both_review_columns_independently(cx: &mut TestAppContext) {
    let ports = connected();
    seed_with_text(&ports, &"One more review line.\n\n".repeat(48));
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(420.), px(680.)));
    visual.run_until_parked();
    open(&mut visual);
    click(&mut visual, "task-menu");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    click(&mut visual, "kanban-card-2");
    visual.simulate_resize(size(px(1600.), px(790.)));
    visual.run_until_parked();
    if visual.debug_bounds("project-tasks").unwrap().size.width < px(1260.) {
        click(&mut visual, "dock-expand");
    }
    assert!(visual.debug_bounds("task-review-inspector").is_some());
    let approve = visual.debug_bounds("task-approve").unwrap();
    let target = visual.debug_bounds("task-approval-target").unwrap();
    assert!(target.bottom() < approve.top());
    let title = |v: &mut VisualTestContext, key| v.debug_bounds(key).unwrap().top();
    let plan = title(&mut visual, "task-plan-heading");
    let review = title(&mut visual, "task-review-heading");
    for (name, id) in [
        ("Task plan", "task-plan-heading"),
        ("Reviewer feedback", "task-review-heading"),
    ] {
        focus_part(&mut visual, name);
        let start = title(&mut visual, id);
        visual.simulate_keystrokes("pagedown");
        visual.run_until_parked();
        let page = title(&mut visual, id);
        assert!(page < start);
        visual.simulate_keystrokes("end");
        visual.run_until_parked();
        assert!(title(&mut visual, id) < page);
        assert_eq!(visual.debug_bounds("task-approval-target"), Some(target));
        assert_eq!(visual.debug_bounds("task-approve"), Some(approve));
        if name == "Task plan" {
            assert_eq!(title(&mut visual, "task-review-heading"), review);
        } else {
            assert_eq!(title(&mut visual, "task-plan-heading"), plan);
        }
        visual.simulate_keystrokes("home");
        visual.run_until_parked();
        assert_eq!(title(&mut visual, id), start);
    }
    visual.simulate_resize(size(px(559.), px(680.)));
    visual.run_until_parked();
    assert_eq!(
        visual.update(|w, _| w.find_by_label("Task details").focused()),
        Some(true)
    );
    check_task_paging(&mut visual);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn kanban_keeps_decisions_separate_from_a_different_running_review(cx: &mut TestAppContext) {
    let ports = connected();
    seed_with_text(&ports, &"Inspect every change.\n\n".repeat(12));
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(420.), px(680.)));
    visual.run_until_parked();
    open(&mut visual);
    click(&mut visual, "task-menu");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    click(&mut visual, "kanban-card-3");
    click(&mut visual, "task-run");
    click(&mut visual, "task-back-board");
    click(&mut visual, "kanban-card-2");
    check_detail_header(&mut visual, true);
    visual.simulate_resize(size(px(559.), px(680.)));
    visual.run_until_parked();
    for label in [
        "Task details",
        "Stop task #3",
        "Request changes, task #2, revision 1",
        "Approve plan, task #2, revision 1",
    ] {
        focus_part(&mut visual, label);
        if label == "Task details" {
            check_task_paging(&mut visual);
        }
    }
    click(&mut visual, "task-feedback");
    visual.simulate_input("Check status");
    visual.run_until_parked();
    click(&mut visual, "task-back-board");
    assert!(visual.debug_bounds("task-confirm").is_some());
    visual.simulate_resize(size(px(420.), px(680.)));
    visual.run_until_parked();
    click(&mut visual, "task-cancel");
    assert!(visual.debug_bounds("task-confirm").is_none());
    visual.simulate_input(" and body");
    visual.run_until_parked();
    visual.update(|w, _| {
        let input = w.find_by_label("Feedback, task #2, revision 1");
        assert_eq!(input.focused(), Some(true));
        assert_eq!(input.value(), Some("Check status and body"));
    });
    click(&mut visual, "task-back-board");
    click(&mut visual, "task-confirm");
    assert!(visual.debug_bounds("task-kanban").is_some());
    visual.simulate_resize(size(px(1600.), px(900.)));
    visual.run_until_parked();
    if visual.debug_bounds("project-tasks").unwrap().size.width < px(1260.) {
        click(&mut visual, "dock-expand");
    }
    for height in [900., 789., 790., 680.] {
        visual.simulate_resize(size(px(1600.), px(height)));
        visual.run_until_parked();
        let panel = visual.debug_bounds("project-tasks").unwrap();
        assert!(panel.size.width >= px(1260.));
        visual.update(|w, _| {
            for label in ["Stop task #3", "Run in background"] {
                let action = w.find_by_label(label);
                assert!(action.visible(), "{label} at {height}");
                assert!(action.bounds().is_contained_within(&panel));
            }
        });
    }
    assert!(!sender.is_closed());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    click(&mut visual, "task-stop");
    assert!(sender.is_closed());
}

#[gpui_kit::test]
fn kanban_stacks_cards_and_keeps_the_selected_task_on_resize(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(1280.), px(830.)));
    visual.run_until_parked();
    open(&mut visual);
    click(&mut visual, "task-board");
    click(&mut visual, "kanban-later");
    click(&mut visual, "kanban-card-2");
    check_detail_header(&mut visual, false);
    visual.simulate_resize(size(px(420.), px(680.)));
    visual.run_until_parked();
    click(&mut visual, "task-back-board");
    assert!(visual.debug_bounds("kanban-stack").is_some());
    assert!(visual.debug_bounds("kanban-columns").is_none());
    click(&mut visual, "kanban-section-0");
    assert!(visual.debug_bounds("kanban-card-4").is_none());
    click(&mut visual, "kanban-card-2");
    assert!(visual.debug_bounds("task-approve").is_some());
    click(&mut visual, "task-back-board");
    visual.simulate_resize(size(px(1280.), px(830.)));
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("task-approve").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn kanban_keeps_the_focused_card_visible_across_long_columns_and_resizes(cx: &mut TestAppContext) {
    let ports = connected();
    let root = Path::new("/test-project");
    for index in 1..=16 {
        let brief = format!(
            "Task {index} — {}\nMore context for the planner",
            "An unusually long title ".repeat(6)
        );
        TaskStore::update(&*ports, root, Change::Create(brief)).unwrap();
    }
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    open(&mut visual);
    click(&mut visual, "task-board");
    visual.simulate_keystrokes("end");
    visual.run_until_parked();
    let lane = visual.debug_bounds("kanban-lane-0").unwrap();
    let oldest = visual.debug_bounds("kanban-card-1").unwrap();
    assert!(lane.contains(&oldest.center()));
    assert!(oldest.size.height < px(150.));
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    click(&mut visual, "task-back-board");
    visual.simulate_resize(size(px(420.), px(680.)));
    visual.run_until_parked();
    // Deliver the redraw requested once the stack has its own viewport.
    visual.update(|window, app| {
        window.simulate_next_frame(app);
    });
    visual.run_until_parked();
    let stack = visual.debug_bounds("kanban-stack").unwrap();
    let card = visual.debug_bounds("kanban-card-1").unwrap();
    assert!(stack.contains(&card.center()), "{card:?} outside {stack:?}");
    visual.simulate_keystrokes("home");
    visual.run_until_parked();
    assert!(stack.contains(&visual.debug_bounds("kanban-card-16").unwrap().center()));
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn kanban_layout_preference_follows_the_full_project_path(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let other = Path::new("/another/test-project");
    TaskStore::update(&*ports, other, Change::Create("Unrelated brief".into())).unwrap();
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    open(&mut visual);
    click(&mut visual, "task-board");
    for (root, board) in [(other, false), (Path::new("/test-project"), true)] {
        click(&mut visual, "task-close");
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| {
                    let project = main.project_for_history(root.into(), cx);
                    main.set_project(Some(project), window, cx);
                });
            })
            .unwrap();
        visual.run_until_parked();
        open(&mut visual);
        assert_eq!(visual.debug_bounds("task-kanban").is_some(), board);
        assert_eq!(visual.debug_bounds("task-list").is_some(), !board);
    }
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn kanban_compact_menu_and_feedback_work_at_phone_width(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    open(&mut visual);
    visual.simulate_resize(size(px(360.), px(600.)));
    visual.run_until_parked();
    click(&mut visual, "task-menu");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("kanban-stack").is_some());
    click(&mut visual, "kanban-card-2");
    click(&mut visual, "task-feedback");
    visual.simulate_input("Check the invalid ID response");
    visual.run_until_parked();
    click(&mut visual, "task-save");
    click(&mut visual, "task-back-board");
    let card = visual.debug_bounds("kanban-card-2").unwrap();
    let next = visual.debug_bounds("kanban-section-1").unwrap();
    assert!(card.center().y < next.center().y);
    click(&mut visual, "task-menu");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("kanban-stack").is_none());
    assert!(visual.debug_bounds("task-run").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn kanban_new_task_and_delete_round_trip_do_not_start_a_run(cx: &mut TestAppContext) {
    let ports = connected();
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    open(&mut visual);
    click(&mut visual, "task-board");
    click(&mut visual, "task-new");
    visual.simulate_input("Build a feature");
    visual.run_until_parked();
    click(&mut visual, "task-save");
    click(&mut visual, "task-back-board");
    click(&mut visual, "kanban-card-1");
    click(&mut visual, "task-delete");
    click(&mut visual, "task-confirm");
    assert!(visual.debug_bounds("task-kanban").is_some());
    assert!(visual.debug_bounds("kanban-card-1").is_none());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn kanban_reconciles_other_windows_by_id_when_returning_to_the_board(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(1280.), px(830.)));
    visual.run_until_parked();
    open(&mut visual);
    click(&mut visual, "task-board");
    click(&mut visual, "kanban-later");
    click(&mut visual, "kanban-card-2");
    let root = Path::new("/test-project");
    let decision = TaskStore::load(&*ports, root).unwrap().tasks()[1].version();
    let approved =
        TaskStore::update(&*ports, root, Change::Append(decision, Step::Approve)).unwrap();
    click(&mut visual, "task-back-board");
    let card = visual.debug_bounds("kanban-card-2").unwrap();
    assert!(
        visual
            .debug_bounds("kanban-lane-3")
            .unwrap()
            .contains(&card.center())
    );
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("task-queue").is_some());
    assert!(visual.debug_bounds("task-approve").is_none());
    click(&mut visual, "task-back-board");
    TaskStore::update(&*ports, root, Change::Delete(approved.tasks()[1].version())).unwrap();
    TaskStore::update(&*ports, root, Change::Create("Another brief".into())).unwrap();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| main.refresh_task_board(window, cx));
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("kanban-card-2").is_none());
    assert!(visual.debug_bounds("kanban-card-5").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn kanban_requires_an_explicit_return_to_a_background_task_in_another_folder(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    create(&mut visual);
    click(&mut visual, "task-run");
    click(&mut visual, "task-board");
    click(&mut visual, "task-minimize");
    visual.simulate_keystrokes("ctrl-t");
    visual.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let other = main.project_for_history("/another/test-project".into(), cx);
                main.set_project(Some(other), window, cx);
                main.open_project_tasks(window, cx);
            });
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("project-tasks").is_none());
    assert!(!sender.is_closed());
    click(&mut visual, "task-restore");
    assert!(visual.debug_bounds("task-stop").is_some());
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.finder_project(app).unwrap().1,
            Path::new("/test-project")
        );
    });
    click(&mut visual, "task-stop");
    assert!(sender.is_closed());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
}

#[gpui_kit::test]
fn kanban_keeps_a_running_pair_and_failed_save_attached_to_their_card(cx: &mut TestAppContext) {
    let ports = connected();
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    ports.streams.lock().push_back(response("No blockers"));
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    create(&mut visual);
    click(&mut visual, "task-run");
    click(&mut visual, "task-board");
    assert!(visual.debug_bounds("task-stop").is_some());
    click(&mut visual, "kanban-card-1");
    assert!(visual.debug_bounds("task-minimize").is_some());
    click(&mut visual, "task-back-board");
    ports.fail_task_save.store(true, Ordering::SeqCst);
    sender
        .unbounded_send(Ok(GenerationEvent::TextDelta("Plan".into())))
        .unwrap();
    sender
        .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))))
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("task-retry-save").is_some());
    click(&mut visual, "kanban-card-1");
    assert!(visual.debug_bounds("task-error").is_some());
    click(&mut visual, "task-back-board");
    ports.fail_task_save.store(false, Ordering::SeqCst);
    click(&mut visual, "task-retry-save");
    assert_eq!(stage(&ports), Stage::NeedsReview);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    click(&mut visual, "kanban-card-1");
    click(&mut visual, "task-run");
    click(&mut visual, "task-back-board");
    assert!(
        visual
            .debug_bounds("kanban-lane-2")
            .unwrap()
            .contains(&visual.debug_bounds("kanban-card-1").unwrap().center())
    );
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
}

#[gpui_kit::test]
fn dock_switches_tools_without_blocking_chat_or_losing_a_brief(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Keep the message");
    open(&mut visual);
    click(&mut visual, "task-new");
    visual.simulate_input("Keep this brief");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert!(!main.has_dialog());
        assert!(main.can_open_dialog(cx));
    });
    click(&mut visual, "dock-notes");
    assert!(visual.debug_bounds("working-notes").is_some());
    assert!(visual.debug_bounds("project-tasks").is_none());
    click(&mut visual, "workbench-files");
    assert!(visual.debug_bounds("agent-workbench").is_some());
    click(&mut visual, "task-restore");
    assert!(visual.debug_bounds("task-input").is_some());
    click(&mut visual, "task-save");
    let board = TaskStore::load(&*ports, Path::new("/test-project")).unwrap();
    assert_eq!(board.tasks().last().unwrap().brief(), "Keep this brief");
    click(&mut visual, "dock-expand");
    click(&mut visual, "dock-expand");
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep the message"
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn rail_separates_project_tasks_from_the_session_board(cx: &mut TestAppContext) {
    let ports = connected();
    seed(&ports);
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Follow up");
    visual.run_until_parked();
    click(&mut visual, "rail-tasks");
    assert!(view.read_with(cx, |m, _| m.visible_task_board().is_some()));
    assert!(visual.debug_bounds("kanban-card-1").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    click(&mut visual, "rail-sessions");
    view.read_with(cx, |m, cx| {
        assert!(m.session_board_is_open());
        assert_eq!(m.tab.composer.read(cx).prompt_text(cx), "Follow up");
    });
}
