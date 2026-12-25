use super::*;
use gpui_kit::{VisualTestContext, component::WindowExt as _};
use std::time::Duration;

fn notice_count(visual: &mut VisualTestContext) -> usize {
    visual.run_until_parked();
    visual.update(|window, cx| window.notifications(cx).len())
}

fn settle(visual: &VisualTestContext) {
    visual.run_until_parked();
    visual
        .background_executor
        .advance_clock(Duration::from_millis(400));
    visual.run_until_parked();
}

#[gpui_kit::test]
fn provider_notice_leaves_draft_bounds_and_focus_intact_and_can_be_recalled(
    cx: &mut TestAppContext,
) {
    let ports = super::temporary::connected();
    let (window, view) = setup_at(cx, ports.clone(), size(px(720.), px(660.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, cx| {
        window.activate_window();
        view.read(cx)
            .tab
            .composer
            .clone()
            .update(cx, |composer, cx| composer.focus(window, cx));
    });
    visual.simulate_input("Unsent");
    settle(&visual);
    let bounds = visual.debug_bounds("prompt-composer-surface").unwrap();
    let origin = visual.update(|window, cx| window.focused(cx).unwrap());
    let account = view.read_with(cx, |main, _| main.account_state.clone());
    let error = crate::provider_error_presentation(magenta_core::ProviderErrorKind::Transport);
    view.update(cx, |main, cx| {
        main.account_state = crate::app::AccountState::Failed {
            error,
            action: crate::app::AccountAction::Connect,
        };
        main.clear_model_catalog(cx);
        main.update_composer_availability(cx);
        main.update_composer_availability(cx);
    });
    settle(&visual);
    assert_eq!(notice_count(&mut visual), 1);
    assert_eq!(visual.debug_bounds("prompt-composer-surface"), Some(bounds));
    visual.update(|window, _| assert!(origin.is_focused(window)));
    visual
        .background_executor
        .advance_clock(Duration::from_secs(6));
    settle(&visual);
    assert_eq!(notice_count(&mut visual), 0);
    visual.simulate_keystrokes("enter enter");
    assert_eq!(notice_count(&mut visual), 1);
    visual.simulate_keystrokes(crate::app::OPEN_FINDER_KEY);
    settle(&visual);
    view.read_with(cx, |main, _| assert!(main.finder_open.is_open()));
    assert_eq!(notice_count(&mut visual), 0);
    visual.simulate_keystrokes("escape");
    settle(&visual);
    visual.update(|window, _| assert!(origin.is_focused(window)));
    visual.simulate_keystrokes("enter");
    assert_eq!(notice_count(&mut visual), 1);
    view.update(cx, |main, cx| {
        main.account_state = account;
        main.update_composer_availability(cx);
    });
    settle(&visual);
    assert_eq!(notice_count(&mut visual), 0);
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Unsent");
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    assert_eq!(ports.login_requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn draft_notice_follows_only_its_owner_and_clears_on_edit(cx: &mut TestAppContext) {
    let (window, view) = setup(cx, super::temporary::connected());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let key = visual.update(|window, cx| {
        window.activate_window();
        view.update(cx, |main, cx| {
            main.tab.composer.update(cx, |composer, cx| {
                composer.insert_prompt("Original", window, cx);
            });
            main.tab.key()
        })
    });
    visual.run_until_parked();
    for _ in 0..2 {
        view.update(cx, |main, cx| {
            main.tab.composer.update(cx, |composer, cx| {
                composer.set_inline_error(crate::error::PROJECT_CHANGED, cx);
            });
        });
        visual.run_until_parked();
    }
    assert_eq!(notice_count(&mut visual), 1);
    visual.update(|window, cx| view.update(cx, |main, cx| main.open_new_chat(window, cx)));
    settle(&visual);
    assert_eq!(notice_count(&mut visual), 0);
    visual.update(|window, cx| view.update(cx, |main, cx| main.select_tab(key, window, cx)));
    assert_eq!(notice_count(&mut visual), 1);
    visual.simulate_input("!");
    settle(&visual);
    assert_eq!(notice_count(&mut visual), 0);
}

fn pick(visual: &mut VisualTestContext, cx: &TestAppContext, paths: Vec<std::path::PathBuf>) {
    for name in ["prompt-add-menu-trigger", "prompt-add-images"] {
        let button = visual.debug_bounds(name).expect(name);
        visual.simulate_click(button.center(), gpui_kit::Modifiers::default());
        visual.run_until_parked();
    }
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && options.multiple);
        Some(paths)
    });
    settle(visual);
}

#[gpui_kit::test]
fn correcting_an_image_selection_does_not_replay_the_warning_on_return(cx: &mut TestAppContext) {
    let (window, view) = setup(cx, super::temporary::connected());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let bad = root.join("README.md");
    let good = root.join("../../assets/magenta-workbench-empty.png");
    let key = visual.update(|window, cx| {
        window.activate_window();
        view.update(cx, |main, cx| {
            main.tab.composer.update(cx, |composer, cx| {
                composer.insert_prompt("Describe the image", window, cx);
            });
            main.tab.key()
        })
    });
    settle(&visual);
    pick(&mut visual, cx, vec![bad.clone()]);
    assert_eq!(notice_count(&mut visual), 1);
    pick(&mut visual, cx, vec![good.clone()]);
    visual.update(|window, cx| view.update(cx, |main, cx| main.open_new_chat(window, cx)));
    settle(&visual);
    visual.update(|window, cx| view.update(cx, |main, cx| main.select_tab(key, window, cx)));
    settle(&visual);
    assert_eq!(notice_count(&mut visual), 0);
    view.read_with(cx, |main, cx| {
        let composer = main.tab.composer.read(cx);
        assert!(composer.inline_error().is_none());
        assert_eq!(composer.request(cx).unwrap().attachments, [good]);
    });
    let other = root.join("../../assets/magenta-compact-export.png");
    pick(&mut visual, cx, vec![bad, other]);
    assert_eq!(notice_count(&mut visual), 1);
    let remove = visual.debug_bounds("remove-prompt-attachment").unwrap();
    visual.simulate_click(remove.center(), gpui_kit::Modifiers::default());
    settle(&visual);
    assert_eq!(notice_count(&mut visual), 0);
    view.update(cx, |main, cx| {
        main.tab.composer.update(cx, |composer, cx| {
            composer.set_inline_error(crate::error::PROJECT_CHANGED, cx);
        });
    });
    settle(&visual);
    let remove = visual.debug_bounds("remove-prompt-attachment").unwrap();
    visual.simulate_click(remove.center(), gpui_kit::Modifiers::default());
    settle(&visual);
    assert_eq!(notice_count(&mut visual), 1);
}

#[gpui_kit::test]
fn send_keeps_its_inset_when_a_long_model_becomes_unavailable(cx: &mut TestAppContext) {
    let ports = super::temporary::connected();
    ports.models.lock()[0] = model("GPT-6.1-Terra-Long-Context");
    let (window, view) = setup_at(cx, ports, size(px(360.), px(760.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    settle(&visual);
    let surface = visual.debug_bounds("prompt-composer-surface").unwrap();
    let ready = visual.debug_bounds("prompt-submit").unwrap();
    let picker = visual.debug_bounds("prompt-model-selector").unwrap();
    assert!(ready.right() <= surface.right() - px(10.));
    assert!(picker.right() + px(5.) <= ready.left());
    view.update(cx, super::super::MainView::clear_model_catalog);
    settle(&visual);
    assert_eq!(visual.debug_bounds("prompt-submit").unwrap(), ready);
}

#[gpui_kit::test]
fn removing_a_failed_image_clears_send_failures_before_returning(cx: &mut TestAppContext) {
    use magenta_application::SendMessageError;
    use magenta_core::{StorageError, StorageErrorKind};

    let (window, view) = setup(cx, super::temporary::connected());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let key = visual.update(|window, cx| {
        window.activate_window();
        view.update(cx, |main, cx| {
            main.tab.composer.update(cx, |composer, cx| {
                composer.insert_prompt("Describe this", window, cx);
            });
            main.tab.key()
        })
    });
    settle(&visual);
    let good = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/magenta-workbench-empty.png");
    for (kind, keep_another) in [
        (StorageErrorKind::AttachmentUnreadable, false),
        (StorageErrorKind::UnsupportedAttachment, false),
        (StorageErrorKind::AnimatedImage, false),
        (StorageErrorKind::AttachmentTooLarge, false),
        (StorageErrorKind::AttachmentUnreadable, true),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("example.png");
        std::fs::copy(&good, &image).unwrap();
        pick(&mut visual, cx, vec![image]);
        let remove = visual.debug_bounds("remove-prompt-attachment").unwrap();
        if keep_another {
            pick(&mut visual, cx, vec![good.clone()]);
        }
        dir.close().unwrap();
        // Inject the storage failure at the same boundary as a failed send.
        let failure = crate::MagentaError::SendMessage {
            source: SendMessageError::Storage(StorageError::new(
                kind,
                std::io::Error::other("private path"),
            )),
        };
        if matches!(
            kind,
            StorageErrorKind::UnsupportedAttachment | StorageErrorKind::AnimatedImage
        ) {
            assert_eq!(
                failure.presentation().message,
                crate::error::SUPPORTED_IMAGE_GUIDANCE
            );
        }
        view.update(cx, |main, cx| main.present_composer_error(&failure, cx));
        assert_eq!(notice_count(&mut visual), 1);
        visual.simulate_click(remove.center(), gpui_kit::Modifiers::default());
        settle(&visual);
        visual.update(|window, cx| view.update(cx, |main, cx| main.open_new_chat(window, cx)));
        settle(&visual);
        visual.update(|window, cx| view.update(cx, |main, cx| main.select_tab(key, window, cx)));
        settle(&visual);
        assert_eq!(notice_count(&mut visual), 0, "{kind:?}");
        view.read_with(cx, |main, cx| {
            let composer = main.tab.composer.read(cx);
            assert_eq!(composer.prompt_text(cx), "Describe this");
            assert_eq!(
                composer.request(cx).unwrap().attachments,
                if keep_another {
                    vec![good.clone()]
                } else {
                    vec![]
                }
            );
        });
    }
}

#[gpui_kit::test]
fn image_picker_explains_the_rejection_without_exposing_paths(cx: &mut TestAppContext) {
    let (window, view) = setup(cx, super::temporary::connected());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let image = root.join("../../assets/magenta-workbench-empty.png");
    let dir = tempfile::tempdir().unwrap();
    let large = dir.path().join("private.png");
    std::fs::File::create(&large)
        .unwrap()
        .set_len(11 * 1024 * 1024)
        .unwrap();
    pick(&mut visual, cx, vec![image.clone()]);
    for (paths, expected) in [
        (
            vec![dir.path().join("private.gif")],
            vec!["PNG", "JPEG", "WebP"],
        ),
        (
            vec![dir.path().join("private.txt"), large.clone()],
            vec!["PNG", "JPEG", "WebP", "10 MiB"],
        ),
        (vec![image], vec!["already"]),
        (vec![large], vec!["10 MiB"]),
        (vec![dir.path().join("private-missing.jpeg")], vec!["read"]),
    ] {
        pick(&mut visual, cx, paths);
        let error = view.read_with(cx, |main, cx| {
            main.tab.composer.read(cx).inline_error().unwrap()
        });
        for text in expected {
            assert!(error.message.contains(text), "{error:?}");
        }
        assert!(!error.message.contains("GIF"), "{error:?}");
        assert!(!error.message.contains("private"));
        assert_eq!(notice_count(&mut visual), 1);
    }
}

#[gpui_kit::test]
fn late_image_failure_does_not_follow_the_revised_draft(cx: &mut TestAppContext) {
    after_late_failure(cx, NextAction::Wait);
}

#[gpui_kit::test]
fn successful_resend_retires_the_previous_failure(cx: &mut TestAppContext) {
    after_late_failure(cx, NextAction::Resend);
}

#[gpui_kit::test]
fn opening_search_retires_the_previous_failure(cx: &mut TestAppContext) {
    after_late_failure(cx, NextAction::Search);
}

#[gpui_kit::test]
fn switching_tabs_retires_the_previous_failure(cx: &mut TestAppContext) {
    after_late_failure(cx, NextAction::Switch);
}

#[gpui_kit::test]
fn queued_switch_explains_late_failure_once_on_return(cx: &mut TestAppContext) {
    after_late_failure(cx, NextAction::QueuedSwitch);
}

#[gpui_kit::test]
fn reused_tab_clears_late_failure_before_displaying_history(cx: &mut TestAppContext) {
    after_late_failure(cx, NextAction::Reuse);
}

#[gpui_kit::test]
fn failed_history_load_keeps_the_draft_notice_until_retry(cx: &mut TestAppContext) {
    after_late_failure(cx, NextAction::FailedLoad);
}

#[derive(Clone, Copy)]
enum NextAction {
    FailedLoad,
    QueuedSwitch,
    Reuse,
    Wait,
    Search,
    Switch,
    Resend,
}

fn remove_while_preparing(
    visual: &mut VisualTestContext,
    cx: &TestAppContext,
    ports: &TestPorts,
    good: &std::path::Path,
    keep_other: bool,
) -> futures_channel::oneshot::Sender<()> {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.png");
    std::fs::copy(good, &missing).unwrap();
    pick(visual, cx, vec![missing]);
    let remove = visual.debug_bounds("remove-prompt-attachment").unwrap();
    if keep_other {
        pick(visual, cx, vec![good.to_path_buf()]);
    }
    dir.close().unwrap();
    let (sender, receiver) = futures_channel::oneshot::channel();
    *ports.delayed_turn.lock() = Some(Box::pin(async move {
        receiver.await.unwrap();
        Err(unreadable_image())
    }));
    let submit = visual.debug_bounds("prompt-submit").unwrap();
    visual.simulate_click(submit.center(), gpui_kit::Modifiers::default());
    settle(visual);
    assert!(visual.debug_bounds("prompt-preparing").is_some());
    visual.simulate_click(remove.center(), gpui_kit::Modifiers::default());
    settle(visual);
    sender
}

fn check_late_navigation(
    cx: &TestAppContext,
    visual: &mut VisualTestContext,
    view: &Entity<MainView>,
    action: NextAction,
    key: u64,
) {
    if matches!(action, NextAction::FailedLoad) {
        view.read_with(cx, |main, cx| {
            assert!(main.history_error.is_some());
            assert_eq!(main.tab.key(), key);
            assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Compare these");
        });
    }
    if matches!(action, NextAction::QueuedSwitch) {
        view.read_with(cx, |main, _| assert_ne!(main.tab.key(), key));
        assert_eq!(notice_count(visual), 0);
        visual.update(|window, cx| view.update(cx, |main, cx| main.select_tab(key, window, cx)));
        settle(visual);
    }
}

fn after_late_failure(cx: &mut TestAppContext, action: NextAction) {
    let ports = super::temporary::connected();
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let key = visual.update(|window, cx| {
        window.activate_window();
        view.update(cx, |main, cx| {
            main.tab.composer.update(cx, |composer, cx| {
                if !matches!(action, NextAction::Reuse) {
                    composer.insert_prompt("Compare these", window, cx);
                }
                composer.focus(window, cx);
            });
            main.tab.key()
        })
    });
    settle(&visual);
    let good = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/magenta-workbench-empty.png");
    let other = !matches!(action, NextAction::Reuse);
    let sender = remove_while_preparing(&mut visual, cx, &ports, &good, other);
    if matches!(action, NextAction::QueuedSwitch | NextAction::FailedLoad) {
        // An unseeded conversation fails to load in the test store.
        let target = matches!(action, NextAction::FailedLoad).then_some(ConversationId(44));
        visual.update(|window, cx| view.update(cx, |main, cx| main.navigate(target, window, cx)));
    }
    sender.send(()).unwrap();
    settle(&visual);
    check_late_navigation(cx, &mut visual, &view, action, key);
    assert_eq!(notice_count(&mut visual), 1);
    match action {
        NextAction::Reuse => {
            let loaded = page(44);
            let id = loaded.conversation.id;
            ports
                .loads
                .lock()
                .push_back(Box::pin(async move { Ok(loaded) }));
            visual.update(|window, cx| {
                view.update(cx, |main, cx| main.navigate(Some(id), window, cx));
            });
            settle(&visual);
            view.read_with(cx, |main, _| {
                assert_eq!(main.tab.key(), key);
                assert_eq!(main.tab.id, Some(id));
            });
            assert_eq!(notice_count(&mut visual), 0);
            return;
        }
        NextAction::Wait => {
            visual
                .background_executor
                .advance_clock(Duration::from_secs(6));
            settle(&visual);
            assert_eq!(notice_count(&mut visual), 0);
        }
        NextAction::Search => {
            visual.simulate_keystrokes(crate::app::OPEN_FINDER_KEY);
            settle(&visual);
            view.read_with(cx, |main, _| assert!(main.finder_open.is_open()));
            assert_eq!(notice_count(&mut visual), 0);
            visual.simulate_keystrokes("escape");
            settle(&visual);
            assert_eq!(notice_count(&mut visual), 0);
        }
        NextAction::Switch | NextAction::QueuedSwitch => {}
        NextAction::Resend | NextAction::FailedLoad => {
            visual.simulate_input("!");
            settle(&visual);
            assert_eq!(notice_count(&mut visual), 1);
            view.read_with(cx, |main, cx| {
                let request = main.tab.composer.read(cx).request(cx).unwrap();
                assert_eq!(request.prompt.as_ref(), "Compare these!");
                assert_eq!(request.attachments, [good]);
            });
            *ports.prepared_turn.lock() = Some(super::titles::turn("Compare these!", 2));
            let _reply = super::temporary::queue(&ports);
            let _title = super::temporary::queue(&ports);
            let retry = visual.debug_bounds("prompt-submit").unwrap();
            visual.simulate_click(retry.center(), gpui_kit::Modifiers::default());
            settle(&visual);
            assert!(ports.requests.load(Ordering::SeqCst) > 0);
            assert_eq!(notice_count(&mut visual), 0);
            return;
        }
    }
    visual.update(|window, cx| view.update(cx, |main, cx| main.open_new_chat(window, cx)));
    settle(&visual);
    assert_eq!(notice_count(&mut visual), 0);
    visual.update(|window, cx| view.update(cx, |main, cx| main.select_tab(key, window, cx)));
    settle(&visual);
    view.read_with(cx, |main, cx| {
        let composer = main.tab.composer.read(cx);
        assert_eq!(composer.prompt_text(cx), "Compare these");
        assert_eq!(composer.request(cx).unwrap().attachments, [good]);
    });
    assert_eq!(notice_count(&mut visual), 0);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn retry_after_removing_a_valid_image_checks_the_missing_one_again(cx: &mut TestAppContext) {
    let ports = super::temporary::connected();
    let (window, view) = setup(cx, ports.clone());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let good = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/magenta-workbench-empty.png");
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("missing.png");
    std::fs::copy(&good, &missing).unwrap();
    pick(&mut visual, cx, vec![good]);
    let remove = visual.debug_bounds("remove-prompt-attachment").unwrap();
    pick(&mut visual, cx, vec![missing]);
    dir.close().unwrap();
    let key = view.read_with(cx, |main, _| main.tab.key());
    for first_try in [true, false] {
        *ports.delayed_turn.lock() = Some(Box::pin(async { Err(unreadable_image()) }));
        let submit = visual.debug_bounds("prompt-submit").unwrap();
        visual.simulate_click(submit.center(), gpui_kit::Modifiers::default());
        settle(&visual);
        assert!(ports.delayed_turn.lock().is_none());
        assert_eq!(notice_count(&mut visual), 1);
        view.read_with(cx, |main, cx| {
            let error = main.tab.composer.read(cx).inline_error().unwrap();
            assert_eq!(error.code, "MAG-ATTACHMENT-READ");
        });
        if first_try {
            visual.simulate_click(remove.center(), gpui_kit::Modifiers::default());
            settle(&visual);
            visual.update(|window, cx| view.update(cx, |main, cx| main.open_new_chat(window, cx)));
            settle(&visual);
            visual
                .update(|window, cx| view.update(cx, |main, cx| main.select_tab(key, window, cx)));
            settle(&visual);
            assert_eq!(notice_count(&mut visual), 0);
        }
    }
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

fn unreadable_image() -> StorageError {
    StorageError::new(
        StorageErrorKind::AttachmentUnreadable,
        std::io::Error::other("missing"),
    )
}
