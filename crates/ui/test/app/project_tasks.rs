use super::*;

#[path = "kanban.rs"]
mod kanban;

#[path = "project_rooms.rs"]
mod rooms;
pub(super) use magenta_core::project_tasks::TaskBoard;
use magenta_core::project_tasks::{BoardError, Change, TaskStore};
use std::path::Path;

impl TaskStore for TestPorts {
    fn load(&self, project: &Path) -> Result<TaskBoard, BoardError> {
        if self.fail_task_load.load(Ordering::SeqCst) {
            return Err(BoardError::Read);
        }
        Ok(self
            .task_boards
            .lock()
            .get(project)
            .cloned()
            .unwrap_or_default())
    }

    fn update(&self, project: &Path, change: Change) -> Result<TaskBoard, BoardError> {
        if self.fail_task_save.load(Ordering::SeqCst) {
            return Err(BoardError::Write);
        }
        let mut boards = self.task_boards.lock();
        let board = boards.entry(project.to_owned()).or_default();
        board.apply(change)?;
        let result = board.clone();
        drop(boards);
        Ok(result)
    }
}

use super::{quick_open::setup_files, reuse_prompt::click};
use futures_channel::mpsc;
use gpui_kit::VisualTestContext;
use magenta_core::project_tasks::Stage;

fn connected() -> Arc<TestPorts> {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports
        .models
        .lock()
        .extend([model("first"), model("second")]);
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    ports
}

fn response(text: &str) -> GenerationStream {
    Box::pin(futures_util::stream::iter([
        Ok(GenerationEvent::TextDeltaWithPhase {
            delta: "Private progress".into(),
            phase: AssistantTextPhase::Commentary,
        }),
        Ok(GenerationEvent::TextDelta(text.into())),
        Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))),
    ]))
}

fn stage(ports: &TestPorts) -> Stage {
    TaskStore::load(ports, Path::new("/test-project"))
        .unwrap()
        .tasks()[0]
        .stage()
}

fn create(visual: &mut VisualTestContext) {
    visual.simulate_keystrokes("f1");
    visual.simulate_input("Project tasks");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("task-input").is_some());
    visual.simulate_input("Add CRUD with tests");
    visual.run_until_parked();
    click(visual, "task-save");
}

#[gpui_kit::test]
fn task_assignments_are_independent_and_keyboard_accessible(cx: &mut TestAppContext) {
    use gpui_kit::test::TestQueryExt as _;

    let ports = connected();
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    create(&mut visual);
    visual.update(|w, cx| {
        w.resize(size(px(420.), px(680.)));
        w.bounds_changed(cx);
    });
    visual.run_until_parked();
    for (role, model, replacement, keys) in [
        ("Planner", "first", "second", "down down down down enter"),
        ("Reviewer", "second", "first", "down down enter"),
    ] {
        let label = format!("{role} model and effort, {model} · Medium");
        for _ in 0..40 {
            if visual.update(|w, _| w.find_by_label(&label).focused() == Some(true)) {
                break;
            }
            visual.simulate_keystrokes("tab");
            visual.run_until_parked();
        }
        assert!(
            visual.update(|w, _| w.find_by_label(&label).focused() == Some(true)),
            "{label}"
        );
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        assert_eq!(
            visual.update(|w, _| w.find_by_label(&label).focused()),
            Some(true)
        );
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.simulate_keystrokes(keys);
        visual.run_until_parked();
        let changed = format!("{role} model and effort, {replacement} · High");
        assert!(
            visual.update(|w, _| w.try_find_by_label(&changed).is_some()),
            "{changed}"
        );
    }
    visual.update(|w, _| {
        w.find_by_label("Planner model and effort, second · High");
        w.find_by_label("Reviewer model and effort, first · High");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert_eq!(stage(&ports), Stage::NeedsPlan);
}

#[gpui_kit::test]
fn project_tasks_pass_completed_work_through_review_and_only_draft_after_approval(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    ports.streams.lock().extend([
        response("**Plan one**"),
        response("Check invalid titles."),
        response("Plan two"),
        response("Ready to test."),
    ]);
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Original draft");
    create(&mut visual);
    assert_eq!(stage(&ports), Stage::NeedsPlan);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    click(&mut visual, "task-run");
    assert_eq!(stage(&ports), Stage::NeedsDecision);
    let requests = ports.captured.lock().clone();
    assert_eq!(requests.len(), 2);
    assert_ne!(requests[0].generation.model, requests[1].generation.model);
    assert!(
        requests[0].messages[0]
            .content
            .contains("Add CRUD with tests")
    );
    assert!(requests[1].messages[0].content.contains("**Plan one**"));
    for request in requests {
        assert_eq!(request.messages.len(), 1);
        let message = &request.messages[0];
        assert!(message.attachments.is_empty() && message.command_id.is_none());
        for private in ["Original draft", "Private progress", "/test-project"] {
            assert!(!message.content.contains(private));
        }
    }
    click(&mut visual, "task-feedback");
    visual.simulate_input("Handle 400 errors");
    visual.run_until_parked();
    click(&mut visual, "task-save");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    click(&mut visual, "task-run");
    assert_eq!(stage(&ports), Stage::NeedsDecision);
    let revision = ports.captured.lock()[2].messages[0].content.clone();
    assert!(revision.contains("Handle 400 errors") && revision.contains("Check invalid titles."));
    click(&mut visual, "task-previous");
    assert!(visual.debug_bounds("task-approve").is_none());
    click(&mut visual, "task-latest");
    click(&mut visual, "task-approve");
    assert_eq!(stage(&ports), Stage::Approved);
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Original draft"
        );
    });
    click(&mut visual, "task-draft");
    view.read_with(cx, |main, app| {
        assert!(main.project_tasks.is_none());
        let draft = main.tab.composer.read(app).prompt_text(app);
        assert!(draft.starts_with("Original draft"));
        assert!(draft.contains("Plan two") && draft.contains("Handle 400 errors"));
        assert!(!draft.contains("Plan one") && !draft.contains("Ready to test."));
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 4);
}

#[gpui_kit::test]
fn project_tasks_checkpoint_before_handoff_and_retry_only_the_interrupted_stage(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().extend([
        response("Working plan"),
        Box::pin(stream),
        response("Checked"),
    ]);
    let (window, view) = setup_files(cx, &ports);
    view.update(cx, |main, cx| {
        main.tab.workbench_open = true;
        cx.notify();
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "workbench-project-tasks");
    visual.simulate_input("Repair rendering");
    visual.run_until_parked();
    click(&mut visual, "task-save");
    ports.fail_task_save.store(true, Ordering::SeqCst);
    click(&mut visual, "task-run");
    assert_eq!(stage(&ports), Stage::NeedsPlan);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    assert!(visual.debug_bounds("task-error").is_some());
    ports.fail_task_save.store(false, Ordering::SeqCst);
    click(&mut visual, "task-retry-save");
    assert_eq!(stage(&ports), Stage::NeedsReview);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    click(&mut visual, "task-run");
    sender
        .unbounded_send(Ok(GenerationEvent::TextDelta("Partial".into())))
        .unwrap();
    visual.run_until_parked();
    click(&mut visual, "task-stop");
    assert!(sender.is_closed());
    assert_eq!(stage(&ports), Stage::NeedsReview);
    click(&mut visual, "task-close");
    click(&mut visual, "workbench-project-tasks");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    click(&mut visual, "task-run");
    assert_eq!(stage(&ports), Stage::NeedsDecision);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 3);
    let message = ports.captured.lock()[2].messages[0].content.clone();
    assert!(message.contains("Working plan") && !message.contains("Partial"));
}

#[gpui_kit::test]
fn project_tasks_reject_partial_plans_and_confirm_discard_and_delete(cx: &mut TestAppContext) {
    let ports = connected();
    ports
        .streams
        .lock()
        .push_back(Box::pin(futures_util::stream::iter([
            Ok(GenerationEvent::TextDelta("Incomplete".into())),
            Ok(GenerationEvent::Completed(GenerationOutcome::new(
                FinishReason::Length,
                None,
            ))),
        ])));
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    create(&mut visual);
    click(&mut visual, "task-run");
    assert_eq!(stage(&ports), Stage::NeedsPlan);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    click(&mut visual, "task-new");
    visual.simulate_input("Unfinished brief");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    click(&mut visual, "task-cancel");
    click(&mut visual, "task-item-1");
    click(&mut visual, "task-confirm");
    click(&mut visual, "task-delete");
    assert_eq!(stage(&ports), Stage::NeedsPlan);
    click(&mut visual, "task-confirm");
    assert_eq!(
        TaskStore::load(ports.as_ref(), Path::new("/test-project"))
            .unwrap()
            .tasks(),
        []
    );
    assert!(visual.debug_bounds("task-input").is_some());
}

#[gpui_kit::test]
fn project_tasks_disconnect_cancels_the_planner_and_remaining_authorization(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    create(&mut visual);
    click(&mut visual, "task-run");
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.run_account_action(super::super::AccountAction::Disconnect, window, cx);
            });
        })
        .unwrap();
    visual.run_until_parked();
    assert!(sender.is_closed());
    assert_eq!(stage(&ports), Stage::NeedsPlan);
    assert!(visual.debug_bounds("task-run").is_none());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
}

#[gpui_kit::test]
fn project_tasks_never_send_a_review_over_budget_or_fall_back_to_the_planner(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    ports.models.lock()[1].limits = GenerationLimits {
        context_window_tokens: 100,
        max_output_tokens: 75,
    };
    ports
        .streams
        .lock()
        .push_back(response("A safe checkpoint"));
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    create(&mut visual);
    click(&mut visual, "task-run");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 1);
    assert_eq!(stage(&ports), Stage::NeedsReview);
    assert!(visual.debug_bounds("task-error").is_some());
}

#[gpui_kit::test]
fn project_tasks_never_append_to_a_different_project(cx: &mut TestAppContext) {
    let ports = connected();
    ports
        .streams
        .lock()
        .extend([response("Plan"), response("Review")]);
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Original draft");
    create(&mut visual);
    click(&mut visual, "task-run");
    click(&mut visual, "task-approve");
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let other = main.project_for_history("/another/test-project".into(), cx);
                main.set_project(Some(other), window, cx);
            });
        })
        .unwrap();
    visual.run_until_parked();
    click(&mut visual, "task-draft");
    assert!(visual.debug_bounds("task-error").is_some());
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Original draft"
        );
    });
}

#[gpui_kit::test]
fn project_tasks_background_handoff_keeps_focus_in_other_work(cx: &mut TestAppContext) {
    let ports = connected();
    let (sender, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    ports.streams.lock().push_back(response("No blockers"));
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    create(&mut visual);
    click(&mut visual, "task-run");
    click(&mut visual, "task-minimize");
    assert!(visual.debug_bounds("project-tasks").is_none());
    assert!(visual.debug_bounds("task-restore").is_some());
    visual.simulate_keystrokes("ctrl-t");
    visual.run_until_parked();
    visual.simulate_input("Still typing");
    sender
        .unbounded_send(Ok(GenerationEvent::TextDelta("Background plan".into())))
        .unwrap();
    sender
        .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))))
        .unwrap();
    visual.run_until_parked();
    assert_eq!(stage(&ports), Stage::NeedsDecision);
    visual.simulate_input(" here");
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Still typing here"
        );
    });
    let request = ports.captured.lock()[1].messages[0].content.clone();
    assert!(request.contains("Background plan"));
    assert!(!request.contains("Still typing"));
    click(&mut visual, "task-restore");
    assert!(visual.debug_bounds("task-approve").is_some());
    click(&mut visual, "task-approve");
    click(&mut visual, "task-draft");
    view.read_with(cx, |main, app| {
        let draft = main.tab.composer.read(app).prompt_text(app);
        assert!(draft.contains("Background plan") && !draft.contains("Still typing"));
    });
}

#[gpui_kit::test]
fn handoff_previews_clipboard_text_before_creating_a_local_task(cx: &mut TestAppContext) {
    let ports = connected();
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    create(&mut visual);
    click(&mut visual, "task-handoff");
    assert!(visual.debug_bounds("task-handoff-preview").is_some());
    click(&mut visual, "task-packet-confirm");
    click(&mut visual, "task-import");
    assert!(visual.debug_bounds("task-error").is_some());
    click(&mut visual, "task-delete");
    click(&mut visual, "task-confirm");
    click(&mut visual, "task-import");
    assert!(visual.debug_bounds("task-handoff-preview").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("task-input").is_some());
    assert!(
        ports
            .task_boards
            .lock()
            .values()
            .all(|board| board.tasks().is_empty())
    );
    click(&mut visual, "task-import");
    click(&mut visual, "task-packet-confirm");
    assert_eq!(stage(&ports), Stage::NeedsPlan);
    assert!(visual.debug_bounds("task-run").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

fn wait_for_queue(visual: &mut VisualTestContext) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        visual.run_until_parked();
        if visual.debug_bounds("queue-progress").is_none() {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "queue did not finish saving"
        );
        std::thread::yield_now();
    }
    assert!(visual.debug_bounds("queue-error").is_none());
}

#[gpui_kit::test]
fn project_tasks_queue_allows_approved_work_and_blocks_a_dependent_item(cx: &mut TestAppContext) {
    let ports = connected();
    ports
        .streams
        .lock()
        .extend([response("Split API and client."), response("Agreed.")]);
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    create(&mut visual);
    assert!(visual.debug_bounds("task-queue").is_none());
    click(&mut visual, "task-run");
    click(&mut visual, "task-approve");
    // The queue writes through smol's blocking I/O pool, which wakes GPUI
    // from a worker thread. The wait below still bounds every operation.
    cx.executor().allow_parking();
    click(&mut visual, "task-queue");
    let queue = cx.update(|cx| view.read(cx).task_queue_windows[0].window);
    let mut visual = VisualTestContext::from_window(queue.into(), cx);
    wait_for_queue(&mut visual);
    for title in ["API", "Client"] {
        click(&mut visual, "queue-add-item");
        visual.simulate_input(title);
        click(&mut visual, "queue-instructions");
        visual.simulate_input("Cover both error and success responses");
        if title == "Client" {
            click(&mut visual, "queue-prerequisite-1");
        }
        click(&mut visual, "queue-save-item");
        wait_for_queue(&mut visual);
    }
    let board = TaskStore::load(ports.as_ref(), Path::new("/test-project")).unwrap();
    let queue = board.tasks()[0].queue();
    assert_eq!(queue.items().len(), 2);
    assert_eq!(queue.items()[0].definition().title, "API");
    assert!(queue.items()[1].definition().prerequisites.contains(&1));
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
}

#[cfg(unix)]
#[gpui_kit::test]
fn approved_task_prefills_a_local_agent_review_without_touching_the_chat(cx: &mut TestAppContext) {
    let ports = connected();
    ports.streams.lock().extend([
        response("Implement an endpoint"),
        response("Audit this privately"),
    ]);
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Original draft");
    create(&mut visual);
    click(&mut visual, "task-run");
    assert!(visual.debug_bounds("task-agent").is_none());
    click(&mut visual, "task-approve");
    click(&mut visual, "task-agent");
    let agent = visual.debug_bounds("coding-agents").unwrap();
    let inspector = visual.debug_bounds("project-tasks").unwrap();
    assert!(agent.right() <= inspector.left() + px(1.));
    view.read_with(cx, |main, app| {
        let (folder, draft) = main.test_launch_draft(app).unwrap();
        assert_eq!(folder, Path::new("/test-project"));
        assert!(draft.contains("Implement an endpoint"));
        assert!(!draft.contains("Audit this privately"));
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Original draft"
        );
        assert!(main.coding_agents.rows().next().is_none());
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
}
