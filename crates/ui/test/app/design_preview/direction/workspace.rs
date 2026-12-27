use super::*;
mod identity;
mod inbox;
mod permission;
use gpui_kit::component::input::Position;
use gpui_kit::{Context, Window};
use magenta_core::{AgentApprovalRequest, AgentApprovalSubject, WorkspaceCommand};

const TITLE: &str = "Validate task titles";
const PROMPT: &str = "Where does the API reject blank task titles? Show me the handler.";
const EXPLAIN: &str = "POST /tasks trims the title first. If nothing remains, it returns 400 before it can add a task to the list.\n\n`src/app.js:22`\n\nExample request\n\n```json\n{\"title\": \"    \"}\n```\n\n400 · `{\"error\": \"Title required\"}`\n\nSee `test/tasks.test.js`.";
const SOURCE: &str = r#"import { Hono } from "hono";
import { tasks } from "./store.js";

const app = new Hono();

app.get("/", (c) => c.text("Tasks"));

app.get("/tasks/:id", (c) => {
  const id = c.req.param("id");
  const task = tasks.find((item) => item.id === id);
  return task ? c.json(task) : c.notFound();
});

app.get("/tasks", (c) => {
  return c.json(tasks);
});

app.post("/tasks", async (c) => {
  const body = await c.req.json();
  const title = typeof body?.title === "string"
    ? body.title.trim() : "";
  if (!title) {
    const error = "Title required";
    return c.json({ error }, 400);
  }

  const task = { id: crypto.randomUUID(), title, done: false };
  tasks.push(task);
  return c.json(task, 201);
});

export default app;
"#;
const TESTS: &str = r#"import test from "node:test";
import assert from "node:assert/strict";
import app from "../src/app.js";

test("rejects blank task titles", async () => {
  const response = await app.request("/tasks", {
    method: "POST",
    body: JSON.stringify({ title: "    " }),
  });
  assert.equal(response.status, 400);
});
"#;
const FILES: &[(&str, &str, &str)] = &[
    ("src/app.js", "javascript", SOURCE),
    ("src/index.js", "javascript", "import app from './app.js';"),
    ("src/store.js", "javascript", "export const tasks = [];"),
    ("test/tasks.test.js", "javascript", TESTS),
    ("package.json", "json", r#"{"type": "module"}"#),
    ("pnpm-lock.yaml", "yaml", ""),
    ("README.md", "markdown", "# Hono"),
];

pub(super) fn background(
    main: &mut MainView,
    root: &std::path::Path,
    id: u64,
    w: &Window,
    cx: &mut Context<'_, MainView>,
) -> MessageId {
    let mut job = workspace_review::pending_proposal(root.into(), None);
    job.conversation.title = TITLE.into();
    job.conversation.generation.model = magenta_core::ModelId::new("gpt-6.1-terra");
    job.conversation.id = ConversationId(id);
    job.user_message.id = MessageId(id * 2 - 1);
    job.user_message.conversation_id = job.conversation.id;
    job.user_message.content =
        "Check that the API rejects blank task titles. Leave the files as they are.".into();
    job.assistant_message.id = MessageId(id * 2);
    job.assistant_message.conversation_id = job.conversation.id;
    job.stream = Box::pin(futures_util::stream::pending());
    let message = main.response_runs.start_agent(job, w, cx);
    let run = main.response_runs.runs.get_mut(&message).unwrap();
    run.assistant.message.content =
        "Checking that POST /tasks rejects blank and whitespace-only titles.".into();
    run.assistant
        .message
        .assistant_trace
        .entries
        .push(AssistantTraceEntry {
            key: "validation".into(),
            sequence: 1,
            kind: AssistantTraceKind::Tool,
            status: AssistantTraceStatus::Completed,
            title: "Trace title validation".into(),
            tool_name: Some("read_file".into()),
            input: "src/app.js".into(),
            output: SOURCE.into(),
            started_at: None,
            finished_at: None,
        });
    main.sync_run(message, cx);
    message
}

fn pause(main: &mut MainView, id: MessageId, cx: &mut Context<'_, MainView>) {
    let run = main.response_runs.runs.get_mut(&id).unwrap();
    run.assistant.message.content =
        "I found the test for whitespace-only titles. I need permission to run the task suite."
            .into();
    run.pending_approval = Some((
        id,
        AgentApprovalRequest {
            request_id: "task-test-request".into(),
            tool_call_id: "task-test".into(),
            tool_name: "run_command".into(),
            reason:
                "This test loads the project and its dependencies. No write restriction reported."
                    .into(),
            subject: AgentApprovalSubject::Command(WorkspaceCommand {
                program: "node".into(),
                args: vec!["--test".into(), "test/tasks.test.js".into()],
                cwd: ".".into(),
                timeout_seconds: 60,
            }),
            can_approve_for_run: false,
        },
    ));
    main.sync_run(id, cx);
}

const PROJECT_TAB_WIDTHS: [u16; 4] = [1339, 1340, 1377, 1378];

#[gpui_kit::test]
fn revealing_the_branch_preserves_project_tab_type(cx: &mut gpui_kit::TestAppContext) {
    let (window, view) = setup_with_projects(cx, Arc::new(TestPorts::default()));
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.set_project(Some(crate::app::tests::worktrees::project()), window, cx);
            main.sidebar.update(
                cx,
                crate::components::sidebar::SidebarView::toggle_collapsed,
            );
        });
    });
    let sizes = PROJECT_TAB_WIDTHS.map(|width| {
        visual.simulate_resize(size(px(f32::from(width)), px(640.)));
        visual.run_until_parked();
        assert!(visual.debug_bounds("frame-project").is_some());
        assert_eq!(visual.debug_bounds("frame-branch").is_some(), width >= 1340);
        visual
            .debug_bounds("conversation-tab-label-0")
            .unwrap()
            .size
    });
    assert!(sizes.windows(2).all(|pair| pair[0] == pair[1]), "{sizes:?}");
}

#[test]
#[ignore = "Check a single project tab as the collapsed header reveals the branch"]
fn export_direction_b_project_tab_previews() {
    for width in PROJECT_TAB_WIDTHS {
        let (mut cx, handle, view) = preview(AppearanceMode::Dark, (f32::from(width), 640.), false);
        let ports = Arc::new(TestPorts::default());
        *ports.checkout_branch.lock() = Some("fix/task-titles".into());
        workbench::mount_files(
            &mut cx,
            handle,
            &view,
            ("hono-crud", workbench::HONO),
            FILES,
            ports,
        );
        view.update(&mut cx, |main, cx| {
            main.sidebar.update(
                cx,
                crate::components::sidebar::SidebarView::toggle_collapsed,
            );
        });
        save(&mut cx, handle, &format!("Project-tab-{width}"));
    }
}

#[test]
#[ignore = "Native source and paused request, no command execution"]
fn export_direction_b_source_previews() {
    let (mut cx, h, v) = preview(AppearanceMode::Dark, (1600., 900.), false);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("hono-crud");
    std::fs::create_dir(&path).unwrap();
    let ports = Arc::new(TestPorts::default());
    *ports.checkout_branch.lock() = Some("fix/task-titles".into());
    let panel = workbench::mount_files(
        &mut cx,
        h,
        &v,
        ("hono-crud", path.to_str().unwrap()),
        FILES,
        ports,
    );
    load_titled_turns(
        &mut cx,
        &v,
        TITLE,
        &[
            (MessageRole::User, PROMPT),
            (MessageRole::Assistant, EXPLAIN),
        ],
    );
    cx.update_window(h.into(), |_, w, cx| {
        v.update(cx, |m, cx| {
            let mut row = summary(1, TITLE);
            row.mode = magenta_core::ConversationMode::Agent;
            row.workspace_root = Some(path.clone());
            m.sidebar
                .update(cx, |side, cx| side.set_history(vec![row], cx));
            m.tab
                .composer
                .update(cx, |c, cx| c.set_thread_active(true, cx));
        });
        panel.update(cx, |p, cx| {
            assert!(p.quick_open(&path, "test/tasks.test.js".into(), None, w, cx));
            assert!(p.quick_open(
                &path,
                "src/app.js".into(),
                Some(Position {
                    line: 21,
                    character: 2
                }),
                w,
                cx
            ));
        });
    })
    .unwrap();
    cx.run_until_parked();
    for id in ["source-link-1", "source-link-0"] {
        cx.update_window(h.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click(id, cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
    cx.update_window(h.into(), |_, _, cx| {
        assert_eq!(panel.read(cx).current_position(cx).line, 21);
    })
    .unwrap();
    save(&mut cx, h, "Magenta-B-03-Hono-Source");
    light_capture(&mut cx, h, "Source-light");
    cx.update_window(h.into(), |_, w, cx| w.click("source-link-1", cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(h.into(), |_, w, cx| {
        panel.update(cx, |p, cx| {
            assert!(p.quick_open(
                &path,
                "test/tasks.test.js".to_owned(),
                Some(Position {
                    line: 9,
                    character: 4
                }),
                w,
                cx
            ));
        });
        v.update(cx, |m, cx| {
            let message = background(m, &path, 1, w, cx);
            pause(m, message, cx);
            assert_eq!(m.review_section(cx), Some(true));
        });
    })
    .unwrap();
    save(&mut cx, h, "Magenta-B-04-Permission");
}

fn monitoring_rows(
    root: &std::path::Path,
    other: &std::path::Path,
) -> Vec<magenta_core::ConversationSummary> {
    let rows = [
        CHANGE,
        TITLE,
        "Index Rust symbols",
        "Check keyboard navigation",
        "Add task updates",
        "Borrowing in Rust",
        "Audit heading levels",
        "Release notes",
    ];

    let docs = root.with_file_name("atlas-web");
    (1_u64..)
        .zip(rows)
        .map(|(i, title)| {
            let mut row = summary(i, title);
            row.workspace_root = match i {
                6 => None,
                2 | 5 => Some(other.to_path_buf()),
                4 | 7 => Some(docs.clone()),
                _ => Some(root.to_path_buf()),
            };
            if row.workspace_root.is_some() {
                row.mode = magenta_core::ConversationMode::Agent;
            }
            row
        })
        .collect()
}

fn monitoring_fixture(
    main: &mut MainView,
    root: &std::path::Path,
    other: &std::path::Path,
    w: &mut Window,
    cx: &mut Context<'_, MainView>,
) {
    let primary = main.tab.key();
    let history = monitoring_rows(root, other);
    let docs = root.with_file_name("atlas-web");
    std::fs::create_dir(&docs).unwrap();
    for row in &history {
        let i = row.id.0;
        let folder = row.workspace_root.as_deref().unwrap_or(root);
        let title = &row.title;
        let job = match i {
            2..=5 => Some(background(main, folder, i, w, cx)),
            6..=8 => {
                main.new_tab(false, w, cx);
                main.tab.id = Some(ConversationId(i));
                if let Some(path) = &row.workspace_root {
                    main.set_project(Some(main.project_for_history(path.clone(), cx)), w, cx);
                }
                None
            }
            _ => None,
        };
        if let Some(id) = job
            && let Some(run) = main.response_runs.runs.get_mut(&id)
        {
            run.conversation.title = title.to_owned();
            let question = match i {
                3 => "Index the public Rust symbols under src/ui/.",
                4 => "Check keyboard navigation through settings.",
                5 => "Does the revised plan cover partial writes?",
                _ => "Check that the API rejects blank task titles. Leave the files as they are.",
            };
            run.user.as_mut().unwrap().message.content = question.into();
            let (activity, detail) = match i {
                3 => (
                    "Reading src/ui/",
                    "Collecting the project’s public symbols.",
                ),
                4 => (
                    "Checking tab order",
                    "Reviewing the keyboard path through settings.",
                ),
                5 => (
                    "Feedback addressed",
                    "The revised plan covers partial writes.",
                ),
                _ => (
                    "Testing blank titles",
                    "Checking that POST /tasks rejects blank and whitespace-only titles.",
                ),
            };
            run.assistant.message.content = detail.into();
            let entry = &mut run.assistant.message.assistant_trace.entries[0];
            entry.title = activity.into();
            entry.status = AssistantTraceStatus::Running;
            entry.output.clear();
            if i == 5 {
                main.complete_response_run(
                    id,
                    GenerationOutcome::new(FinishReason::Stop, None),
                    w,
                    cx,
                );
            }
        }
    }
    main.select_tab(primary, w, cx);
    let projects = [
        root.to_path_buf(),
        other.to_path_buf(),
        root.with_file_name("atlas-web"),
    ]
    .map(|path| main.project_for_history(path, cx));
    main.sidebar.update(cx, |s, cx| {
        s.set_projects(projects.into(), cx);
        s.set_history(history, cx);
    });
    super::tasks::seed(main.task_store.as_ref(), other);
}

#[test]
#[ignore = "Native saved conversation matches and background work"]
fn export_direction_b_navigation_previews() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("magenta");
    let other = folder.path().join("hono-crud");
    for p in [&root, &other] {
        std::fs::create_dir(p).unwrap();
    }
    let (mut cx, h, v) = preview_with(AppearanceMode::Dark, (1600., 900.), false, |ports| {
        *ports.summaries.lock() = monitoring_rows(&root, &other);
    });
    review(&mut cx, h, &v, root.to_str().unwrap());
    cx.update_window(h.into(), |_, w, cx| {
        v.update(cx, |m, cx| {
            monitoring_fixture(m, &root, &other, w, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(h.into(), |_, w, cx| {
        v.update(cx, |m, cx| {
            m.on_tab_action(crate::app::tabs::TabAction::SessionBoard, w, cx);
            assert!(m.session_board_is_open());
        });
    })
    .unwrap();
    save(&mut cx, h, "Magenta-B-06-Session-Board");
    light_capture(&mut cx, h, "Sessions-light");
    cx.update_window(h.into(), |_, w, cx| {
        w.press("escape", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(h.into(), |_, w, cx| {
        v.update(cx, |m, cx| {
            pause(m, MessageId(4), cx);
            m.open_review_inbox(w, cx);
            assert!(m.review_inbox.is_some());
        });
    })
    .unwrap();
    save(&mut cx, h, "Magenta-B-05-Review-Inbox");
    light_capture(&mut cx, h, "Inbox-light");
    v.read_with(&cx, |m, _| {
        assert_eq!(
            m.pending_plans()
                .map(|(folder, t)| (folder, t.id()))
                .collect::<Vec<_>>(),
            [(other.as_path(), 4)]
        );
        assert!(m.response_runs.is_unread(ConversationId(5)));
    });
    drop(cx);
    inbox::capture();
}

#[test]
#[ignore = "Native saved search with a second hit beyond the first page"]
fn export_direction_b_search_previews() {
    let (mut cx, h, v) = preview(AppearanceMode::Dark, (1600., 900.), false);
    let ports = Arc::new(TestPorts::default());
    let query = "blank task titles";
    let results = [
        (2, TITLE, PROMPT),
        (
            3,
            "API design notes",
            "Should blank task titles return a 400?",
        ),
        (
            4,
            "Form error messages",
            "Flag blank task titles before submitting.",
        ),
    ]
    .into_iter()
    .map(|(id, title, snippet)| {
        let start = snippet.find(query).unwrap();
        let result = ConversationSearchResult {
            conversation_id: ConversationId(id),
            message_id: Some(MessageId(id)),
            message_sequence: Some(MessageSequence(1)),
            title: title.into(),
            title_highlights: vec![],
            snippet: snippet.into(),
            snippet_highlights: std::iter::once(start..start + query.len()).collect(),
            updated_at: Timestamp(
                chrono::Utc::now().timestamp_millis() - (id.cast_signed() - 2) * 86_400_000,
            ),
        };
        let mut matches = vec![ConversationMatch {
            message_id: MessageId(id),
            message_sequence: MessageSequence(1),
            snippet: snippet.into(),
            snippet_highlights: result.snippet_highlights.clone(),
        }];
        if id == 2 {
            matches.push(ConversationMatch {
                message_id: MessageId(803),
                message_sequence: MessageSequence(770),
                snippet: "Reject blank task titles before adding a task.".into(),
                snippet_highlights: std::iter::once(7..24).collect(),
            });
        }
        ports
            .matches_by_thread
            .lock()
            .insert(ConversationId(id), matches);
        result
    })
    .collect();
    *ports.search_results.lock() = Some(results);
    seed_search_target(&ports);
    cx.update_window(h.into(), |_, w, cx| {
        v.update(cx, |m, cx| {
            m.history = ConversationHistory::new(ports.clone());
            let projects = ["hono-crud", "atlas-web"]
                .map(|name| m.project_for_history(PathBuf::from("/workspace").join(name), cx));
            m.sidebar.update(cx, |s, cx| {
                s.set_projects(projects.into(), cx);
                let rows = [
                    (2, TITLE, "hono-crud"),
                    (3, "API design notes", "hono-crud"),
                    (4, "Form error messages", "atlas-web"),
                ]
                .map(|(id, name, folder)| {
                    let mut row = summary(id, name);
                    row.mode = magenta_core::ConversationMode::Agent;
                    row.workspace_root = Some(PathBuf::from("/workspace").join(folder));
                    row
                });
                s.set_history(rows.to_vec(), cx);
            });
            m.open_finder(w, cx);
        });
        w.render_frame(cx);
        w.input(query, cx);
    })
    .unwrap();
    save(&mut cx, h, "Magenta-B-08-Search");
    light_capture(&mut cx, h, "Search-light");
    v.read_with(&cx, |m, _| assert_eq!(m.finder_results.len(), 3));
    cx.update_window(h.into(), |_, w, cx| {
        w.press("alt-down", cx);
        w.render_frame(cx);
        w.click("finder-resume", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(
        ports.around_loads.lock().as_slice(),
        [(ConversationId(2), MessageSequence(770))]
    );
    v.read_with(&cx, |m, _| assert_eq!(m.tab.id, Some(ConversationId(2))));
}

fn seed_search_target(ports: &TestPorts) {
    let mut loaded = page(2);
    loaded.conversation.title = TITLE.into();
    let mut matched = reuse_prompt::stored_message(
        &loaded,
        803,
        MessageRole::Assistant,
        "Reject blank task titles before adding a task.",
    );
    matched.sequence = MessageSequence(770);
    loaded.page.messages = vec![matched];
    ports
        .loads
        .lock()
        .push_back(Box::pin(async move { Ok(loaded) }));
}

#[gpui_kit::test]
fn duplicate_background_titles_keep_the_request_project_and_provider(
    cx: &mut gpui_kit::TestAppContext,
) {
    let ports = super::super::super::temporary::connected();
    let (window, view) = setup_at(cx, ports.clone(), size(px(1440.), px(820.)));
    cx.run_until_parked();
    let original = view.read_with(cx, |m, _| m.tab.composer.clone());
    let root = tempfile::tempdir().unwrap();
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |m, cx| {
                original.update(cx, |composer, cx| {
                    composer.insert_prompt("Local draft", w, cx);
                });
                let first = root.path().join("first/api");
                let second = root.path().join("second/api");
                std::fs::create_dir_all(&first).unwrap();
                std::fs::create_dir_all(&second).unwrap();
                let registered = m.project_for_history(first.clone(), cx);
                let decision = background(m, &second, 302, w, cx);
                let single = m.response_runs.inbox_items();
                assert!(
                    single[0]
                        .origin(&single, &[registered])
                        .starts_with("second/api · ")
                );
                let running = background(m, &first, 301, w, cx);
                let labels = m.response_runs.inbox_items();
                assert_eq!(labels[0].state, labels[1].state);
                let origins = labels
                    .iter()
                    .map(|row| row.activity_label(&labels, &[]))
                    .collect::<Vec<_>>();
                assert!(
                    origins
                        .iter()
                        .any(|label| label.contains(" · first/api · "))
                );
                assert!(
                    origins
                        .iter()
                        .any(|label| label.contains(" · second/api · "))
                );
                m.response_runs
                    .runs
                    .get_mut(&decision)
                    .unwrap()
                    .assistant
                    .generation
                    .provider = magenta_core::ProviderId::new("decision-provider");
                pause(m, decision, cx);
                let run = m.response_runs.runs.get(&decision).unwrap();
                let mut loaded = page(302);
                loaded.conversation = run.conversation.clone();
                let mut reply = reuse_prompt::stored_message(
                    &loaded,
                    decision.0,
                    MessageRole::Assistant,
                    &run.assistant.message.content,
                );
                reply.sequence = run.assistant.sequence.unwrap();
                reply.generation = run.assistant.generation.clone();
                loaded.page.messages.push(reply);
                ports
                    .loads
                    .lock()
                    .push_back(Box::pin(async move { Ok(loaded) }));
                let items = m.response_runs.inbox_items();
                assert_eq!(items[0].target.message, decision);
                assert_eq!(
                    items[0].activity_label(&items, &[]),
                    format!("Permission needed · second/api · decision-provider · {TITLE}")
                );
                assert_eq!(items[1].target.message, running);
                assert!(
                    items[1]
                        .activity_label(&items, &[])
                        .starts_with("Responding · first/api · ")
                );
            });
        })
        .unwrap();
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    reuse_prompt::click(&mut visual, "background-chat");
    assert_eq!(ports.around_loads.lock()[0].0, ConversationId(302));
    view.read_with(cx, |m, cx| {
        assert_eq!(m.tab.id, Some(ConversationId(302)));
        assert_eq!(original.read(cx).prompt_text(cx), "Local draft");
    });
}
