use super::*;
use magenta_core::{
    WorktreeCreation, WorktreeHead,
    project_tasks::{Change, Contribution, Step, TaskStore},
    task_queue::{Change as Build, Claim, Definition, Review},
};
use std::path::Path;

pub(super) fn seed(store: &dyn TaskStore, root: &Path) {
    let output = |text: &str, effort| Contribution {
        generation: GenerationConfig::new(
            ProviderId::new("openai"),
            ModelId::new("gpt-6.1-terra"),
            effort,
        ),
        text: text.into(),
    };
    let plan = |s| Step::Plan(output(s, EffortLevel::Medium));
    let revise = |s| Step::Review(output(s, EffortLevel::High));
    let add = |brief: &str, steps: Vec<Step>| {
        let mut result = store.update(root, Change::Create(brief.into())).unwrap();
        for step in steps {
            let v = result.tasks().last().unwrap().version();
            result = store.update(root, Change::Append(v, step)).unwrap();
        }
    };
    add(
        "Document the API",
        vec![
            plan("List each route and its possible errors."),
            revise("Include a 404 example."),
            Step::Approve,
        ],
    );
    add("Add a health check\nGET /health", vec![]);
    add(
        "Cover invalid request bodies\nPOST /tasks",
        vec![plan("Check malformed requests.")],
    );
    let before = "01    Look up the task — Read the task by ID in src/app.js. Return 404 if it doesn't exist.\n02    Validate every supplied field — Check title and done before updating the task.\n03    Save the changes together — Keep omitted fields intact and return the updated task with status 200.";
    let next = format!(
        "{before}\n04    Test for partial writes — Send one valid and one invalid field, then verify that neither value changed.\n## Proposed regression test\nBefore           {{ \"title\": \"Read\",   \"done\": false }}\nPATCH /tasks/7   {{ \"title\": \"Walk\",   \"done\": \"yes\" }}   Expect 400\nGET /tasks/7     {{ \"title\": \"Read\",   \"done\": false }}   Expect 200"
    );
    add(
        "Add task updates\nPATCH /tasks/:id",
        vec![
            plan(before),
            revise(
                "The plan checks invalid values, but it needs a test for partial writes. A bad done value could still leave a new title in the database.",
            ),
            Step::RequestChanges("Add a partial-write test.".into()),
            Step::Plan(output(&next, EffortLevel::Medium)),
            revise(
                "Step 4 checks that a rejected update leaves the original title and status intact.",
            ),
        ],
    );
    add(
        "Trace requests by ID",
        vec![
            plan("Record the request ID in logs."),
            revise("Ready."),
            Step::Approve,
        ],
    );
    add(
        "Filter completed tasks\nGET /tasks?done=true",
        vec![plan("Validate the query parameter.")],
    );
    add(
        "Paginate the task list\nGET /tasks?cursor=42",
        vec![
            plan("Limit each page."),
            revise("Add a cursor."),
            Step::RequestChanges("Use a stable cursor.".into()),
        ],
    );
    seed_queue(store, root);
}

fn seed_queue(store: &dyn TaskStore, root: &Path) {
    let mut board = store.load(root).unwrap();
    for i in [0, 4] {
        let n = if i == 0 { 2 } else { 3 };
        for k in 0..n {
            let work = Definition {
                title: format!("Part {}", k + 1),
                instructions: "Verify each response code.".into(),
                prerequisites: (1..=k).collect(),
            };
            let mut change = |op: Build| {
                board = store
                    .update(root, Change::Queue(board.tasks()[i].version(), op))
                    .unwrap();
            };
            change(Build::Add(work));
            if i == 0 || k == 2 {
                continue;
            }
            let head = WorktreeHead {
                branch: Some("main".into()),
                oid: "a".repeat(40),
            };
            let claim = Claim {
                claimant: "Robin".into(),
                claimed_at_ms: 1,
                worktree: WorktreeCreation {
                    root: root.into(),
                    branch: format!("magenta/part-{k}"),
                    destination: root.with_file_name(format!("build-{k}")),
                    head: head.clone(),
                },
            };
            for stage in 0..6 {
                let task = &board.tasks()[i];
                let v = task.queue().item(k + 1).unwrap().version();
                let op = match stage {
                    0 => Build::Claim(v, claim.clone()),
                    1 => Build::WorktreeReady(v),
                    2 => Build::Submit(
                        v,
                        Review {
                            tip: "b".repeat(40),
                            paths: ["src/app.js".into()].into(),
                            test: None,
                        },
                    ),
                    3 => Build::RecordTest(
                        v,
                        magenta_core::task_queue::TestResult {
                            command: "node --test".into(),
                            outcome: magenta_core::task_queue::TestOutcome::Passed,
                            notes: "Synthetic board history".into(),
                        },
                    ),
                    4 => Build::Approve(v, head.clone()),
                    _ => Build::Integrate(v, "c".repeat(40)),
                };
                board = store
                    .update(root, Change::Queue(task.version(), op))
                    .unwrap();
            }
        }
    }
}

fn board_chat(cx: &mut HeadlessAppContext, v: &Entity<MainView>) {
    load_titled_turns(
        cx,
        v,
        "Validate task titles",
        &[
            (
                MessageRole::User,
                "What’s left before we can update a task?",
            ),
            (
                MessageRole::Assistant,
                "Task #4 is ready for your decision. The reviewer checked the new partial-write test in revision 2.",
            ),
            (MessageRole::User, "Does approval start a build?"),
            (
                MessageRole::Assistant,
                "No. Approval saves the plan. You choose when to start a build.",
            ),
        ],
    );
}

#[test]
#[ignore = "Native saved revisions and build queue, no agents launched"]
fn export_direction_b_task_previews() {
    for (theme, name) in [
        (AppearanceMode::Dark, "Magenta-B-13-Kanban"),
        (AppearanceMode::Light, "extra-light-kanban"),
    ] {
        let (finish, stream) = futures_channel::mpsc::unbounded();
        let mut count = None;
        let (mut cx, h, v) = preview_with(theme, (1600., 900.), false, |ports| {
            ports.streams.lock().clear();
            ports.streams.lock().push_back(Box::pin(stream));
            count = Some(ports.clone());
        });
        let ports = count.unwrap();
        board_chat(&mut cx, &v);
        cx.update_window(h.into(), |_, w, cx| {
            v.update(cx, |m, cx| {
                let root = PathBuf::from("/workspace/hono-crud");
                seed(m.task_store.as_ref(), &root);
                let mut row = summary(1, "Validate task titles");
                row.mode = magenta_core::ConversationMode::Agent;
                row.workspace_root = Some(root.clone());
                let project = m.project_for_history(root, cx);
                m.sidebar.update(cx, |side, cx| {
                    side.set_projects(vec![project.clone()], cx);
                    side.set_history(vec![row], cx);
                });
                m.set_project(Some(project), w, cx);
                m.tab.composer.update(cx, |c, cx| {
                    c.set_thread_active(true, cx);
                    c.insert_prompt("Can we also cover invalid titles?", w, cx);
                });
                m.open_kanban(w, cx);
            });
        })
        .unwrap();
        cx.run_until_parked();
        for key in ["right", "enter"] {
            cx.update_window(h.into(), |_, w, cx| {
                w.render_frame(cx);
                w.press(key, cx);
            })
            .unwrap();
            cx.run_until_parked();
        }
        for id in ["task-run", "task-back-board"] {
            cx.update_window(h.into(), |_, w, cx| {
                w.render_frame(cx);
                w.click(id, cx);
            })
            .unwrap();
            cx.run_until_parked();
        }
        for key in ["right", "enter"] {
            cx.update_window(h.into(), |_, w, cx| {
                w.render_frame(cx);
                w.press(key, cx);
            })
            .unwrap();
            cx.run_until_parked();
        }
        verify_board(&mut cx, h, &v, name);
        exercise_feedback(&mut cx, h, &ports, &finish, name.starts_with("Magenta"));
        assert_eq!(ports.requests.load(std::sync::atomic::Ordering::SeqCst), 1);
    }
}

fn verify_board(
    cx: &mut HeadlessAppContext,
    h: WindowHandle<Root>,
    v: &Entity<MainView>,
    name: &str,
) {
    let draft = |cx: &HeadlessAppContext| {
        v.read_with(cx, |m, cx| {
            let c = m.tab.composer.read(cx);
            (c.prompt_text(cx), c.prompt_selection(cx))
        })
    };
    let before = draft(cx);
    assert_eq!(before.0, "Can we also cover invalid titles?");
    let click = |cx: &mut HeadlessAppContext, id: &'static str| {
        cx.update_window(h.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click(id, cx);
        })
        .unwrap();
        cx.run_until_parked();
    };
    save(
        cx,
        h,
        if name.starts_with("Magenta") {
            "Board-dark"
        } else {
            "Board-light"
        },
    );
    click(cx, "chat-task-link");
    click(cx, "task-back-board");
    click(cx, "board-return");
    assert_eq!(before, draft(cx));
    click(cx, "dock-expand");
    save(cx, h, name);
    click(cx, "task-full-plan");
    if name.starts_with("Magenta") {
        save(cx, h, "Magenta-B-07-Task-Plan");
    } else {
        save(cx, h, "Plan-light");
    }
    click(cx, "task-previous");
    click(cx, "task-back-board");
    click(cx, "board-return");
    assert_eq!(before, draft(cx));
    click(cx, "review-plan");
    cx.update_window(h.into(), |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("task-approve").is_none());
    })
    .unwrap();
    click(cx, "task-next");
    assert_eq!(before, draft(cx));
}

fn exercise_feedback(
    cx: &mut HeadlessAppContext,
    h: WindowHandle<Root>,
    ports: &TestPorts,
    finish: &futures_channel::mpsc::UnboundedSender<
        Result<GenerationEvent, magenta_core::ProviderError>,
    >,
    first: bool,
) {
    let root = Path::new("/workspace/hono-crud");
    cx.update_window(h.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("task-feedback", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(h.into(), |_, w, cx| {
        w.render_frame(cx);
        w.input("Cover partial writes again", cx);
    })
    .unwrap();
    cx.run_until_parked();
    let complete = |cx: &mut HeadlessAppContext| {
        finish
            .unbounded_send(Ok(GenerationEvent::TextDelta("Review finished".into())))
            .unwrap();
        finish
            .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
                FinishReason::Stop,
                None,
            ))))
            .unwrap();
        cx.run_until_parked();
    };
    if first {
        complete(cx);
    }
    cx.update_window(h.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("task-save", cx);
    })
    .unwrap();
    cx.run_until_parked();
    if !first {
        complete(cx);
    }
    let board = TaskStore::load(ports, root).unwrap();
    let feedback = board.tasks().iter().find(|t| t.id() == 4).unwrap();
    let reviewing = board.tasks().iter().find(|t| t.id() == 6).unwrap();
    assert!(
        matches!(feedback.steps().last(), Some(Step::RequestChanges(text)) if text=="Cover partial writes again"),
        "{:?}",
        feedback.steps().last()
    );
    assert!(
        matches!(reviewing.steps().last(),Some(Step::Review(item)) if item.text=="Review finished")
    );
}
