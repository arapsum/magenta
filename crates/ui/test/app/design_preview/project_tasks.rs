//! Render the local board with fictitious task artifacts and no network calls.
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
