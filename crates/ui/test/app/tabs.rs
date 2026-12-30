use super::super::history::Navigation;
use super::*;

mod sessions;

#[cfg(target_os = "macos")]
const NEW: &str = "cmd-t";
#[cfg(not(target_os = "macos"))]
const NEW: &str = "ctrl-t";
#[cfg(target_os = "macos")]
const CLOSE: &str = "cmd-w";
#[cfg(not(target_os = "macos"))]
const CLOSE: &str = "ctrl-w";
#[cfg(target_os = "macos")]
const REOPEN: &str = "cmd-shift-t";
#[cfg(not(target_os = "macos"))]
const REOPEN: &str = "ctrl-shift-t";
#[cfg(target_os = "macos")]
const MOVE_LEFT: &str = "cmd-shift-pageup";
#[cfg(not(target_os = "macos"))]
const MOVE_LEFT: &str = "ctrl-shift-pageup";
#[cfg(target_os = "macos")]
const MOVE_RIGHT: &str = "cmd-shift-pagedown";
#[cfg(not(target_os = "macos"))]
const MOVE_RIGHT: &str = "ctrl-shift-pagedown";

fn open_tab_order(main: &MainView) -> Vec<u64> {
    main.open_tabs()
        .map(super::super::ConversationTab::key)
        .collect()
}

#[gpui_kit::test]
fn pinned_and_unpinned_tabs_reorder_independently_and_preserve_the_active_draft(
    cx: &mut TestAppContext,
) {
    use super::super::tabs::TabAction;

    let ports = Arc::new(TestPorts::default());
    let mut thread = summary(7, "Pinned in sidebar");
    thread.pinned = true;
    ports.summaries.lock().push(thread);
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(7)) }));
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.navigate(Some(ConversationId(7)), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    let first = view.read_with(cx, |main, _| {
        assert!(!main.tab.pinned);
        main.tab.key()
    });

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(NEW);
    let second = view.read_with(cx, |main, _| main.tab.key());
    visual.simulate_input("Unsent question");
    visual.simulate_keystrokes(NEW);
    let third = view.read_with(cx, |main, _| main.tab.key());
    visual.dispatch_action(TabAction::TogglePin);
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, _| open_tab_order(main)),
        vec![third, first, second]
    );

    visual.simulate_input("Pinned draft");
    visual.simulate_keystrokes(NEW);
    let fourth = view.read_with(cx, |main, _| main.tab.key());
    visual.dispatch_action(TabAction::TogglePin);
    visual.run_until_parked();
    visual.simulate_keystrokes(MOVE_LEFT);
    visual.simulate_keystrokes(MOVE_LEFT);
    assert_eq!(
        view.read_with(cx, |main, _| open_tab_order(main)),
        vec![fourth, third, first, second]
    );

    visual.simulate_keystrokes("ctrl-shift-tab");
    visual.simulate_keystrokes(MOVE_LEFT);
    visual.simulate_keystrokes(MOVE_LEFT);
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.key(), second);
        assert_eq!(open_tab_order(main), vec![fourth, third, second, first]);
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Unsent question"
        );
    });
    visual.simulate_keystrokes(MOVE_RIGHT);
    visual.simulate_input(" remains editable");
    view.read_with(cx, |main, app| {
        assert_eq!(main.tab.key(), second);
        assert_eq!(open_tab_order(main), vec![fourth, third, first, second]);
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Unsent question remains editable"
        );
        assert!(!main.tab_for_conversation(ConversationId(7)).unwrap().pinned);
    });
    assert!(ports.summaries.lock()[0].pinned);
}

#[gpui_kit::test]
fn narrow_tab_menu_pins_and_unpins_without_switching_tabs(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, Arc::new(TestPorts::default()), size(px(420.), px(620.)));
    cx.run_until_parked();
    let first = view.read_with(cx, |main, _| main.tab.key());
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(NEW);
    visual.run_until_parked();
    visual.simulate_input("First draft");
    visual.simulate_keystrokes(NEW);
    let second = view.read_with(cx, |main, _| main.tab.key());
    for pinned in [true, false] {
        let menu = visual.debug_bounds("conversation-tab-menu").unwrap();
        visual.simulate_click(menu.center(), gpui_kit::Modifiers::default());
        visual.run_until_parked();
        visual.simulate_keystrokes("down down down enter");
        visual.run_until_parked();
        view.read_with(cx, |main, _| {
            assert_eq!(main.tab.key(), second);
            assert_eq!(main.tab.pinned, pinned);
            assert_eq!(open_tab_order(main), vec![second, first]);
        });
        assert!(visual.debug_bounds("conversation-tab-0").is_some());
    }
}

#[gpui_kit::test]
fn drafts_cycle_in_visual_order_and_closing_selects_a_neighbor(cx: &mut TestAppContext) {
    let (window, view) = setup(cx, Arc::new(TestPorts::default()));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(NEW);
    visual.run_until_parked();
    let mut order = Vec::new();
    for i in 0..4 {
        if i > 0 {
            visual.simulate_input("Earlier draft");
            visual.simulate_keystrokes(NEW);
            visual.run_until_parked();
        }
        order.push(view.read_with(cx, |main, _| main.tab.key()));
    }
    assert_ne!(order[0], order[1]);
    assert!(visual.debug_bounds("tab-draft-3").is_none());
    assert!(visual.debug_bounds("tab-model-3").is_none());
    visual.simulate_input("Independent draft");
    visual.run_until_parked();
    assert!(visual.debug_bounds("tab-draft-3").is_some());
    visual.simulate_keystrokes("ctrl-tab");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.key(), order[0]);
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Earlier draft");
        assert_eq!(
            main.open_tabs()
                .map(super::super::ConversationTab::key)
                .collect::<Vec<_>>(),
            order
        );
    });
    visual.simulate_keystrokes("ctrl-shift-tab");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.key(), order[3]);
        assert!(main.tab.composer.read(cx).has_draft(cx));
    });
    visual.simulate_keystrokes(CLOSE);
    visual.run_until_parked();
    assert_eq!(view.read_with(cx, |main, _| main.tab.key()), order[2]);
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-a backspace"
    } else {
        "ctrl-a backspace"
    });
    visual.run_until_parked();
    visual.simulate_keystrokes(REOPEN);
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert!(main.tab.composer.read(cx).has_draft(cx));
    });
    visual.simulate_keystrokes("ctrl-shift-tab");
    visual.simulate_keystrokes(CLOSE);
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert!(main.tab.composer.read(cx).has_draft(cx));
        assert_eq!(main.open_tabs().count(), 2);
    });
}

#[gpui_kit::test]
fn closing_the_last_chat_keeps_history_and_reopening_restores_its_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    for _ in 0..2 {
        ports
            .loads
            .lock()
            .push_back(Box::pin(async { Ok(page(7)) }));
    }
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.navigate(Some(ConversationId(7)), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("remember my question");
    visual.simulate_keystrokes(CLOSE);
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 1);
        assert!(main.tab.id.is_none());
        assert!(!main.tab.composer.read(cx).has_draft(cx));
    });
    visual.simulate_keystrokes(REOPEN);
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert!(main.tab.composer.read(cx).has_draft(cx));
    });
    assert!(ports.deleted.lock().is_empty());
}

#[gpui_kit::test]
fn delayed_history_and_background_file_changes_cannot_replace_the_selected_tab(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    ports
        .loads
        .lock()
        .push_back(Box::pin(async { Ok(page(3)) }));
    let (window, view) = setup_with_projects(cx, ports);
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.id = Some(ConversationId(1));
                let first = main.tab.key();
                main.navigate(None, window, cx);
                let second = main.tab.key();
                main.navigate(Some(ConversationId(3)), window, cx);
                main.start_navigation(Navigation::SelectTab(second), window, cx);
                main.show_workspace_change(
                    ConversationId(1),
                    AgentWorkspaceChange {
                        call_id: "background".into(),
                        path: "README.md".into(),
                        kind: WorkspaceChangeKind::Modify,
                        content: "Project one".into(),
                        diff: String::new(),
                        state: WorkspaceChangeState::Committed,
                        error: None,
                    },
                    window,
                    cx,
                );
                assert!(!main.tab.workbench_open);
                assert!(!main.sidebar.read(cx).is_collapsed());
                assert_eq!(main.tab.workbench.as_ref().unwrap().read(cx).tab_count(), 0);
                main.start_navigation(Navigation::SelectTab(first), window, cx);
                assert!(main.tab.workbench_open);
                assert_eq!(main.tab.workbench.as_ref().unwrap().read(cx).tab_count(), 1);
            });
        })
        .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab.id, Some(ConversationId(1)));
        assert_eq!(main.open_tabs().count(), 2);
        assert!(main.loading_conversation.is_none());
    });
}

#[gpui_kit::test]
fn pointer_controls_open_switch_and_close_without_selecting_a_background_tab(
    cx: &mut TestAppContext,
) {
    let (window, view) = setup(cx, Arc::new(TestPorts::default()));
    cx.run_until_parked();
    let first = view.read_with(cx, |main, _| main.tab.key());
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(NEW);
    visual.run_until_parked();
    for prompt in ["First draft", "Second draft"] {
        visual.simulate_input(prompt);
        super::reuse_prompt::click(&mut visual, "new-conversation-tab");
    }
    for selector in ["conversation-tab-0", "close-conversation-tab-1"] {
        let bounds = visual
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("missing {selector}"));
        visual.simulate_click(bounds.center(), gpui_kit::Modifiers::default());
        visual.run_until_parked();
    }
    view.read_with(cx, |main, _| {
        assert_eq!(main.tab.key(), first);
        assert_eq!(main.open_tabs().count(), 2);
    });
}

#[gpui_kit::test]
fn single_titlebar_returns_the_full_content_height_in_both_sidebar_states(cx: &mut TestAppContext) {
    let (window, view) = setup(cx, Arc::new(TestPorts::default()));
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    for collapsed in [true, false] {
        let toggle = visual.debug_bounds("titlebar-sidebar-toggle").unwrap();
        let bar = crate::components::titlebar::TITLE_BAR_HEIGHT;
        let content = visual.debug_bounds("workspace-content").unwrap();
        assert_eq!(content.top(), bar);
        assert!(visual.debug_bounds("conversation-toolbar").is_none());
        for id in [
            "conversation-tab-0",
            "new-conversation-tab",
            "conversation-tab-menu",
            "titlebar-bookmarks",
            "titlebar-more",
        ] {
            let item = visual.debug_bounds(id).unwrap();
            assert!(
                item.top() >= px(0.) && item.bottom() <= bar,
                "{id} {item:?}"
            );
        }
        visual.simulate_click(toggle.center(), gpui_kit::Modifiers::default());
        visual.run_until_parked();
        view.read_with(cx, |main, cx| {
            assert_eq!(main.sidebar.read(cx).is_collapsed(), collapsed);
        });
        assert_eq!(
            visual.debug_bounds("account-dropdown-trigger").is_none(),
            collapsed
        );
    }
}

#[gpui_kit::test]
fn wide_titlebar_shortcuts_share_the_same_dialog_and_dismissal_paths(cx: &mut TestAppContext) {
    let (window, view) = setup_at(
        cx,
        Arc::new(TestPorts::default()),
        size(px(1280.), px(800.)),
    );
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let menu = visual.debug_bounds("conversation-tab-menu").unwrap();
    let split = visual.debug_bounds("titlebar-more").unwrap();
    visual.update(|w, _| {
        use gpui_kit::test::TestWindowExt as _;
        let ghost = w.find("titlebar-temporary");
        assert_eq!(ghost.label(), Some("Temporary chat"));
        assert!(ghost.description().unwrap().starts_with("Temporary chat ("));
        assert_eq!(
            ghost.bounds().size,
            w.find("titlebar-bookmarks").bounds().size
        );
    });
    for (button, panel) in [
        ("titlebar-temporary", "temporary-chat"),
        ("titlebar-bookmarks", "finder-dialog"),
    ] {
        let trigger = visual.debug_bounds(button).unwrap();
        assert!(menu.right() < trigger.left() && trigger.right() < split.left());
        visual.simulate_click(trigger.center(), gpui_kit::Modifiers::default());
        visual.run_until_parked();
        assert!(visual.debug_bounds(panel).is_some());
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        assert!(visual.debug_bounds(panel).is_none());
    }
    view.read_with(cx, |main, _| assert_eq!(main.open_tabs().count(), 1));
}

#[gpui_kit::test]
fn long_drafts_keep_a_short_new_chat_tab_readable(cx: &mut TestAppContext) {
    let (window, _) = setup_at(
        cx,
        Arc::new(TestPorts::default()),
        size(px(1460.), px(900.)),
    );
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(NEW);
    visual.run_until_parked();
    for _ in 0..4 {
        visual.simulate_input("Check the next build and draft release notes");
        visual.simulate_keystrokes(NEW);
        visual.run_until_parked();
    }
    let first = visual.debug_bounds("conversation-tab-0").unwrap();
    let last = visual.debug_bounds("conversation-tab-4").unwrap();
    let new = visual.debug_bounds("new-conversation-tab").unwrap();
    assert!(last.size.width >= px(120.));
    assert!(first.right() < last.left());
    assert!(last.right() <= new.left());
}

#[gpui_kit::test]
fn compact_tab_uses_the_space_available_when_the_sidebar_toggle_is_absent(cx: &mut TestAppContext) {
    let (window, _) = setup_at(cx, Arc::new(TestPorts::default()), size(px(360.), px(580.)));
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(NEW);
    visual.run_until_parked();
    visual.simulate_input("Plan the next release");
    visual.run_until_parked();
    assert!(visual.debug_bounds("titlebar-sidebar-toggle").is_none());
    let tab = visual.debug_bounds("conversation-tab-0").unwrap();
    let close = visual.debug_bounds("close-conversation-tab-0").unwrap();
    let new = visual.debug_bounds("new-conversation-tab").unwrap();
    assert!(tab.size.width >= px(105.));
    assert!(close.right() <= new.left());
}

#[gpui_kit::test]
fn two_compact_drafts_share_the_menu_padding_with_the_hidden_count(cx: &mut TestAppContext) {
    let (window, _) = setup_at(cx, Arc::new(TestPorts::default()), size(px(452.), px(620.)));
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(NEW);
    visual.run_until_parked();
    visual.simulate_input("First draft");
    visual.run_until_parked();
    visual.simulate_keystrokes(NEW);
    visual.run_until_parked();
    visual.simulate_input("Second draft");
    visual.run_until_parked();
    for marker in ["tab-draft-1", "tab-draft-0"] {
        let menu = visual.debug_bounds("conversation-tab-menu").unwrap();
        let count = visual.debug_bounds("tab-overflow-1").unwrap();
        assert!(menu.left() <= count.left() && count.right() < menu.right());
        assert!(menu.size.width <= px(38.), "{menu:?}");
        assert!(visual.debug_bounds(marker).is_some());
        visual.simulate_keystrokes("ctrl-tab");
        visual.run_until_parked();
    }
}

#[gpui_kit::test]
fn narrow_windows_keep_the_selected_tab_and_overflow_controls_reachable(cx: &mut TestAppContext) {
    let (window, view) = setup_at(cx, Arc::new(TestPorts::default()), size(px(420.), px(620.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(NEW);
    visual.run_until_parked();
    for _ in 0..5 {
        visual.simulate_input("Earlier draft");
        visual.simulate_keystrokes(NEW);
        visual.run_until_parked();
    }
    assert!(visual.debug_bounds("tab-overflow-5").is_some());
    let tab = visual.debug_bounds("conversation-tab-5").unwrap();
    let close = visual.debug_bounds("close-conversation-tab-5").unwrap();
    let new = visual.debug_bounds("new-conversation-tab").unwrap();
    let menu = visual.debug_bounds("conversation-tab-menu").unwrap();
    assert!(tab.size.width >= px(88.));
    assert!(close.right() <= new.left() && new.right() <= menu.left());
    let split = visual.debug_bounds("toggle-split").unwrap();
    assert!(menu.right() < split.left() && split.right() <= px(420.));
    assert!(visual.debug_bounds("titlebar-temporary").is_none());
    assert!(visual.debug_bounds("titlebar-notes").is_none());
    visual.simulate_click(menu.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        assert_eq!(main.open_tabs().count(), 6);
        assert_ne!(main.tab.key(), main.open_tabs().last().unwrap().key());
    });
}

#[gpui_kit::test]
fn keyboard_actions_in_an_editor_control_files_before_conversations(cx: &mut TestAppContext) {
    let (window, view) = setup_with_projects_at(
        cx,
        Arc::new(TestPorts::default()),
        size(px(1480.), px(800.)),
    );
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.new_tab(false, window, cx);
                main.tab.id = Some(ConversationId(7));
                for path in ["first.md", "second.md"] {
                    main.show_workspace_change(
                        ConversationId(7),
                        AgentWorkspaceChange {
                            call_id: path.into(),
                            path: path.into(),
                            kind: WorkspaceChangeKind::Modify,
                            content: "Hello".into(),
                            diff: String::new(),
                            state: WorkspaceChangeState::Committed,
                            error: None,
                        },
                        window,
                        cx,
                    );
                }
            });
        })
        .unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let bounds = visual.debug_bounds("agent-workbench").unwrap();
    let editor = gpui_kit::point(bounds.right() - px(90.), bounds.center().y);
    visual.simulate_click(editor, gpui_kit::Modifiers::default());
    visual.simulate_keystrokes("ctrl-tab");
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(main.tab.workbench.as_ref().unwrap().read(cx).tab_count(), 2);
    });
    visual.simulate_click(editor, gpui_kit::Modifiers::default());
    visual.simulate_keystrokes(CLOSE);
    visual.run_until_parked();
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(main.tab.workbench.as_ref().unwrap().read(cx).tab_count(), 1);
        assert_eq!(main.open_tabs().count(), 2);
    });
}

#[gpui_kit::test]
fn a_reply_finishes_in_its_background_tab_and_survives_run_cleanup(cx: &mut TestAppContext) {
    use super::super::tabs::TabAction;

    let (window, view) = setup(cx, Arc::new(TestPorts::default()));
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let id = ConversationId(7);
                let message_id = MessageId(77);
                let other_tab = main.tab.key();
                main.new_tab(false, window, cx);
                main.tab.id = Some(id);
                let message = Message {
                    id: message_id,
                    conversation_id: id,
                    role: MessageRole::Assistant,
                    command_id: None,
                    content: "Partial".into(),
                    status: MessageStatus::Streaming,
                    attachments: Vec::new(),
                    generation_outcome: None,
                    failure: None,
                    assistant_trace: AssistantTrace::default(),
                };
                main.response_runs
                    .insert_terminal(message, page(7).conversation);
                main.response_runs
                    .runs
                    .get_mut(&message_id)
                    .unwrap()
                    .streaming = true;
                main.sync_run(message_id, cx);
                main.on_tab_action(TabAction::MoveLeft, window, cx);
                assert_eq!(open_tab_order(main), vec![main.tab.key(), other_tab]);
                main.on_tab_action(TabAction::TogglePin, window, cx);
                assert!(main.tab.pinned);
                assert!(main.tab.composer.read(cx).is_generating());
                main.navigate(None, window, cx);
                let run = main.response_runs.runs.get_mut(&message_id).unwrap();
                run.assistant.message.content = "Final reply".into();
                run.mark_terminal(MessageStatus::Complete, None, None);
                main.sync_run(message_id, cx);
                assert!(main.response_runs.mark_saved(message_id));
                assert!(main.tab.conversation.read(cx).snapshot().is_none());
                assert!(!main.tab.composer.read(cx).is_generating());
                main.navigate(Some(id), window, cx);
                assert!(main.tab.pinned);
                let transcript = main.tab.conversation.read(cx).snapshot().unwrap();
                assert_eq!(transcript.messages[0].content, "Final reply");
                assert!(!main.tab.conversation.read(cx).is_streaming());
                assert!(main.can_write(cx));
            });
        })
        .unwrap();
}

#[gpui_kit::test]
fn saved_tab_marks_new_draft_and_clears_marker_after_undo(cx: &mut TestAppContext) {
    let (window, _) = super::reuse_prompt::load_page(cx, Arc::new(TestPorts::default()), page(12));
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    assert!(visual.debug_bounds("tab-draft-0").is_none());
    assert!(visual.debug_bounds("tab-model-0").is_some());
    visual.simulate_input("Unsent");
    visual.run_until_parked();
    let logo = visual.debug_bounds("tab-model-0").unwrap();
    let draft = visual.debug_bounds("tab-draft-0").unwrap();
    assert!(logo.right() <= draft.left());
    visual.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-z"
    } else {
        "ctrl-z"
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("tab-draft-0").is_none());
}

#[gpui_kit::test]
fn every_new_chat_entry_point_reuses_the_blank_tab_and_keeps_focus(cx: &mut TestAppContext) {
    use super::reuse_prompt::click;
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    let first = view.read_with(cx, |main, _| main.tab.key());
    for _ in 0..2 {
        click(&mut visual, "new-conversation-tab");
        click(&mut visual, "sidebar-new-chat");
        visual.simulate_keystrokes(NEW);
        visual.run_until_parked();
    }
    view.read_with(cx, |main, _| assert_eq!(open_tab_order(main), vec![first]));
    visual.simulate_input("Keep my draft");
    visual.simulate_keystrokes(NEW);
    visual.run_until_parked();
    let blank = view.read_with(cx, |main, _| main.tab.key());
    assert_ne!(first, blank);
    for trigger in [
        "new-conversation-tab",
        "sidebar-new-chat",
        "keyboard",
        "palette",
    ] {
        click(&mut visual, "conversation-tab-0");
        match trigger {
            "keyboard" => visual.simulate_keystrokes(NEW),
            "palette" => {
                visual.simulate_keystrokes("f1");
                visual.simulate_input("new chat tab");
                visual.simulate_keystrokes("enter");
            }
            id => click(&mut visual, id),
        }
        visual.run_until_parked();
        view.read_with(cx, |main, app| {
            assert_eq!(open_tab_order(main), vec![first, blank]);
            assert_eq!(main.tab.key(), blank);
            assert_eq!(
                main.open_tabs()
                    .next()
                    .unwrap()
                    .composer
                    .read(app)
                    .prompt_text(app),
                "Keep my draft"
            );
        });
    }
    visual.simulate_input("Ready to type");
    view.read_with(cx, |main, app| {
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Ready to type"
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn narrow_navigation_preserves_a_collapsed_sidebar_until_widened(cx: &mut TestAppContext) {
    let (window, _) = setup_at(cx, Arc::new(TestPorts::default()), size(px(900.), px(720.)));
    cx.run_until_parked();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    let toggle = "titlebar-sidebar-toggle";
    let button = visual.debug_bounds(toggle).unwrap();
    visual.simulate_click(button.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    for width in [660., 360., 900.] {
        visual.simulate_resize(size(px(width), px(720.)));
        visual.run_until_parked();
        assert_eq!(visual.debug_bounds(toggle).is_some(), width >= 696.);
        assert!(visual.debug_bounds("account-dropdown-trigger").is_none());
        assert!(visual.debug_bounds("conversation-tab-menu").is_some());
    }
}

#[gpui_kit::test]
fn compact_menu_opens_search_and_setup_from_the_keyboard(cx: &mut TestAppContext) {
    for (width, keys, search) in [
        (360., "down down down enter", true),
        (660., "down down down down enter", false),
    ] {
        let (window, view) = setup_at(
            cx,
            Arc::new(TestPorts::default()),
            size(px(width), px(720.)),
        );
        cx.run_until_parked();
        let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
        visual.update(|window, cx| {
            window.activate_window();
            window.blur(cx);
            window.focus_next(cx);
        });
        visual.simulate_keystrokes("tab tab enter");
        visual.run_until_parked();
        visual.simulate_keystrokes(keys);
        visual.run_until_parked();
        view.read_with(cx, |main, _| {
            assert_eq!(main.finder_open.is_open(), search);
            assert_eq!(main.settings_window.is_some(), !search);
        });
    }
}

#[gpui_kit::test]
fn cramped_multiple_tabs_leave_a_readable_selected_label(cx: &mut TestAppContext) {
    let (window, _) = setup_at(cx, Arc::new(TestPorts::default()), size(px(304.), px(480.)));
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_input("Unsent");
    visual.simulate_keystrokes(NEW);
    visual.run_until_parked();
    for width in [304., 320., 380., 304.] {
        visual.simulate_resize(size(px(width), px(480.)));
        visual.run_until_parked();
        let title = visual.debug_bounds("conversation-tab-label-1").unwrap();
        let menu = visual.debug_bounds("conversation-tab-menu").unwrap();
        assert!(
            title.size.width >= px(44.) && title.right() <= menu.left(),
            "{title:?} {menu:?}"
        );
        assert!(visual.debug_bounds("close-conversation-tab-1").is_none());
        assert!(visual.debug_bounds("new-conversation-tab").is_none());
    }
}
