use super::*;
use futures_util::StreamExt as _;
mod tasks;
mod workspace;
use magenta_core::{AssistantTraceEntry, AssistantTraceKind, AssistantTraceStatus};

const CHANGE: &str = "Filter project search";

const FILE: &str = "src/search.rs";
const QUESTION: &str =
    "Skip target and node_modules in project search. Keep Cargo.lock searchable.";
const ANSWER: &str = "The proposed change skips both directories before scanning their contents. Cargo.lock stays searchable.";
const PATCH: &str = concat!(
    r#"--- a/src/search.rs
+++ b/src/search.rs
@@ -34,18 +34,18 @@
 fn collect_files(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
     for item in fs::read_dir(dir)? {
         let entry = item?;
         let path = entry.path();
         let name = entry.file_name();
         let name = name.to_str().unwrap_or_default();
"#,
    " \n", // An empty context line still needs the unified diff prefix.
    r#"         if entry.file_type()?.is_dir() {
-            if name == ".git" {
+            if matches!(name, ".git" | "target" | "node_modules") {
                 continue;
             }
             collect_files(&path, files)?;
         } else {
             files.push(path);
         }
     }
     Ok(())
 }
"#
);

mod search;

fn test_output(content: &str) -> Vec<crate::app::review::Test> {
    // Compile the proposed Rust function with the suite. Check that the
    // actual code under test matches the added side of the rendered hunk.
    let compiled = include_str!("direction/search.rs")
        .split_once("fn collect_files")
        .unwrap()
        .1;
    assert_eq!(
        compiled.split_whitespace().collect::<Vec<_>>(),
        content
            .strip_prefix("fn collect_files")
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>()
    );
    let cases = [
        ("skips_target", "target/debug/app", "Excluded from search"),
        (
            "skips_node_modules",
            "node_modules/pkg/index.js",
            "Excluded from search",
        ),
        ("keeps_cargo_lock", "Cargo.lock", "Searchable"),
        ("skips_git", ".git/HEAD", "Excluded from search"),
        ("nested_target", "api/target/debug", "Excluded from search"),
        (
            "nested_modules",
            "web/node_modules/a",
            "Excluded from search",
        ),
        ("lockfiles", "app/Cargo.lock", "Searchable"),
        ("prefix", "targeting/file", "Searchable"),
        ("package", "package.json", "Searchable"),
        ("source", "src/search.rs", "Searchable"),
        ("unicode", "src/検索.rs", "Searchable"),
        ("hidden", ".env.example", "Searchable"),
    ];
    let root = tempfile::tempdir().unwrap();
    for (_, file, _) in cases {
        let path = root.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "example").unwrap();
    }
    let mut found = Vec::new();
    search::collect_files(root.path(), &mut found).unwrap();
    cases
        .into_iter()
        .map(|(name, input, expected)| {
            let output = if found.contains(&root.path().join(input)) {
                "Searchable"
            } else {
                "Excluded from search"
            };
            assert_eq!(output, expected, "{name}");
            crate::app::review::Test {
                name: name.into(),
                input: input.into(),
                output: output.into(),
                passed: output == expected,
            }
        })
        .collect()
}

fn review_reply(
    root: &str,
    change: AgentWorkspaceChange,
) -> magenta_application::PendingAgentGeneration {
    let mut pending = workspace_review::pending_proposal(root.into(), Some(change));
    // Supply the reply before the fixture saves the turn. A saved review
    // deliberately cannot replace history in the conversation.
    pending.stream = Box::pin(pending.stream.map(|event| match event {
        Ok(magenta_core::AgentRunEvent::TextDelta(_)) => {
            Ok(magenta_core::AgentRunEvent::TextDelta(ANSWER.into()))
        }
        other => other,
    }));
    pending.conversation.title = CHANGE.into();
    pending.user_message.content = QUESTION.into();
    pending.conversation.generation.model = ModelId::new("gpt-6.1-terra");
    pending
}

fn review(
    cx: &mut HeadlessAppContext,
    handle: WindowHandle<Root>,
    view: &Entity<MainView>,
    root: &str,
) {
    load_titled_turns(
        cx,
        view,
        CHANGE,
        &[
            (MessageRole::User, QUESTION),
            (MessageRole::Assistant, ANSWER),
        ],
    );
    let ports = Arc::new(TestPorts::default());
    *ports.checkout_branch.lock() = Some("fix/project-search".into());
    workbench::mount_files(
        cx,
        handle,
        view,
        ("magenta", root),
        &[(FILE, "rust", "")],
        ports,
    );
    let content = PATCH
        .lines()
        .skip(3)
        .filter_map(|line| line.strip_prefix([' ', '+']))
        .collect::<Vec<_>>()
        .join("\n");
    let tests = test_output(&content);
    let change = AgentWorkspaceChange {
        call_id: "edit-1".into(),
        path: FILE.into(),
        kind: WorkspaceChangeKind::Modify,
        content: format!("{}\n{content}\n", "\n".repeat(32)),
        diff: PATCH.into(),
        state: WorkspaceChangeState::Staged,
        error: None,
    };
    let mut partial = change.clone();
    partial.diff = "@@ -1 +1 @@\n-old\n+last-edit-only".into();
    let pending = review_reply(root, change);
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            main.tab.id = Some(ConversationId(1));
            let id = main.response_runs.start_agent(pending, window, cx);
            main.sync_run(id, cx);
            main.sidebar.update(cx, |side, cx| {
                side.set_history(vec![summary(1, CHANGE)], cx);
            });
        });
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        view.update(cx, |main, cx| {
            let run = main.response_runs.runs.get_mut(&MessageId(2)).unwrap();
            assert!(run.has_workspace_review() && !run.is_active());
            assert_eq!(run.assistant.message.content, ANSWER);
            main.dock.review.results = Some(crate::app::review::Results {
                message: run.assistant_id(),
                path: FILE.into(),
                patch: PATCH.into(),
                tests,
            });
            main.show_workspace_change(ConversationId(1), partial, w, cx);
            main.tab
                .composer
                .update(cx, |c, cx| c.set_thread_active(true, cx));
            assert_eq!(main.review_section(cx), None);
            main.ensure_final_proposal(w, cx);
            cx.notify();
        });
    })
    .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, cx| {
        let (_, diff, _, _) = main
            .tab
            .workbench
            .as_ref()
            .unwrap()
            .read(cx)
            .proposal(MessageId(2))
            .unwrap();
        assert_eq!(diff, PATCH);
        assert_eq!(
            main.tab
                .conversation
                .read(cx)
                .snapshot()
                .unwrap()
                .messages
                .last()
                .unwrap()
                .content,
            ANSWER
        );
        assert_eq!(main.review_section(cx), Some(false));
    });
}

#[test]
#[ignore = "Native review, same pending controller in both themes"]
fn export_direction_b_review_previews() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("magenta");
    let other = folder.path().join("hono-crud");
    for path in [&root, &other] {
        std::fs::create_dir(path).unwrap();
    }
    let rows = [
        (1, CHANGE, Some(&root)),
        (2, "Review shortcuts", Some(&root)),
        (3, "Release notes", Some(&root)),
        (5, "Validate task titles", Some(&other)),
        (6, "API tests", Some(&other)),
        (7, "Borrowing in Rust", None),
        (8, "SQLite migrations", None),
        (9, "Kyoto itinerary", None),
    ]
    .into_iter()
    .map(|(id, title, path)| {
        let mut row = summary(id, title);
        row.workspace_root = path.cloned();
        if path.is_some() {
            row.mode = magenta_core::ConversationMode::Agent;
        }
        row.updated_at =
            Timestamp(chrono::Utc::now().timestamp_millis() - 60_000 * i64::try_from(id).unwrap());
        row
    })
    .collect::<Vec<_>>();
    let (mut cx, handle, view) =
        preview_with(AppearanceMode::Dark, (1600., 900.), false, |ports| {
            *ports.summaries.lock() = rows.clone();
        });
    review(&mut cx, handle, &view, root.to_str().unwrap());
    cx.update_window(handle.into(), |_, w, cx| {
        view.update(cx, |m, cx| {
            workspace::background(m, &other, 5, w, cx);
            m.tab.composer.update(cx, |composer, cx| {
                composer.insert_prompt("Show the test for Cargo.lock.", w, cx);
                composer.focus(w, cx);
            });
            let projects = vec![
                m.project_for_history(root.clone(), cx),
                m.project_for_history(other.clone(), cx),
            ];
            m.sidebar.update(cx, |s, cx| {
                s.set_projects(projects, cx);
                s.set_active_project(Some(other.clone()), cx);
                s.set_active_project(Some(root.clone()), cx);
                s.set_history(rows, cx);
                s.set_active(Some(ConversationId(1)), cx);
                s.set_run_indicator(
                    ConversationId(5),
                    Some(crate::components::sidebar::ConversationActivity::Running),
                    cx,
                );
            });
            cx.notify();
        });
    })
    .unwrap();
    cx.run_until_parked();
    view.read_with(&cx, |m, cx| assert_eq!(m.tab_title(&m.tab, cx), CHANGE));
    let draft = |cx: &HeadlessAppContext| {
        view.read_with(cx, |m, cx| {
            let c = m.tab.composer.read(cx);
            (c.prompt_text(cx), c.prompt_selection(cx))
        })
    };
    let before = draft(&cx);
    assert_eq!(before.0, "Show the test for Cargo.lock.");
    save(&mut cx, handle, "Workspace-dark");
    cx.update(|cx| crate::settings::update(|s| s.appearance = AppearanceMode::Light, cx));
    save(&mut cx, handle, "Workspace-light");
    cx.update_window(handle.into(), |_, w, cx| w.click("workbench-expand", cx))
        .unwrap();
    cx.run_until_parked();
    view.read_with(&cx, |m, cx| assert!(m.focused_review(cx)));
    save(&mut cx, handle, "Magenta-B-11-Light-Review");
    cx.update(|cx| crate::settings::update(|s| s.appearance = AppearanceMode::Dark, cx));
    save(&mut cx, handle, "Magenta-B-Code");
    cx.update_window(handle.into(), |_, w, cx| w.click("review-return", cx))
        .unwrap();
    cx.run_until_parked();
    view.read_with(&cx, |m, cx| {
        assert!(!m.focused_review(cx));
        assert_eq!(m.tab_title(&m.tab, cx), CHANGE);
    });
    assert_eq!(before, draft(&cx));
    view.read_with(&cx, |main, cx| {
        assert_eq!(main.review_section(cx), Some(false));
    });
}

fn light_capture(cx: &mut HeadlessAppContext, handle: WindowHandle<Root>, name: &str) {
    cx.update(|cx| crate::settings::update(|s| s.appearance = AppearanceMode::Light, cx));
    save(cx, handle, name);
    cx.update(|cx| crate::settings::update(|s| s.appearance = AppearanceMode::Dark, cx));
}

fn history(view: &Entity<MainView>, cx: &mut HeadlessAppContext) {
    let now = chrono::Utc::now().timestamp_millis();
    let rows = [
        (2, "Release notes", "anthropic"),
        (3, "API design notes", "google"),
        (1, "Borrowing in Rust", "openai"),
        (4, CHANGE, "openai"),
        (5, "Validate task titles", "openai"),
        (6, "Design a CLI help page", "anthropic"),
        (7, "SQLite migrations", "openai"),
        (8, "A better onboarding email", "google"),
        (9, "Plan a weekend in Kyoto", "openai"),
    ]
    .into_iter()
    .map(|(id, title, provider)| {
        let mut m = summary(id, title);
        m.pinned = id == 2 || id == 3;
        m.updated_at =
            Timestamp(now - if id > 5 { 86_400_000 } else { 0 } - id.cast_signed() * 1000);
        m.created_at = m.updated_at;
        m.provider = ProviderId::new(provider);
        m
    })
    .collect();
    view.update(cx, |m, cx| {
        m.sidebar.update(cx, |s, cx| s.set_history(rows, cx));
        m.tab.composer.update(cx, |c, cx| {
            let models = picker::catalog();
            let model = models[0].clone();
            c.set_models(models, cx);
            c.select_model(model, cx);
        });
        cx.notify();
    });
}

#[test]
#[ignore = "Native chat, answer, picker and temporary chat"]
fn export_direction_b_reading_previews() {
    let (mut cx, handle, view) = preview_with(
        AppearanceMode::Dark,
        (1600., 900.),
        false,
        |ports| {
            ports.streams.lock().clear();
            ports.streams.lock().push_back(Box::pin(futures_util::stream::iter([Ok(GenerationEvent::TextDelta("**Keep the send button in place when text wraps**\n\nIt says what changed and when the issue occurred.".into())),Ok(GenerationEvent::Completed(GenerationOutcome::new(FinishReason::Stop,None)))])));
        },
    );
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("hono-crud");
    std::fs::create_dir(&root).unwrap();
    cx.update_window(handle.into(), |_, w, cx| {
        view.update(cx, |m, cx| {
            workspace::background(m, &root, 5, w, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    history(&view, &mut cx);
    save(&mut cx, handle, "Magenta-B-01-New-Chat");
    light_capture(&mut cx, handle, "New-chat-light");
    load_titled_turns(
        &mut cx,
        &view,
        "Borrowing in Rust",
        &[
            (
                MessageRole::User,
                "Why can’t I push to a Vec while borrowing its first item?",
            ),
            (
                MessageRole::Assistant,
                r#"A vector keeps its elements in one block of memory. When it runs out of room, pushing a new item can move the entire block. Your reference would still point to the old address.

## Use the reference before pushing

The borrow ends after the last use of `first`. Here that’s the print statement.

```rust line=3|Last use of first|If you print after the push, the shared and mutable borrows overlap.
let mut names = vec![String::from("Ada")];
let first = &names[0];
println!("{first}");
names.push(String::from("Lin"));
```

Now the vector can grow safely. You don’t need to clone the string or add a new scope just to end the borrow."#,
            ),
        ],
    );
    let composer = view.read_with(&cx, |m, _| m.tab.composer.clone());
    composer.update(&mut cx, |c, cx| c.set_thread_active(true, cx));
    save(&mut cx, handle, "Magenta-B-02-Rust-Answer");
    light_capture(&mut cx, handle, "Conversation-light");
    cx.update_window(handle.into(), |_, w, cx| {
        view.update(cx, |m, cx| m.open_temporary(w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(),|_,w,cx|{
        w.input("Could you turn this fix into a short PR title? The send button used to move when text wrapped.",cx);
        w.press("ctrl-enter",cx);
    }).unwrap();
    save(&mut cx, handle, "Magenta-B-12-Temporary-Chat");
    capture_model_picker(cx, handle, &view);
    let (mut cx, handle, view) = preview_with(AppearanceMode::Dark, (1600., 900.), false, |_| {});
    history(&view, &mut cx);
    prompt_markers(&mut cx, handle, &view);
}

fn prompt_markers(
    cx: &mut HeadlessAppContext,
    handle: WindowHandle<Root>,
    view: &Entity<MainView>,
) {
    use magenta_core::MessageRole::{Assistant, User};
    load_titled_turns(
        cx,
        view,
        "Borrowing in Rust",
        &[
            (User, "How does borrowing work in Rust?"),
            (
                Assistant,
                "Borrowing lets you use a value without taking ownership of it.",
            ),
            (User, "When should I use a shared reference?"),
            (
                Assistant,
                "Use a shared reference when you only need to read the value.",
            ),
            (User, "What changes with a mutable reference?"),
            (
                Assistant,
                "A mutable reference gives one borrower exclusive access to change the value.",
            ),
            (User, "What about a vector of names?"),
            (
                Assistant,
                "## Reading the first name\n\nYou can borrow the first entry with `names.first()`.",
            ),
            (User, "Can I push another name while reading the first?"),
            (
                Assistant,
                "Finish reading the borrowed entry before the push. A growing vector can move its contents.",
            ),
            (User, "How do I keep the original name?"),
            (
                Assistant,
                "Use `names.first().cloned()` if you need a separate owned copy.",
            ),
        ],
    );
    save(cx, handle, "Prompts-rest");
    cx.update_window(handle.into(), |_, w, cx| {
        w.hover("prompt-rail", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.hover(("prompt-mark", 5_u64), cx);
    })
    .unwrap();
    save(cx, handle, "Prompts-dark");
    light_capture(cx, handle, "Prompts-light");
    cx.update_window(handle.into(), |_, w, cx| {
        w.click(("prompt-mark", 5_u64), cx);
        w.render_frame(cx);
        w.hover(("prompt-mark", 7_u64), cx);
    })
    .unwrap();
    save(cx, handle, "Prompts-jump");
}

fn capture_model_picker(
    mut cx: HeadlessAppContext,
    handle: WindowHandle<Root>,
    view: &Entity<MainView>,
) {
    cx.update_window(handle.into(), |_, w, cx| {
        w.press("escape", cx);
        w.render_frame(cx);
        w.click("temporary-discard", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        view.update(cx, |m, cx| {
            m.sidebar.update(
                cx,
                crate::components::sidebar::SidebarView::toggle_collapsed,
            );
            m.tab.composer.update(cx, |c, cx| {
                c.insert_prompt(
                    "Can you show the version that keeps both values without cloning?",
                    w,
                    cx,
                );
                c.focus_model_selector(w, cx);
            });
        });
        w.render_frame(cx);
        w.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| w.input("terra", cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, w, cx| {
        w.render_frame(cx);
        w.click("effort-high", cx);
    })
    .unwrap();
    save(&mut cx, handle, "Magenta-B-09-Model-and-Effort");
    light_capture(&mut cx, handle, "Picker-light");
    tab_variants(&mut cx, handle, view);
}

fn tab_variants(cx: &mut HeadlessAppContext, handle: WindowHandle<Root>, view: &Entity<MainView>) {
    cx.update_window(handle.into(), |_, w, cx| {
        w.press("escape", cx);
        view.update(cx, |m, cx| {
            m.sidebar.update(
                cx,
                crate::components::sidebar::SidebarView::toggle_collapsed,
            );
            let key = m.tab.key();
            for id in [4, 5] {
                m.new_tab(false, w, cx);
                m.tab.id = Some(ConversationId(id));
                m.tab.composer.update(cx, |c, cx| {
                    let models = picker::catalog();
                    let model = models[0].clone();
                    c.set_models(models, cx);
                    c.select_model(model, cx);
                });
            }
            m.select_tab(key, w, cx);
            cx.notify();
        });
    })
    .unwrap();
    cx.run_until_parked();
    save(cx, handle, "Multiple-Tabs");
    cx.update(|cx| crate::settings::update(|s| s.appearance = AppearanceMode::Light, cx));
    save(cx, handle, "Multiple-Tabs-Light");
}

#[test]
#[ignore = "Native narrow split and fitted bubbles"]
fn export_direction_b_narrow_previews() {
    let title = "A long conversation about handling text that wraps at small widths";
    let (mut cx, handle, view) =
        preview_with(AppearanceMode::Light, (452., 760.), false, |ports| {
            *ports.summaries.lock() = vec![summary(1, title)];
        });
    load_titled_turns(
        &mut cx,
        &view,
        title,
        &[
            (
                MessageRole::User,
                "Can I still read wide code in this pane?",
            ),
            (
                MessageRole::Assistant,
                "Here's a longer expression to scroll.\n\n```rust\nlet first = names.iter().filter(|name| !name.is_empty()).next();\n```",
            ),
        ],
    );
    view.update(&mut cx, |m, cx| {
        m.tab
            .composer
            .update(cx, |c, cx| c.set_thread_active(true, cx));
    });
    save(&mut cx, handle, "Chat-narrow");
    load_titled_turns(
        &mut cx,
        &view,
        title,
        &[
            (MessageRole::User, "Is this safe?"),
            (MessageRole::Assistant, "Yes, the borrow has ended."),
        ],
    );
    save(&mut cx, handle, "Chat-short-reply");
    cx.update_window(handle.into(), |_, w, _| {
        assert_eq!(w.viewport_size().width, px(452.));
        assert!(w.try_find("frame-project").is_none());
        let bounds = w.find("conversation-tab-menu").bounds();
        assert!(bounds.left() >= px(0.) && bounds.right() <= w.viewport_size().width);
    })
    .unwrap();
}

#[test]
#[ignore = "Native Appearance draft in workspace Configuration"]
fn export_direction_b_appearance_previews() {
    for (mode, name) in [
        (AppearanceMode::Dark, "Magenta-B-10-Appearance"),
        (AppearanceMode::Light, "Appearance-light"),
    ] {
        let (mut cx, h, v) = preview(mode, (1600., 900.), false);
        cx.update_window(h.into(), |_, w, cx| {
            v.update(cx, |m, cx| {
                m.open_configuration(w, cx);
                m.configuration.as_mut().unwrap().use_sample_programs();
            });
            w.render_frame(cx);
            w.click("config-appearance", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(h.into(), |_, w, cx| {
            w.render_frame(cx);
            w.click("studio-Code-up", cx);
        })
        .unwrap();
        save(&mut cx, h, name);
        cx.update_window(h.into(), |_, w, cx| {
            assert_eq!(crate::settings::current(cx).typography.monospace_size, 18);
            w.click("studio-revert", cx);
            w.render_frame(cx);
            w.click("studio-Code-up", cx);
            w.render_frame(cx);
            w.click("studio-save", cx);
        })
        .unwrap();
        cx.run_until_parked();
        cx.update(|cx| assert_eq!(crate::settings::current(cx).typography.monospace_size, 19));
    }
}

#[gpui_kit::test]
fn staged_effort_and_draft_remain_visible_at_desktop_sizes(cx: &mut gpui_kit::TestAppContext) {
    let ports = crate::app::tests::temporary::connected();
    let (window, view) = crate::app::tests::reuse_prompt::load_page(cx, ports, page(1));
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    for (width, height) in [(1600., 900.), (1280., 800.)] {
        visual.simulate_resize(size(px(width), px(height)));
        visual.run_until_parked();
        visual.update(|w, cx| {
            let composer = view.read(cx).tab.composer.clone();
            composer.update(cx, |c, cx| {
                let models = picker::catalog();
                let choice = models[0].clone();
                c.set_models(models, cx);
                c.select_model(choice, cx);
                c.focus_model_selector(w, cx);
            });
        });
        visual.run_until_parked();
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.simulate_input("terra");
        visual.run_until_parked();
        let effort = visual.debug_bounds("effort-high").unwrap();
        visual.simulate_click(effort.center(), gpui_kit::Modifiers::default());
        visual.run_until_parked();
        let effort = visual.debug_bounds("effort-high").unwrap();
        visual.update(|window, _| {
            assert_eq!(
                window.find("model-confirm").label(),
                Some("Use High for next reply, GPT-6.1 Terra")
            );
        });
        let details = visual.debug_bounds("prompt-model-details").unwrap();
        let picker = visual.debug_bounds("prompt-model-picker-surface").unwrap();
        let draft = visual.debug_bounds("prompt-composer-surface").unwrap();
        assert!(
            effort.bottom() <= details.bottom(),
            "{effort:?} outside {details:?}"
        );
        assert!(
            picker.bottom() < draft.top(),
            "{picker:?} overlaps {draft:?}"
        );
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
    }
}

#[test]
fn saved_reply_uses_only_its_own_provider_for_the_catalog_label() {
    let catalog = picker::catalog();
    let mut origin = GenerationConfig::new(
        catalog[0].provider.clone(),
        catalog[0].id.clone(),
        EffortLevel::Medium,
    );
    assert_eq!(
        crate::components::model_label(&origin, &catalog),
        catalog[0].display_name
    );
    origin.provider = ProviderId::new("another-provider");
    assert_eq!(
        crate::components::model_label(&origin, &catalog),
        "GPT-6.1-terra"
    );
}
