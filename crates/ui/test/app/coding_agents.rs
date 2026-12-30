use super::{reuse_prompt::click, *};
use gpui_kit::{
    Modifiers, VisualTestContext,
    test::{TestQueryExt as _, TestWindowExt as _},
};
use std::time::{Duration, Instant};

fn press_enter(visual: &mut VisualTestContext) {
    // The native button activates on release.
    let keystroke = gpui_kit::Keystroke::parse("enter").unwrap();
    visual.simulate_event(gpui_kit::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    visual.simulate_event(gpui_kit::KeyUpEvent { keystroke });
}

fn wait(cx: &mut TestAppContext, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    let start = Instant::now();
    while !done(cx) {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "agent did not reach the expected state"
        );
        std::thread::sleep(Duration::from_millis(12));
        cx.background_executor
            .advance_clock(Duration::from_millis(30));
        cx.run_until_parked();
    }
}

#[gpui_kit::test]
fn coding_agents_open_without_an_account(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_at(cx, ports.clone(), size(px(360.), px(700.)));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();

    visual.simulate_keystrokes("f1");
    visual.simulate_input("Coding agents");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_some());
    click(&mut visual, "agent-terminal");
    click(&mut visual, "agent-custom");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_none());
    assert!(!view.read_with(cx, |main, _| main.coding_agents.visible()));
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn coding_agent_waits_for_send_and_keeps_an_approval_while_folded(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    ports
        .checkout_changes
        .lock()
        .push(magenta_core::RepositoryChange {
            path: "src/main.rs".into(),
            original_path: None,
            unstaged: Some(magenta_core::RepositoryChangeKind::Modified),
            staged: None,
        });
    *ports.checkout_patch.lock() =
        "--- a/src/main.rs\n+++ b/src/main.rs\n@@ -1 +1 @@\n-old\n+new\n".into();
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(1200.), px(800.)));
    cx.run_until_parked();
    let folder = tempfile::tempdir().unwrap();
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |main, cx| {
                main.review_test_agent(folder.path(), false, w, cx);
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    cx.executor().allow_parking();
    click(&mut visual, "agent-confirm");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.coding_agents.rows().any(|s| s.status == "Ready")
        })
    });
    assert_eq!(
        view.read_with(cx, MainView::test_agent_draft).as_deref(),
        Some("Review the new health endpoint.")
    );
    assert_eq!(view.read_with(cx, |main, _| main.test_agent_output()), None);
    click(&mut visual, "agent-changes");
    wait(cx, |_| visual.debug_bounds("agent-Unstaged-0").is_some());
    click(&mut visual, "agent-Unstaged-0");
    wait(cx, |_| visual.debug_bounds("agent-diff").is_some());
    click(&mut visual, "agent-return");
    assert_eq!(view.read_with(cx, |main, _| main.test_agent_bookmarks()), 0);
    click(&mut visual, "agent-send");
    wait(cx, |cx| view.read_with(cx, |main, _| main.has_attention()));
    assert_eq!(view.read_with(cx, |main, _| main.test_agent_bookmarks()), 1);
    check_permission_paging(cx, &view, &mut visual);
    let second = tempfile::tempdir().unwrap();
    visual.update(|w, cx| {
        view.update(cx, |main, cx| {
            main.review_test_agent(second.path(), false, w, cx);
        });
    });
    visual.run_until_parked();
    let draft = visual.update(|w, cx| {
        w.render_frame(cx);
        w.find_by_label("Optional first message").bounds().center()
    });
    visual.simulate_click(draft, Modifiers::default());
    visual.simulate_input("keep this edit");
    visual.run_until_parked();
    let launch = view.read_with(cx, MainView::test_launch_draft).unwrap();
    assert!(launch.1.contains("keep this edit"));
    click(&mut visual, "agents-hide");
    assert!(visual.debug_bounds("agent-restore").is_some());
    visual.simulate_keystrokes("f8");
    visual.run_until_parked();
    click(&mut visual, "agents-new");
    assert_eq!(
        view.read_with(cx, MainView::test_launch_draft),
        Some(launch.clone())
    );
    click(&mut visual, "agents-hide");
    visual.simulate_keystrokes("f8");
    visual.run_until_parked();
    click(&mut visual, "agent-decline");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.test_agent_output().as_deref() == Some("Skipped the test.")
        })
    });
    assert!(!view.read_with(cx, |main, _| main.has_attention()));
    check_handoff(cx, &view, &mut visual, launch, folder.path());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |main, cx| {
                assert!(!main.request_close(w, cx));
                assert!(main.coding_agents.closing());
            });
        })
        .unwrap();
    wait(cx, |cx| {
        !view.read_with(cx, |main, _| main.coding_agents.closing())
    });
    assert!(window.update(cx, |_, _, _| ()).is_err());
}

#[gpui_kit::test]
fn terminal_routes_text_to_the_pty_without_inserting_a_handoff(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = setup_at(cx, ports, size(px(920.), px(700.)));
    cx.run_until_parked();
    let folder = tempfile::tempdir().unwrap();
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |main, cx| {
                main.review_test_agent(folder.path(), true, w, cx);
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    cx.executor().allow_parking();
    click(&mut visual, "agent-confirm");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.test_agent_output()
                .is_some_and(|s| s.contains("Ready"))
        })
    });
    let terminal = visual.update(|window, cx| window.focused(cx).unwrap());
    assert!(visual.debug_bounds("agent-direct-input").is_some());
    visual.simulate_keystrokes("ctrl-tab");
    visual.run_until_parked();
    visual.update(|window, _| assert!(!terminal.is_focused(window)));
    assert!(visual.debug_bounds("agent-indirect-input").is_some());
    press_enter(&mut visual);
    visual.run_until_parked();
    assert_eq!(
        cx.read_from_clipboard().unwrap().text().unwrap(),
        "Review the new health endpoint."
    );
    visual.simulate_keystrokes("shift-tab");
    visual.run_until_parked();
    visual.update(|window, _| assert!(terminal.is_focused(window)));
    cx.update(|cx| view.update(cx, MainView::test_terminal_history));
    visual.run_until_parked();
    let output =
        |cx: &TestAppContext| view.read_with(cx, |main, _| main.test_agent_output().unwrap());
    let latest = output(cx);
    assert!(latest.contains("80  iiiiii"));
    visual.simulate_keystrokes("shift-pageup");
    visual.run_until_parked();
    assert!(!output(cx).contains("80  iiiiii"));
    visual.simulate_keystrokes("shift-pagedown");
    visual.run_until_parked();
    assert_eq!(output(cx), latest);
    visual.simulate_keystrokes("h i escape enter");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.test_agent_output().is_some_and(|s| {
                s.contains("Received hi<Escape>") && !s.contains("health endpoint")
            })
        })
    });
    visual.simulate_keystrokes("shift-escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_none());
    click(&mut visual, "agent-restore");
    click(&mut visual, "agent-end");
    click(&mut visual, "agent-end-now");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.coding_agents.rows().any(|s| s.status == "Ended")
        })
    });
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    click(&mut visual, "agent-restore");
    visual.simulate_keystrokes("tab shift-tab");
    visual.run_until_parked();
    press_enter(&mut visual);
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.coding_agents.visible()));
    click(&mut visual, "agent-end");
    click(&mut visual, "agent-end-now");
    assert!(!view.read_with(cx, |main, _| main.coding_agents.visible()));
}

#[gpui_kit::test]
fn folding_coding_agents_restores_the_chat_draft_and_cursor(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports.models.lock().push(model("test"));
    let (window, view) = setup_at(cx, ports, size(px(1000.), px(740.)));
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| main.focus_conversation_input(window, cx));
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_input("Keep");
    assert_eq!(
        view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx)),
        "Keep"
    );
    visual.simulate_keystrokes("f1");
    visual.simulate_input("Coding agents");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    visual.simulate_input(" this");
    assert_eq!(
        view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx)),
        "Keep this"
    );
}

#[gpui_kit::test]
fn invalid_agent_choice_stays_editable_until_corrected(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, super::temporary::connected(), size(px(360.), px(700.)));
    cx.run_until_parked();
    let folder = tempfile::tempdir().unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    cx.executor().allow_parking();
    visual.update(|w, cx| {
        view.update(cx, |main, cx| {
            main.review_test_agent(folder.path(), false, w, cx);
        });
    });
    click(&mut visual, "agent-confirm");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.coding_agents.rows().any(|s| s.status == "Ready")
        })
    });
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    visual.simulate_input("Choose the review target.");
    click(&mut visual, "agent-send");
    wait(cx, |cx| {
        view.read_with(cx, |main, cx| main.test_agent_question(cx).is_some())
    });
    visual.simulate_input("lcoal");
    click(&mut visual, "agent-reply");
    visual.run_until_parked();
    assert!(visual.debug_bounds("agent-answer-error").is_some());
    assert_eq!(
        view.read_with(cx, MainView::test_agent_question).as_deref(),
        Some("lcoal")
    );
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    visual.simulate_input("local");
    click(&mut visual, "agent-reply");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.test_agent_output().as_deref() == Some("local")
        })
    });
    assert!(visual.debug_bounds("agent-answer-error").is_none());
    click(&mut visual, "agent-end");
    click(&mut visual, "agent-end-now");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.coding_agents.rows().any(|s| s.status == "Ended")
        })
    });
    press_enter(&mut visual);
    visual.run_until_parked();
    assert!(!view.read_with(cx, |main, _| main.coding_agents.visible()));
}

fn check_permission_paging(
    cx: &TestAppContext,
    view: &Entity<MainView>,
    visual: &mut VisualTestContext,
) {
    cx.update(|cx| view.update(cx, MainView::extend_test_permission));
    visual.run_until_parked();
    visual.simulate_keystrokes("pagedown");
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.test_permission_offset()) < px(0.));
    visual.simulate_keystrokes("pageup");
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, _| main.test_permission_offset()),
        px(0.)
    );
}

fn check_handoff(
    cx: &TestAppContext,
    view: &Entity<MainView>,
    visual: &mut VisualTestContext,
    draft: (std::path::PathBuf, String),
    root: &std::path::Path,
) {
    click(visual, "agent-handoff");
    click(visual, "agent-keep");
    assert_eq!(
        view.read_with(cx, MainView::test_launch_draft),
        Some(draft.clone())
    );
    click(visual, "agents-hide");
    click(visual, "agent-restore");
    click(visual, "agent-handoff");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert_eq!(view.read_with(cx, MainView::test_launch_draft), Some(draft));
    click(visual, "agent-restore");
    click(visual, "agent-handoff");
    click(visual, "agent-replace");
    assert!(visual.debug_bounds("agent-folder").is_some());
    let (folder, message) = view.read_with(cx, MainView::test_launch_draft).unwrap();
    assert_eq!(folder, root);
    assert!(message.ends_with("Skipped the test."));
}

#[gpui_kit::test]
fn coding_agent_decisions_remain_scoped_and_reachable_in_a_short_window(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, super::temporary::connected(), size(px(720.), px(860.)));
    cx.run_until_parked();
    let folder = tempfile::tempdir().unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    cx.executor().allow_parking();
    let mut targets = Vec::new();
    for _ in 0..2 {
        visual.update(|w, cx| {
            view.update(cx, |main, cx| {
                main.review_test_agent(folder.path(), false, w, cx);
            });
        });
        click(&mut visual, "agent-confirm");
        wait(cx, |cx| {
            view.read_with(cx, |main, _| {
                main.coding_agents.rows().any(|s| s.status == "Ready")
            })
        });
        click(&mut visual, "agent-send");
        wait(cx, |cx| {
            view.read_with(cx, |main, _| main.test_decision_target().is_some())
        });
        let target = view.read_with(cx, |main, _| main.test_decision_target().unwrap());
        assert_eq!(
            view.read_with(cx, MainView::focused_agent_rows),
            vec![Some(target.0)]
        );
        targets.push(target);
    }
    let suffixes = view.read_with(cx, |main, _| {
        main.coding_agents
            .rows()
            .map(|row| row.suffix())
            .collect::<Vec<_>>()
    });
    assert_ne!(suffixes[0], suffixes[1]);
    assert_ne!(targets[0].0, targets[1].0);
    assert_eq!(targets[0].1, targets[1].1);
    visual.update(|w, cx| {
        view.update(cx, |main, cx| {
            main.test_late_decline(targets[0], w, cx);
            assert_eq!(main.test_decision_target(), Some(targets[1]));
            main.extend_test_permission(cx);
            main.test_question_error(w, cx);
        });
    });
    visual.simulate_resize(size(px(344.), px(456.)));
    visual.run_until_parked();
    for id in [
        "agent-answer-error",
        "agent-reply",
        "agent-decline",
        "agent-stop",
    ] {
        let bounds = visual.debug_bounds(id).unwrap();
        assert!(
            bounds.bottom() <= px(456.) && bounds.right() <= px(344.),
            "{id} {bounds:?}"
        );
    }
    visual.simulate_keystrokes("pagedown");
    visual.run_until_parked();
    let offset = view.read_with(cx, |main, _| main.test_permission_offset());
    assert!(offset < px(0.) && offset >= px(-64.), "{offset:?}");
}

#[gpui_kit::test]
fn coding_agent_recovers_unsent_text_after_exit(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, super::temporary::connected(), size(px(360.), px(700.)));
    cx.run_until_parked();
    let folder = tempfile::tempdir().unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    cx.executor().allow_parking();
    for terminal in [true, false] {
        if !terminal {
            std::fs::write(folder.path().join(".simulate-startup-failure"), "").unwrap();
        }
        visual.update(|w, cx| {
            view.update(cx, |main, cx| {
                main.review_test_agent(folder.path(), terminal, w, cx);
            });
        });
        click(&mut visual, "agent-confirm");
        if terminal {
            wait(cx, |cx| {
                view.read_with(cx, |main, _| {
                    main.test_agent_output()
                        .is_some_and(|s| s.contains("Ready"))
                })
            });
            click(&mut visual, "agent-show-chat");
            visual.simulate_keystrokes(if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            });
            visual.simulate_input("Keep this edit");
            click(&mut visual, "agent-end");
            click(&mut visual, "agent-end-now");
        }
        wait(cx, |cx| {
            view.read_with(cx, |main, _| {
                main.coding_agents.rows().any(|s| s.status == "Ended")
            })
        });
        visual.run_until_parked();
        press_enter(&mut visual);
        visual.run_until_parked();
        assert_eq!(
            cx.read_from_clipboard().and_then(|v| v.text()).as_deref(),
            Some(if terminal {
                "Keep this edit"
            } else {
                "Review the new health endpoint."
            })
        );
        click(&mut visual, "agent-end");
        visual.update(|w, cx| {
            assert_eq!(w.find("agent-keep").focused(), Some(true));
            view.update(cx, |main, cx| {
                let id = main.coding_agents.active_id().unwrap();
                main.fold_agents(w, cx);
                main.visit_agent(id, w, cx);
            });
        });
        visual.run_until_parked();
        visual.update(|w, _| assert_eq!(w.find("agent-keep").focused(), Some(true)));
        press_enter(&mut visual);
        visual.run_until_parked();
        assert!(visual.debug_bounds("terminal-draft").is_some());
        click(&mut visual, "agent-end");
        click(&mut visual, "agent-end-now");
        assert!(!view.read_with(cx, |main, _| main.coding_agents.visible()));
    }
}

fn hono_checkout(ports: &TestPorts) {
    use magenta_core::{RepositoryChange, RepositoryChangeKind};

    ports.checkout_changes.lock().push(RepositoryChange {
        path: "src/app.js".into(),
        original_path: None,
        unstaged: Some(RepositoryChangeKind::Modified),
        staged: None,
    });
    *ports.checkout_patch.lock() =
        "--- a/src/app.js\n+++ b/src/app.js\n@@ -1 +1 @@\n-const x = 0;\n+const x = 1;\n".into();
    *ports.file_content.lock() = Some("const x = 1;\n".into());
    ports.project_paths.lock().push_back(Box::pin(async {
        Ok(WorkspaceFiles {
            paths: vec!["src/app.js".into()],
            incomplete: false,
        })
    }));
}

fn review_pending_command(
    cx: &mut TestAppContext,
    view: &Entity<MainView>,
    visual: &mut VisualTestContext,
) {
    visual.simulate_keystrokes("f8");
    visual.run_until_parked();
    click(visual, "agent-decline");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.test_agent_output().as_deref() == Some("Skipped the test.")
        })
    });
    assert!(!view.read_with(cx, |main, _| main.has_attention()));
    click(visual, "agent-changes");
    wait(cx, |_| visual.debug_bounds("agent-Unstaged-0").is_some());
    click(visual, "agent-Unstaged-0");
    wait(cx, |_| visual.debug_bounds("agent-diff").is_some());
    click(visual, "agent-return");
    click(visual, "agents-hide");
}

#[gpui_kit::test]
fn project_and_tab_drafts_survive_agent_review_tasks_and_configuration(cx: &mut TestAppContext) {
    let ports = super::temporary::connected();
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("hono-crud");
    std::fs::create_dir(&root).unwrap();
    hono_checkout(&ports);
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(1520.), px(892.)));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    cx.executor().allow_parking();
    visual.run_until_parked();
    let composer = visual.update(|w, cx| {
        w.activate_window();
        view.update(cx, |main, cx| {
            let project = main.project_for_history(root.clone(), cx);
            main.set_project(Some(project), w, cx);
            main.focus_conversation_input(w, cx);
            main.tab.composer.clone()
        })
    });
    let check_draft = |cx: &mut TestAppContext| {
        view.read_with(cx, |main, app| {
            assert_eq!(main.tab.composer, composer);
            assert_eq!(
                composer.read(app).prompt_text(app),
                "Test empty Hono titles"
            );
        });
    };
    visual.run_until_parked();
    visual.simulate_input("Test empty Hono titles");
    visual.run_until_parked();
    check_draft(cx);
    visual.update(|w, cx| {
        view.update(cx, |main, cx| main.review_test_agent(&root, false, w, cx));
    });
    visual.run_until_parked();
    click(&mut visual, "agent-confirm");
    wait(cx, |cx| {
        view.read_with(cx, |main, _| {
            main.coding_agents.rows().any(|s| s.status == "Ready")
        })
    });
    click(&mut visual, "agent-send");
    wait(cx, |cx| view.read_with(cx, |main, _| main.has_attention()));
    click(&mut visual, "agents-hide");
    visual.update(|w, cx| view.update(cx, |main, cx| main.new_tab(false, w, cx)));
    visual.run_until_parked();
    visual.simulate_input("Only in tab two");
    visual.run_until_parked();
    let second = view.read_with(cx, |main, _| main.tab.composer.clone());
    assert_ne!(second, composer);
    assert!(visual.debug_bounds("agent-restore").is_some());
    visual.simulate_keystrokes("ctrl-tab");
    visual.run_until_parked();
    check_draft(cx);
    review_pending_command(cx, &view, &mut visual);
    check_draft(cx);

    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-p"
    } else {
        "ctrl-p"
    });
    visual.simulate_input("app.js");
    visual.run_until_parked();
    click(&mut visual, "finder-file-0");
    assert_eq!(*ports.opened_files.lock(), ["src/app.js"]);
    click(&mut visual, "workbench-changes");
    click(&mut visual, "workbench-files");
    check_draft(cx);
    click(&mut visual, "workbench-project-tasks");
    visual.simulate_input("Review blank titles");
    visual.run_until_parked();
    click(&mut visual, "task-save");
    assert_eq!(
        ports.task_boards.lock()[&root].tasks()[0].brief(),
        "Review blank titles"
    );
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    check_draft(cx);

    click(&mut visual, "sidebar-configuration");
    click(&mut visual, "config-providers");
    click(&mut visual, "config-provider-anthropic");
    assert_eq!(ports.settings.lock().chat_backend, ChatBackend::Anthropic);
    click(&mut visual, "config-back");
    check_draft(cx);
    assert_eq!(
        second.read_with(
            cx,
            crate::components::prompt_input::PromptComposer::prompt_text
        ),
        "Only in tab two"
    );
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
