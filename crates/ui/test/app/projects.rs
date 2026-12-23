use super::{reuse_prompt::click, *};
use crate::components::sidebar::SidebarEvent;
use gpui_kit::VisualTestContext;

const SWITCH: &str = if cfg!(target_os = "macos") {
    "cmd-shift-o"
} else {
    "ctrl-shift-o"
};

fn project(path: &str) -> Project {
    Project {
        name: "app".into(),
        root: path.into(),
        added_at: Timestamp(1),
        last_opened_at: Timestamp(2),
    }
}

fn registered() -> Arc<TestPorts> {
    let ports = Arc::new(TestPorts::default());
    ports
        .projects
        .lock()
        .extend([project("/work/studio/app"), project("/work/labs/app")]);
    ports
}

#[gpui_kit::test]
fn switcher_matches_alias_group_and_root_and_returns_to_a_project_draft(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects(cx, ports.clone());
    cx.run_until_parked();
    let root = std::path::PathBuf::from("/work/labs/app");
    let start = view.read_with(cx, |main, _| main.tab.key());
    cx.update(|cx| {
        view.read(cx).sidebar.clone().update(cx, |sidebar, cx| {
            sidebar.seed_project_organization(
                ProjectOrganization {
                    preferences: [(
                        root.clone(),
                        ProjectPreferences {
                            display_name: Some("Studio mobile".into()),
                            group: Some("Clients".into()),
                            pinned: true,
                            ..ProjectPreferences::default()
                        },
                    )]
                    .into(),
                    groups: vec![ProjectGroup {
                        name: "Clients".into(),
                        collapsed: true,
                    }],
                },
                cx,
            );
        });
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.dispatch_action(crate::app::tabs::TabAction::New);
    visual.run_until_parked();
    visual.simulate_input("Keep the original draft");
    visual.simulate_keystrokes(SWITCH);
    visual.simulate_input("mobile CLIENTS labs");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-project-0").is_some());
    assert!(visual.debug_bounds("finder-project-1").is_none());
    assert!(ports.history_queries.lock().is_empty());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    let selected = view.read_with(cx, |main, app| {
        assert_eq!(main.open_tabs().count(), 2);
        assert_eq!(
            main.tab.composer.read(app).workspace_root().as_ref(),
            Some(&root)
        );
        assert_eq!(main.tab_title(&main.tab, app), "Studio mobile");
        let previous = main.open_tabs().find(|t| t.key() == start).unwrap();
        assert_eq!(
            previous.composer.read(app).prompt_text(app),
            "Keep the original draft"
        );
        assert_eq!(previous.composer.read(app).workspace_root(), None);
        main.tab.key()
    });
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("In progress");
    visual.simulate_keystrokes(SWITCH);
    visual.simulate_input("/studio/");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    visual.simulate_keystrokes(SWITCH);
    visual.simulate_input("labs");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert_eq!(main.open_tabs().count(), 3);
        assert_eq!(main.tab.key(), selected);
        assert_eq!(main.tab.composer.read(app).prompt_text(app), "In progress");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn project_chat_reuses_only_a_matching_unused_draft(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects(cx, ports.clone());
    cx.run_until_parked();
    let open = |cx: &mut TestAppContext, path: &str| {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.on_sidebar_event(&SidebarEvent::NewProjectChat(project(path)), window, cx);
                });
            })
            .unwrap();
        cx.run_until_parked();
        view.read_with(cx, |main, _| main.tab.key())
    };
    let first = open(cx, "/work/studio/app");
    assert_eq!(view.read_with(cx, |main, _| main.open_tabs().count()), 1);
    let second = open(cx, "/work/labs/app");
    assert_ne!(second, first);
    assert_eq!(open(cx, "/work/studio/app"), first);
    assert_eq!(open(cx, "/work/studio/app"), first);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Unsent work");
    visual.run_until_parked();
    assert_ne!(open(cx, "/work/studio/app"), first);
    view.read_with(cx, |main, app| {
        assert_eq!(main.open_tabs().count(), 3);
        let original = main.open_tabs().find(|tab| tab.key() == first).unwrap();
        assert_eq!(original.composer.read(app).prompt_text(app), "Unsent work");
        assert_eq!(main.tab.composer.read(app).prompt_text(app), "");
        assert_eq!(
            main.tab.composer.read(app).workspace_root(),
            Some("/work/studio/app".into())
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn project_history_filters_stay_local_and_only_apply_to_chats(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(344.), px(456.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(SWITCH);
    visual.simulate_input("labs");
    visual.run_until_parked();
    let bounds = visual.debug_bounds("finder-dialog").unwrap();
    for id in [
        "finder-project-0",
        "finder-project-chat-0",
        "finder-project-history-0",
        "finder-actions",
    ] {
        let item = visual.debug_bounds(id).unwrap();
        assert!(
            item.left() >= bounds.left() && item.right() <= bounds.right(),
            "{id}"
        );
    }
    visual.simulate_keystrokes("alt-enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("project-history-scope").is_some());
    let root = std::path::PathBuf::from("/work/labs/app");
    assert_eq!(
        ports
            .history_queries
            .lock()
            .last()
            .unwrap()
            .1
            .workspace_root
            .as_ref(),
        Some(&root)
    );
    visual.simulate_input("preview");
    click(&mut visual, "filter-assistant");
    click(&mut visual, "filter-archive");
    let (phrase, filter) = ports.history_queries.lock().last().unwrap().clone();
    assert_eq!(phrase, "preview");
    assert_eq!(filter.workspace_root, Some(root));
    assert!(filter.archived);
    assert_eq!(filter.role, Some(MessageRole::Assistant));
    assert!(visual.debug_bounds("save-history-query").is_none());
    click(&mut visual, "clear-project-history");
    let (_, filter) = ports.history_queries.lock().last().unwrap().clone();
    assert!(filter.workspace_root.is_none());
    assert!(filter.archived);
    assert_eq!(filter.role, Some(MessageRole::Assistant));
    visual.simulate_keystrokes("escape");
    view.read_with(cx, |main, app| {
        assert!(main.tab.composer.read(app).workspace_root().is_none());
        assert_eq!(main.open_tabs().count(), 1);
    });
    assert!(ports.saved_queries.lock().is_empty());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn project_history_new_chat_preserves_the_searched_folder(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(SWITCH);
    visual.simulate_input("studio");
    visual.run_until_parked();
    click(&mut visual, "finder-project-history-0");
    click(&mut visual, "finder-new-chat");
    view.read_with(cx, |main, app| {
        assert!(!main.finder_open.is_open());
        assert_eq!(
            main.tab.composer.read(app).workspace_root(),
            Some("/work/studio/app".into())
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn moved_or_forgotten_folders_cannot_be_regranted_by_new_project_chat(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects(cx, ports.clone());
    cx.run_until_parked();
    ports
        .project_roots
        .lock()
        .push_back(Box::pin(async { Ok("/work/moved".into()) }));
    for path in ["/work/labs/app", "/work/forgotten"] {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.open_project_chat(project(path), window, cx);
                });
            })
            .unwrap();
        cx.run_until_parked();
        view.read_with(cx, |main, app| {
            assert_eq!(main.open_tabs().count(), 1);
            assert!(main.tab.composer.read(app).workspace_root().is_none());
            assert_eq!(main.operation, Operation::Idle);
        });
    }
    assert_eq!(ports.projects.lock().len(), 2);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn a_late_project_lookup_does_not_replace_a_newer_navigation(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects(cx, ports.clone());
    cx.run_until_parked();
    let first = project("/work/labs/app");
    let second = project("/work/studio/app");
    let (send, receive) = futures_channel::oneshot::channel();
    ports
        .project_roots
        .lock()
        .push_back(Box::pin(async move { Ok(receive.await.unwrap()) }));
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.open_project_chat(first.clone(), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.operation, Operation::OpeningProject);
    });
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.open_project_chat(second.clone(), window, cx);
            });
        })
        .unwrap();
    send.send(first.root).unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, app| {
        assert_eq!(main.operation, Operation::Idle);
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(
            main.tab.composer.read(app).workspace_root(),
            Some(second.root)
        );
    });
}

#[gpui_kit::test]
fn sidebar_checks_the_registration_before_attaching_and_links_to_changes(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(1320.), px(840.)));
    cx.run_until_parked();
    let activate = |cx: &mut TestAppContext, saved: Project| {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.on_sidebar_event(&SidebarEvent::ActivateProject(saved), window, cx);
                });
            })
            .unwrap();
        cx.run_until_parked();
    };
    let mut stale = project("/work/labs/app");
    stale.added_at = Timestamp(0);
    activate(cx, stale);
    view.read_with(cx, |main, app| {
        assert!(main.tab.composer.read(app).workspace_root().is_none());
        assert!(main.tab.composer.read(app).inline_error().is_some());
    });
    let current = project("/work/studio/app");
    activate(cx, current.clone());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "project-git-changes");
    view.read_with(cx, |main, app| {
        assert!(main.tab.workbench_open);
        assert_eq!(
            main.tab.composer.read(app).workspace_root(),
            Some(current.root)
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn providers_without_project_tools_can_search_without_granting_access(cx: &mut TestAppContext) {
    let ports = registered();
    cx.update(|cx| crate::settings::set_active_backend(ChatBackend::Ollama, cx));
    let (window, view) = setup_with_projects(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(SWITCH);
    visual.simulate_input("labs");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-project-chat-0").is_none());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("project-history-scope").is_some());
    assert!(visual.debug_bounds("finder-new-chat").is_none());
    visual.simulate_keystrokes("enter");
    view.read_with(cx, |main, app| {
        assert!(main.finder_open.is_open());
        assert!(main.tab.composer.read(app).workspace_root().is_none());
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn returning_to_a_project_refreshes_its_checkout_even_with_changes_closed(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects(cx, ports.clone());
    cx.run_until_parked();
    let first = project("/work/labs/app");
    for saved in [first.clone(), project("/work/studio/app")] {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| main.open_project_chat(saved, window, cx));
            })
            .unwrap();
        cx.run_until_parked();
    }
    *ports.checkout_branch.lock() = Some("feature/dock".into());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(SWITCH);
    visual.simulate_input("labs");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("project-git-changes").is_some());
    view.read_with(cx, |main, app| {
        let bench = main.tab.workbench.as_ref().unwrap();
        assert!(!main.tab.workbench_open);
        let (root, label) = bench.read(app).project_git().unwrap();
        assert_eq!(root, first.root);
        assert!(label.unwrap().contains("feature/dock"));
    });
}
