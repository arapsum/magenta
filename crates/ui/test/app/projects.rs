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
                    main.on_sidebar_event(&SidebarEvent::AttachProject(saved), window, cx);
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

#[gpui_kit::test]
fn sidebar_project_navigation_keeps_the_previous_chat_out_of_the_project(cx: &mut TestAppContext) {
    let ports = registered();
    let root = project("/work/labs/app").root;
    let mut work = summary(2, "Hono CRUD Backend");
    work.mode = ConversationMode::Agent;
    work.workspace_root = Some(root.clone());
    ports.summaries.lock().extend([summary(1, "Trees"), work]);
    let mut project_page = page(2);
    project_page.conversation.mode = ConversationMode::Agent;
    project_page.conversation.workspace_root = Some(root.clone());
    for saved in [page(1), project_page] {
        ports
            .loads
            .lock()
            .push_back(Box::pin(async move { Ok(saved) }));
    }
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(1320.), px(840.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "sidebar-conversation-1");
    let plain_tab = view.read_with(cx, |main, _| main.tab.key());
    click(&mut visual, "project-row-/work/labs/app");
    view.read_with(cx, |main, app| {
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(main.tab.composer.read(app).workspace_root(), None);
    });
    click(&mut visual, "sidebar-conversation-2");
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.id, Some(ConversationId(2)));
        assert_eq!(
            main.tab.composer.read(app).workspace_root().as_ref(),
            Some(&root)
        );
    });
    click(&mut visual, "sidebar-conversation-1");
    assert!(visual.debug_bounds("tab-project-0").is_none());
    assert!(visual.debug_bounds("tab-project-1").is_some());
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.key(), plain_tab);
        assert_eq!(main.tab.id, Some(ConversationId(1)));
        assert_eq!(main.tab.composer.read(app).workspace_root(), None);
        assert_eq!(main.tab.composer.read(app).mode(), ConversationMode::Chat);
        assert_eq!(main.sidebar.read(app).active_project(), None);
        assert!(!main.tab.workbench_open);
        let work = main.tab_for_conversation(ConversationId(2)).unwrap();
        assert_eq!(work.composer.read(app).workspace_root(), Some(root));
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn opening_an_empty_project_keeps_a_plain_draft_in_its_own_tab(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(1320.), px(840.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "sidebar-new-chat");
    visual.simulate_input("Why do trees grow rings?");
    visual.run_until_parked();
    let original = view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Why do trees grow rings?"
        );
        main.tab.key()
    });
    click(&mut visual, "project-row-/work/labs/app");
    click(&mut visual, "project-row-/work/labs/app");
    view.read_with(cx, |main, app| {
        assert_eq!(main.open_tabs().count(), 2);
        assert_eq!(
            main.tab.composer.read(app).workspace_root(),
            Some("/work/labs/app".into())
        );
        let draft = main
            .open_tabs()
            .find(|tab| tab.key() == original)
            .unwrap()
            .composer
            .read(app);
        assert_eq!(draft.workspace_root(), None);
        assert_eq!(draft.prompt_text(app), "Why do trees grow rings?");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn choosing_a_project_from_agents_preserves_both_drafts(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(1320.), px(840.)));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "sidebar-new-chat");
    visual.simulate_input("Keep this chat");
    visual.run_until_parked();
    let original = view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep this chat"
        );
        main.tab.key()
    });
    let folder = std::path::PathBuf::from("/work/labs/app");
    visual.update(|w, cx| {
        view.update(cx, |main, cx| {
            main.start_agent_setup(Some(folder.clone()), "Keep this brief".into(), w, cx);
        });
    });
    visual.run_until_parked();
    click(&mut visual, "add-project");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| None);
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_some());
    assert_eq!(view.read_with(cx, |main, _| main.tab.key()), original);
    click(&mut visual, "add-project");
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec!["/work/new".into()]));
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_none());
    view.read_with(cx, |main, cx| {
        assert_eq!(
            main.tab.composer.read(cx).workspace_root(),
            Some("/work/new".into())
        );
        let previous = main.open_tabs().find(|t| t.key() == original).unwrap();
        assert_eq!(previous.composer.read(cx).prompt_text(cx), "Keep this chat");
        assert_eq!(previous.composer.read(cx).workspace_root(), None);
        #[cfg(unix)]
        assert_eq!(
            main.test_launch_draft(cx),
            Some((folder, "Keep this brief".into()))
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn a_late_sidebar_folder_choice_leaves_the_newer_chat_alone(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(1320.), px(840.)));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "sidebar-agents");
    click(&mut visual, "add-project");
    assert!(cx.did_prompt_for_paths());
    click(&mut visual, "sidebar-new-chat");
    visual.simulate_input("A different plan");
    cx.simulate_path_prompt_response(|_| Some(vec!["/work/old".into()]));
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert!(main.sidebar_picker.is_none());
        assert_eq!(main.tab.composer.read(cx).workspace_root(), None);
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "A different plan"
        );
    });
    assert_eq!(ports.projects.lock().len(), 2);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn attaching_and_reselecting_the_current_project_returns_from_agents(cx: &mut TestAppContext) {
    let ports = registered();
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(1320.), px(840.)));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let original = view.read_with(cx, |main, _| main.tab.key());
    let folder = project("/work/labs/app");
    click(&mut visual, "sidebar-agents");
    visual.update(|w, cx| {
        view.update(cx, |main, cx| {
            main.on_sidebar_event(&SidebarEvent::AttachProject(folder.clone()), w, cx);
        });
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_none());
    visual.simulate_input("Check");
    click(&mut visual, "sidebar-agents");
    visual.simulate_keystrokes(SWITCH);
    visual.simulate_input("labs");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("coding-agents").is_none());
    visual.simulate_input(" this");
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.key(), original);
        assert_eq!(
            main.tab.composer.read(cx).workspace_root(),
            Some(folder.root)
        );
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Check this");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn adding_a_sidebar_folder_does_not_attach_it_to_the_current_chat(cx: &mut TestAppContext) {
    use crate::components::prompt_input::AgentCapability;
    let ports = registered();
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(1)) }));
    let (window, view) = setup_with_projects(cx, ports);
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.navigate(Some(ConversationId(1)), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.composer.update(cx, |composer, cx| {
                    composer.set_agent_capability(AgentCapability::Files, cx);
                });
                main.on_sidebar_event(&SidebarEvent::AddProject, window, cx);
            });
        })
        .unwrap();
    assert!(cx.did_prompt_for_paths());
    cx.simulate_path_prompt_response(|_| Some(vec!["/work/new".into()]));
    cx.run_until_parked();
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.id, None);
        assert_eq!(
            main.tab.composer.read(app).workspace_root(),
            Some("/work/new".into())
        );
        let plain = main.tab_for_conversation(ConversationId(1)).unwrap();
        assert_eq!(plain.composer.read(app).workspace_root(), None);
    });
}
