//! Native previews use fictional tasks and a disposable loopback room.
use super::*;
use magenta_core::project_tasks::{Change, Contribution, Step, TaskStore};
use std::path::Path;

fn sample(store: &dyn TaskStore, root: &Path) {
    let output = |text: &str, effort| Contribution {
        generation: GenerationConfig::new(
            ProviderId::new("openai"),
            ModelId::new("gpt-6.1-terra"),
            effort,
        ),
        text: text.into(),
    };
    let add = |brief: &str, steps: Vec<Step>| {
        let mut board = store.update(root, Change::Create(brief.into())).unwrap();
        for step in steps {
            let version = board.tasks().last().unwrap().version();
            board = store.update(root, Change::Append(version, step)).unwrap();
        }
    };
    add(
        "Document the API",
        vec![
            Step::Plan(output(
                "List each route with an example request.",
                EffortLevel::Medium,
            )),
            Step::Review(output("Include the 404 response.", EffortLevel::High)),
            Step::Approve,
        ],
    );
    add("Add a health check", vec![]);
    add(
        "Cover invalid request bodies",
        vec![Step::Plan(output(
            "Test invalid JSON and empty titles.",
            EffortLevel::Medium,
        ))],
    );
    add(
        "Add task updates to the Hono API",
        vec![
            Step::Plan(output(
                "Add a `PATCH /tasks/:id` handler in `src/app.js`.\n\n1. Check that the task exists. Return **404** for an unknown ID.\n2. Validate the title and completion flag before changing the stored task.\n3. Return the updated task and test both partial and invalid updates.",
                EffortLevel::Medium,
            )),
            Step::Review(output(
                "The plan covers validation. Add a regression test for **partial writes**.\n\nSend a valid title with an invalid `completed` value. Expect a **400** response, then fetch the task and verify both fields are unchanged.",
                EffortLevel::High,
            )),
        ],
    );
}

#[test]
#[ignore = "Exports project task previews with the native GPU renderer"]
fn export_project_task_previews() {
    for (appearance, size, name) in [
        (AppearanceMode::Dark, (1280., 830.), "dark"),
        (AppearanceMode::Light, (420., 680.), "compact"),
    ] {
        let (mut cx, handle, view) = preview(appearance, size, false);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                let root = PathBuf::from("/workspace/hono-crud");
                sample(main.task_store.as_ref(), &root);
                let project = main.project_for_history(root, cx);
                main.set_project(Some(project), window, cx);
                main.tab.workbench_open = true;
                main.open_project_tasks(window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-project-tasks"));
        let actions = if name == "dark" {
            // The split panel uses a task picker. Expand it to show the list.
            cx.update_window(handle.into(), |_, w, cx| w.click("dock-expand", cx))
                .unwrap();
            save(&mut cx, handle, "dark-project-tasks-expanded");
            ["task-item-2", "task-new"]
        } else {
            ["task-feedback", "task-cancel-feedback"]
        };
        for id in actions {
            cx.update_window(handle.into(), |_, window, cx| {
                if id == "task-item-2" {
                    window.click(("task-item", 2_usize), cx);
                } else {
                    window.click(id, cx);
                }
            })
            .unwrap();
            save(&mut cx, handle, &format!("{name}-{id}"));
        }
    }
}

#[test]
#[ignore = "Exports task model and effort menus without running either agent"]
fn export_assignment_previews() {
    for (appearance, size, name) in [
        (AppearanceMode::Dark, (1280., 830.), "dark"),
        (AppearanceMode::Light, (420., 680.), "compact"),
    ] {
        let (mut cx, handle, view) = preview_with(appearance, size, false, |ports| {
            ports.models.lock().push(model("luna"));
        });
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                let root = PathBuf::from("/workspace/hono-crud");
                main.task_store
                    .as_ref()
                    .update(&root, Change::Create("Add a health check".into()))
                    .unwrap();
                let project = main.project_for_history(root, cx);
                main.set_project(Some(project), window, cx);
                main.open_project_tasks(window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-assignment"));
        for role in ["task-planner", "task-reviewer"] {
            cx.update_window(handle.into(), |_, window, cx| window.click(role, cx))
                .unwrap();
            save(&mut cx, handle, &format!("{name}-{role}"));
            cx.update_window(handle.into(), |_, window, cx| window.press("escape", cx))
                .unwrap();
            cx.run_until_parked();
        }
    }
}

fn sample_with_queue(
    store: &dyn TaskStore,
    project: &Path,
) -> magenta_core::project_tasks::TaskBoard {
    use magenta_core::task_queue::{Change as QueueChange, Definition};
    sample(store, project);
    let mut board = store.load(project).unwrap();
    for (index, title) in ["Document task routes", "Review examples"]
        .into_iter()
        .enumerate()
    {
        let work = Definition {
            title: title.into(),
            instructions: "Cover an invalid ID and verify the response code.".into(),
            prerequisites: (1..=u64::try_from(index).unwrap()).collect(),
        };
        board = store
            .update(
                project,
                Change::Queue(board.tasks()[0].version(), QueueChange::Add(work)),
            )
            .unwrap();
    }

    board
}

#[test]
#[ignore = "Exports the native project Kanban, its detail and narrow layout"]
fn export_kanban_previews() {
    for (appearance, name) in [
        (AppearanceMode::Dark, "dark"),
        (AppearanceMode::Light, "light"),
    ] {
        let (mut cx, handle, view) = preview(appearance, (1280., 830.), false);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                let root = PathBuf::from("/workspace/hono-crud");
                sample_with_queue(main.task_store.as_ref(), &root);
                let project = main.project_for_history(root, cx);
                main.set_project(Some(project), window, cx);
                main.tab.workbench_open = true;
                main.open_project_tasks(window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-task-list"));
        cx.update_window(handle.into(), |_, window, cx| {
            window.click("task-board", cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-kanban"));
        cx.update_window(handle.into(), |_, w, cx| w.click("dock-expand", cx))
            .unwrap();
        save(&mut cx, handle, &format!("{name}-kanban-expanded"));
        cx.update_window(handle.into(), |_, w, cx| w.click("dock-expand", cx))
            .unwrap();
        save(&mut cx, handle, &format!("{name}-kanban-restored"));
        cx.update_window(handle.into(), |_, window, cx| {
            let key = gpui_kit::Keystroke::parse_with_os("enter", cx.platform_info().os).unwrap();
            window.dispatch_keystroke(key, cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-kanban-detail"));
        cx.update_window(handle.into(), |_, window, cx| {
            window.click("task-back-board", cx);
            window.resize(size(px(420.), px(680.)));
            window.bounds_changed(cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-kanban-compact"));
        cx.update_window(handle.into(), |_, window, cx| {
            window.resize(size(px(360.), px(600.)));
            window.bounds_changed(cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-kanban-narrow"));
    }
}

#[test]
#[ignore = "Renders a disposable local room and build queue over loopback"]
fn export_project_collaboration_previews() {
    use magenta_application::rooms::{RoomBinding, RoomHost};
    let (mut cx, handle, view) = preview(AppearanceMode::Dark, (1240., 840.), false);
    let dir = tempfile::tempdir().unwrap();
    let profile = dir.path().join("profile");
    let project = dir.path().join("hono");
    std::fs::create_dir(&project).unwrap();
    let (host, owner) = RoomHost::create(&profile, "Hono API", "Morgan").unwrap();
    RoomBinding {
        credentials: owner.credentials().clone(),
        host: true,
    }
    .save(&profile, &project)
    .unwrap();
    let (queue, room) = cx
        .update_window(handle.into(), |_, window, cx| {
            crate::set_project_room_profile(profile, cx);
            view.update(cx, |main, cx| {
                let store = main.task_store.clone();
                let board = sample_with_queue(store.as_ref(), &project);
                share_preview(&owner, &board);
                drop(host);
                main.open_task_queue(project.clone(), board.tasks()[0].clone(), window, cx);
                main.launch_room(project.clone(), cx).unwrap();
                (
                    main.task_queue_windows[0].window,
                    crate::app::rooms::window_for(&project, cx),
                )
            })
        })
        .unwrap();
    save(&mut cx, queue, "dark-build-queue");
    save(&mut cx, room, "dark-room-lobby");
    for (id, name) in [
        ("room-resume", "tasks"),
        ("room-review", "review"),
        ("room-file-0", "diff"),
        ("room-people", "people"),
    ] {
        cx.update_window(room.into(), |_, window, cx| window.click(id, cx))
            .unwrap();
        save(&mut cx, room, &format!("dark-room-{name}"));
    }
    cx.update_window(room.into(), |_, window, cx| window.click("room-leave", cx))
        .unwrap();
    cx.run_until_parked();
}

fn share_preview(
    owner: &magenta_application::rooms::RoomClient,
    board: &magenta_core::project_tasks::TaskBoard,
) {
    use magenta_application::rooms::{LineRange, RoomAction, RoomClient, RoomRole, SharedDiff};
    use magenta_core::handoff::Packet;
    let reviewer = RoomClient::join(
        owner.credentials().endpoint,
        &owner.invite(RoomRole::Reviewer).unwrap(),
        "Alex",
    )
    .unwrap();
    for task in board.tasks() {
        let packet = Packet::from_task(task).unwrap();
        owner
            .send(RoomAction::PublishTask {
                task_id: packet.task_id().into(),
                revision_id: packet.revision_id().into(),
                packet: packet.encode().unwrap(),
            })
            .unwrap();
    }
    let task_id = board.tasks().last().unwrap().portable_id();
    let diff=SharedDiff{
        task_id:task_id.into(),path:"src/app.js".into(),version:"5d7349b8".into(),
        text:"@@ -6,3 +6,6 @@\n const tasks = new Map();\n+app.patch('/tasks/:id', async c => {\n+  const task = tasks.get(c.req.param('id'));\n+  if (!task) return c.notFound();\n+  return c.json(task);\n+});".into(),
    };
    owner
        .send(RoomAction::PublishDiff {
            diff: diff.clone(),
            expected_version: None,
        })
        .unwrap();
    reviewer.send(RoomAction::AddFinding{task_id:task_id.into(),path:diff.path,version:diff.version,range:LineRange{start:4,end:6},agent:None,text:"Validate the request before changing the task. Can we cover a missing title in a regression test?".into()}).unwrap();
}

#[test]
#[ignore = "Render an isolated PTY beside the native board"]
fn export_agent_workspace_previews() {
    use std::time::{Duration, Instant};
    for (appearance, name) in [
        (AppearanceMode::Dark, "dark"),
        (AppearanceMode::Light, "light"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("hono-crud");
        std::fs::create_dir(&folder).unwrap();
        let (mut cx, handle, view) = preview(appearance, (1500., 880.), false);
        cx.update(|cx| crate::settings::update(|s| s.reduce_motion = true, cx));
        cx.update_window(handle.into(), |_, w, cx| {
            view.update(cx, |main, cx| {
                sample_with_queue(main.task_store.as_ref(), &folder);
                let project = main.project_for_history(folder.clone(), cx);
                main.set_project(Some(project), w, cx);
                main.open_kanban(w, cx);
                main.review_test_agent(&folder, true, w, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-review-board"));
        cx.allow_parking();
        cx.update_window(handle.into(), |_, w, cx| w.click("agent-confirm", cx))
            .unwrap();
        let start = Instant::now();
        while !view.read_with(&cx, |main, _| {
            main.test_agent_output()
                .is_some_and(|s| s.contains("Ready"))
        }) {
            assert!(start.elapsed() < Duration::from_secs(30));
            cx.advance_clock(Duration::from_millis(30));
            cx.run_until_parked();
            std::thread::sleep(Duration::from_millis(15));
        }
        save(&mut cx, handle, &format!("{name}-terminal-board"));
        cx.update_window(handle.into(), |_, w, cx| w.click("agent-show-chat", cx))
            .unwrap();
        save(&mut cx, handle, &format!("{name}-chat-board"));
    }
}
