use super::*;

#[gpui_kit::test]
fn first_run_setup_is_visible_until_acknowledged(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("setup-readiness-panel").is_some());

    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.acknowledge_setup(false, window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    visual.run_until_parked();

    assert!(visual.debug_bounds("setup-readiness-panel").is_none());
    assert!(
        ports
            .saved_settings
            .lock()
            .last()
            .is_some_and(|settings| settings.onboarding.is_setup_acknowledged())
    );
}

#[gpui_kit::test]
fn connected_account_and_effective_model_make_chat_ready(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: Some("Test User".to_owned()),
        email: Some("test@example.com".to_owned()),
        plan: None,
    });
    ports.models.lock().push(model("gpt-test"));
    let (_, view) = setup(cx, ports);
    cx.run_until_parked();

    view.read_with(cx, |main, cx| {
        let readiness = main.setup_readiness(cx);
        assert!(readiness.chat_ready);
        assert_eq!(
            readiness.primary_action,
            crate::app::setup::SetupPrimaryAction::Finish
        );
        assert_eq!(
            readiness.commands.state,
            crate::app::setup::SetupItemState::Unavailable
        );
        assert_eq!(
            readiness.bubblewrap.state,
            crate::app::setup::SetupItemState::Unavailable
        );
    });
}

#[gpui_kit::test]
fn model_catalog_failure_does_not_sign_out_the_connected_account(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: Some("Test User".to_owned()),
        email: Some("test@example.com".to_owned()),
        plan: None,
    });
    ports.fail_models.store(true, Ordering::SeqCst);
    let (_, view) = setup(cx, ports);
    cx.run_until_parked();

    view.read_with(cx, |main, cx| {
        assert!(matches!(
            main.account_state,
            super::super::AccountState::Connected(_)
        ));
        assert!(matches!(
            main.model_catalog_state,
            super::super::ModelCatalogState::Failed(_)
        ));
        let readiness = main.setup_readiness(cx);
        assert_eq!(
            readiness.primary_action,
            crate::app::setup::SetupPrimaryAction::ReloadModels
        );
    });
}

#[gpui_kit::test]
fn acknowledged_setup_stays_out_of_the_new_chat_surface(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, _) = setup(cx, ports);
    cx.run_until_parked();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("setup-readiness-panel").is_none());
}

#[gpui_kit::test]
fn failed_acknowledgement_keeps_setup_visible(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.fail_settings_save.store(true, Ordering::SeqCst);
    let (window, view) = setup(cx, ports);
    cx.run_until_parked();

    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.acknowledge_setup(false, window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();

    view.read_with(cx, |main, cx| {
        let readiness = main.setup_readiness(cx);
        assert!(!readiness.acknowledged);
        assert_eq!(
            readiness.error.map(|error| error.code),
            Some("MAG-SETUP-SAVE")
        );
    });
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("setup-readiness-panel").is_some());
}

#[gpui_kit::test]
fn new_chat_layout_keeps_primary_content_visible(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .summaries
        .lock()
        .extend([summary(1, "A recent thread"), summary(2, "Another thread")]);
    let (window, _) = setup(cx, ports);
    cx.run_until_parked();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();

    let start = visual
        .debug_bounds("new-chat-start-content")
        .expect("the new-chat start content should be rendered");
    let composer = visual
        .debug_bounds("prompt-composer-surface")
        .expect("the prompt composer should be rendered");
    let account = visual
        .debug_bounds("account-dropdown-trigger")
        .expect("the sidebar account control should be rendered");

    assert!(start.origin.x >= px(272.));
    assert!(composer.origin.y >= px(32.));
    assert!(composer.origin.y + composer.size.height <= px(700.));
    assert!(composer.size.width <= px(672.));
    assert!(account.origin.y + account.size.height <= px(700.));
}

#[gpui_kit::test]
fn narrow_new_chat_layout_keeps_the_composer_in_view(cx: &mut TestAppContext) {
    let (window, _) = setup_at(cx, Arc::new(TestPorts::default()), size(px(680.), px(640.)));
    cx.run_until_parked();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();

    let start = visual
        .debug_bounds("new-chat-start-content")
        .expect("the narrow start content should be rendered");
    let composer = visual
        .debug_bounds("prompt-composer-surface")
        .expect("the narrow prompt composer should be rendered");

    assert!(start.origin.x >= px(16.));
    assert!(composer.origin.y >= px(32.));
    assert!(composer.origin.y + composer.size.height <= px(640.));
    assert!(composer.size.width <= px(616.));
    assert!(visual.debug_bounds("account-dropdown-trigger").is_none());
}

#[gpui_kit::test]
fn initialization_failure_can_be_retried_without_demo_history(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.fail_initialize.store(true, Ordering::SeqCst);
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.storage_ready, StorageState::Failed);
        assert!(main.tab.id.is_none());
    });
    ports.fail_initialize.store(false, Ordering::SeqCst);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| main.load_history(window, cx));
        })
        .unwrap();
    cx.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.storage_ready.is_ready()));
}

#[gpui_kit::test]
fn stale_and_failed_loads_keep_the_correct_selection(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (sender, receiver) = futures_channel::oneshot::channel();
    ports
        .loads
        .lock()
        .push_back(Box::pin(async move { receiver.await.unwrap() }));
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(2)) }));
    let (window, view) = setup(cx, ports);
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.navigate(Some(ConversationId(1)), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.tab.id.is_none()));
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.navigate(Some(ConversationId(2)), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    let _ = sender.send(Ok(page(1)));
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, _| main.tab.id),
        Some(ConversationId(2))
    );
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.navigate(Some(ConversationId(3)), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab.id, Some(ConversationId(2)));
        assert!(main.loading_conversation.is_none());
    });
}

#[gpui_kit::test]
fn switching_conversations_keeps_the_workbench_with_its_own_tab(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(2)) }));
    let (window, view) = setup_with_projects(cx, ports);
    cx.run_until_parked();

    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let workbench = main.tab.workbench.clone().unwrap();
                workbench.update(cx, |workbench, cx| {
                    workbench.show_change(
                        AgentWorkspaceChange {
                            call_id: "call-1".to_owned(),
                            path: "src/lib.rs".to_owned(),
                            kind: WorkspaceChangeKind::Modify,
                            content: "fn main() {}".to_owned(),
                            diff: String::new(),
                            state: WorkspaceChangeState::Committed,
                            error: None,
                        },
                        window,
                        cx,
                    );
                });
                main.tab.id = Some(ConversationId(1));
                main.tab.workbench_open = true;

                main.navigate(Some(ConversationId(2)), window, cx);
                assert!(
                    main.tab.workbench_open,
                    "keep the current tab until the load succeeds"
                );
            });
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert_eq!(main.tab.id, Some(ConversationId(2)));
                assert!(!main.tab.workbench_open);
                assert_eq!(main.tab.workbench.as_ref().unwrap().read(cx).tab_count(), 0);
                main.navigate(Some(ConversationId(1)), window, cx);
                assert!(main.tab.workbench_open);
                assert_eq!(main.tab.workbench.as_ref().unwrap().read(cx).tab_count(), 1);
            });
        })
        .unwrap();
}

#[gpui_kit::test]
fn contextual_workbench_fills_the_right_edge_of_a_wide_window(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_with_projects_at(cx, ports, size(px(2000.), px(800.)));
    cx.run_until_parked();

    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.sidebar.update(cx, |sidebar, cx| {
                    sidebar.toggle_collapsed(cx);
                    sidebar.set_active_project(Some(std::path::PathBuf::from("/workspace")), cx);
                });
                main.tab
                    .workbench
                    .clone()
                    .unwrap()
                    .update(cx, |workbench, cx| {
                        workbench.show_change(
                            AgentWorkspaceChange {
                                call_id: "call-1".to_owned(),
                                path: "src/lib.rs".to_owned(),
                                kind: WorkspaceChangeKind::Modify,
                                content: "fn main() {}".to_owned(),
                                diff: String::new(),
                                state: WorkspaceChangeState::Committed,
                                error: None,
                            },
                            window,
                            cx,
                        );
                    });
                main.tab.workbench_open = true;
            });
        })
        .unwrap();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let workbench = visual
        .debug_bounds("agent-workbench")
        .expect("the code workbench should be rendered");
    let composer = visual.debug_bounds("prompt-composer-surface").unwrap();
    assert!(composer.right() <= workbench.left());
    assert!(workbench.size.width > px(960.));
    assert!((workbench.right() - px(2000.)).abs() <= px(1.));
}

#[gpui_kit::test]
fn failed_finalization_remains_retryable_after_navigation(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.fail_save.store(true, Ordering::SeqCst);
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let response = Message {
        id: MessageId(7),
        conversation_id: ConversationId(1),
        role: MessageRole::Assistant,
        command_id: None,
        content: "A response to preserve".into(),
        status: MessageStatus::Complete,
        attachments: Vec::new(),
        generation_outcome: None,
        failure: None,
        assistant_trace: AssistantTrace::default(),
    };
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.id = Some(ConversationId(1));
                main.tab
                    .conversation
                    .update(cx, |conversation, cx| conversation.load_page(page(1), cx));
                main.save_response(response.clone(), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert_eq!(
                    main.response_runs.message_for_save(MessageId(7)).as_ref(),
                    Some(&response)
                );
                assert!(main.response_runs.has_unsaved_for(Some(ConversationId(1))));
                assert_eq!(main.operation, Operation::Idle);
                main.navigate(None, window, cx);
                assert_eq!(main.tab.id, None);
                assert!(!main.request_close(window, cx));
                main.navigate(Some(ConversationId(1)), window, cx);
            });
        })
        .unwrap();
    ports.fail_save.store(false, Ordering::SeqCst);
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| main.retry_save(window, cx));
        })
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert!(!main.response_runs.has_unsaved_for(Some(ConversationId(1))));
        assert_eq!(main.tab.id, Some(ConversationId(1)));
    });
    assert_eq!(ports.saves.lock().as_slice(), &[response.clone(), response]);
}

#[gpui_kit::test]
fn delete_confirmation_removes_the_thread_and_clears_the_active_view(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.summaries.lock().push(summary(1, "Delete me"));
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();

    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.id = Some(ConversationId(1));
                main.tab
                    .conversation
                    .update(cx, |conversation, cx| conversation.load_page(page(1), cx));
                main.sidebar.update(cx, |sidebar, cx| {
                    sidebar.set_active(Some(ConversationId(1)), cx);
                });
                main.confirm_delete_conversation(ConversationId(1), window, cx);
            });
        })
        .unwrap();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(view.read_with(cx, |main, _| main.pending_deletion.is_some()));

    let delete_bounds = visual
        .debug_bounds("confirm-delete-conversation")
        .expect("the delete confirmation button should be rendered");
    visual.simulate_click(delete_bounds.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();

    assert_eq!(ports.deleted.lock().as_slice(), &[ConversationId(1)]);
    view.read_with(cx, |main, _| {
        assert!(main.tab.id.is_none());
        assert!(main.pending_deletion.is_none());
        assert_eq!(main.operation, Operation::Idle);
    });
}

#[gpui_kit::test]
fn selecting_cancelling_and_detaching_a_project_preserves_the_active_chat(cx: &mut TestAppContext) {
    use crate::components::prompt_input::AgentCapability;
    use std::path::PathBuf;

    let ports = Arc::new(TestPorts::default());
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(7)) }));
    let another = Project {
        name: "Another".into(),
        root: "/example/another".into(),
        added_at: Timestamp(1),
        last_opened_at: Timestamp(1),
    };
    ports.projects.lock().push(another.clone());
    let (window, view) = setup_with_projects(cx, ports);
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.navigate(Some(ConversationId(7)), window, cx);
                main.tab.composer.update(cx, |composer, cx| {
                    composer.set_agent_capability(AgentCapability::Files, cx);
                });
            });
        })
        .unwrap();
    cx.run_until_parked();

    let root = PathBuf::from("/example/project");
    for selection in [Some(vec![root.clone()]), None] {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| main.choose_project(window, cx));
            })
            .unwrap();
        assert!(cx.did_prompt_for_paths());
        cx.simulate_path_prompt_response(|options| {
            assert!(options.directories && !options.files && !options.multiple);
            selection
        });
        cx.run_until_parked();
        view.read_with(cx, |main, cx| {
            assert_eq!(main.tab.id, Some(ConversationId(7)));
            assert_eq!(
                main.tab.composer.read(cx).workspace_root(),
                Some(root.clone())
            );
            assert_eq!(main.sidebar.read(cx).active_project(), Some(root.clone()));
            assert!(main.tab.composer.read(cx).can_change_project());
        });
    }

    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert!(!main.replay_project_matches(cx));
                assert_eq!(
                    main.tab.composer.read(cx).inline_error(),
                    Some(crate::error::PROJECT_CHANGED)
                );
                main.attach_project(another.clone(), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                assert_eq!(
                    main.tab.composer.read(cx).workspace_root(),
                    Some("/example/another".into())
                );
                main.tab.workbench_open = true;
                main.tab.composer.update(cx, |composer, cx| {
                    composer.prepare_model_retry(MessageId(41), window, cx);
                    composer.detach_project(cx);
                });
            });
        })
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(main.tab.composer.read(cx).workspace_root(), None);
        assert!(!main.tab.composer.read(cx).is_model_retry());
        assert!(main.tab.composer.read(cx).inline_error().is_none());
        assert_eq!(main.sidebar.read(cx).active_project(), None);
        assert!(!main.tab.workbench_open);
    });
}

#[gpui_kit::test]
fn navigation_restores_the_draft_project_and_deletion_clears_it(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.summaries.lock().push(summary(7, "Draft"));
    for id in [7, 8] {
        ports
            .loads
            .lock()
            .push_back(Box::pin(async move { Ok(page(id)) }));
    }
    let (window, view) = setup_with_projects(cx, ports);
    cx.run_until_parked();
    let root = std::path::PathBuf::from("/example/project");
    for (index, id) in [7, 8, 7].into_iter().enumerate() {
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.navigate(Some(ConversationId(id)), window, cx);
                });
            })
            .unwrap();
        cx.run_until_parked();
        window
            .update(cx, |_, window, cx| {
                view.update(cx, |main, cx| {
                    if index == 0 {
                        main.set_project(
                            Some(Project {
                                name: "Project".into(),
                                root: root.clone(),
                                added_at: Timestamp(1),
                                last_opened_at: Timestamp(1),
                            }),
                            window,
                            cx,
                        );
                        main.tab.composer.update(cx, |composer, cx| {
                            composer.prepare_continuation("Unsent", window, cx);
                        });
                    }
                    let expected = (id == 7).then(|| root.clone());
                    assert_eq!(main.tab.composer.read(cx).has_draft(cx), id == 7);
                    assert_eq!(main.tab.composer.read(cx).workspace_root(), expected);
                    assert_eq!(main.sidebar.read(cx).active_project(), expected);
                    if index == 2 {
                        main.confirm_delete_conversation(ConversationId(7), window, cx);
                        main.confirm_pending_deletion(window, cx);
                    }
                });
            })
            .unwrap();
    }
    cx.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.id, Some(ConversationId(8)));
        assert_eq!(main.open_tabs().count(), 1);
        assert!(!main.tab.composer.read(cx).has_draft(cx));
        assert!(main.tab.composer.read(cx).workspace_root().is_none());
        assert!(main.sidebar.read(cx).active_project().is_none());
    });
}

#[gpui_kit::test]
fn contextual_files_keep_chat_on_the_left_with_either_sidebar_preference(cx: &mut TestAppContext) {
    let (window, view) = setup_with_projects_at(
        cx,
        Arc::new(TestPorts::default()),
        size(px(1050.), px(760.)),
    );
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.workbench_open = true;
                assert!(!main.compact_workbench(window, cx));
                cx.notify();
            });
        })
        .unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let files = visual.debug_bounds("agent-workbench").unwrap();
    assert!(files.right() <= px(1050.));
    assert!(
        visual
            .debug_bounds("prompt-composer-surface")
            .unwrap()
            .right()
            <= files.left()
    );
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.sidebar.update(
                    cx,
                    crate::components::sidebar::SidebarView::toggle_collapsed,
                );
                assert!(!main.compact_workbench(window, cx));
                cx.notify();
            });
        })
        .unwrap();
    visual.run_until_parked();
    let files = visual.debug_bounds("agent-workbench").unwrap();
    let composer = visual.debug_bounds("prompt-composer-surface").unwrap();
    assert!(composer.right() <= files.left());
    assert!(files.right() <= px(1050.));
}
