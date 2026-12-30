use super::*;
use gpui_kit::{component::WindowExt as _, test::TestWindowExt as _};

#[gpui_kit::test]
fn comparison_reload_recovers_the_same_question_without_submitting(cx: &mut TestAppContext) {
    let ports = connected();
    let (mut visual, view) = open_comparison(cx, ports.clone(), 368., 600.);
    let question = "How do the representations differ?";
    visual.simulate_keystrokes("ctrl-a");
    visual.simulate_input(question);
    select_third_high(&mut visual);
    ports.fail_models.store(true, Ordering::SeqCst);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| main.load_models(window, cx));
    });
    visual.run_until_parked();
    assert!(matches!(
        view.read_with(cx, |main, _| main.model_catalog_state),
        crate::app::ModelCatalogState::Failed(_)
    ));
    assert!(visual.debug_bounds("compare-reload").is_some());
    assert!(visual.update(|w, cx| w.notifications(cx).is_empty()));
    assert!(visual.debug_bounds("compare-start").is_none());
    ports.models.lock().rotate_left(1);
    ports.fail_models.store(false, Ordering::SeqCst);
    click(&mut visual, "compare-reload");
    assert!(visual.debug_bounds("compare-unavailable").is_none());
    assert_eq!(
        visual.update(|w, _| w.find_by_label("Question for both models").focused()),
        Some(true)
    );
    assert!(ports.captured.lock().is_empty());
    click(&mut visual, "compare-start");
    let sent = ports.captured.lock();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].generation.model, ModelId::new("third"));
    assert_eq!(sent[0].generation.effort, EffortLevel::High);
    assert_eq!(sent[1].generation.model, ModelId::new("right"));
    assert_eq!(sent[1].generation.effort, EffortLevel::Medium);
    for request in sent.iter() {
        assert_eq!(request.messages.len(), 1);
        assert_eq!(request.messages[0].content, question);
    }
}

#[gpui_kit::test]
fn keyboard_pages_compact_setup_and_long_replies_above_comparison_footer(cx: &mut TestAppContext) {
    let ports = connected();
    long_reply(&ports, "First");
    long_reply(&ports, "Second");
    let (mut visual, _) = open_comparison(cx, ports, 368., 600.);
    visual.update(|w, _| w.activate_window());
    visual.run_until_parked();
    visual.update(|w, _| {
        let group = w.find_by_label("Comparison settings");
        let scope = group.description().unwrap();
        assert!(scope.contains("OpenAI · ChatGPT"));
        assert!(scope.contains("Only this question is sent"));
        assert_eq!(scope.matches("input tokens").count(), 2);
    });
    click(&mut visual, "compare-question");
    for (action, content) in [
        ("", "compare-question"),
        ("compare-start", "compare-markdown-0"),
        ("compare-focus-1", "compare-markdown-1"),
    ] {
        if !action.is_empty() {
            click(&mut visual, action);
        }
        let footer = visual.debug_bounds("compare-footer").unwrap();
        let start = visual.debug_bounds(content).unwrap().top();
        for _ in 0..18 {
            match action {
                "" => visual.simulate_keystrokes("shift-tab"),
                "compare-start" => visual.simulate_keystrokes("tab"),
                _ => {}
            }
            visual.run_until_parked();
            visual.simulate_keystrokes("pagedown");
            visual.run_until_parked();
            if visual.debug_bounds(content).unwrap().top() < start || action != "compare-start" {
                break;
            }
        }
        assert!(
            visual.debug_bounds(content).unwrap().top() < start,
            "Page Down in {content}"
        );
        assert_eq!(visual.debug_bounds("compare-footer").unwrap(), footer);
        visual.simulate_keystrokes("home");
        visual.run_until_parked();
        assert_eq!(visual.debug_bounds(content).unwrap().top(), start);
        assert_eq!(visual.debug_bounds("compare-footer").unwrap(), footer);
    }
}

fn tab_to(visual: &mut VisualTestContext, label: &str) {
    for _ in 0..22 {
        if visual.update(|w, _| {
            w.try_find_by_label(label)
                .is_some_and(|el| el.focused() == Some(true))
        }) {
            return;
        }
        visual.simulate_keystrokes("tab");
        visual.run_until_parked();
    }
    panic!("Tab did not reach {label}");
}

#[gpui_kit::test]
fn narrowing_a_comparison_keeps_the_focused_reply(cx: &mut TestAppContext) {
    let ports = connected();
    long_reply(&ports, "First");
    long_reply(&ports, "Second");
    let (mut visual, _) = open_comparison(cx, ports.clone(), 1080., 720.);
    visual.update(|w, _| w.activate_window());
    click(&mut visual, "compare-start");
    tab_to(&mut visual, "Reply B");
    visual.simulate_keystrokes("pagedown");
    visual.run_until_parked();
    let position = visual.debug_bounds("compare-markdown-1").unwrap().top();
    resize(&mut visual, 368., 600.);
    resize(&mut visual, 1080., 720.);
    assert_eq!(
        visual.debug_bounds("compare-markdown-1").unwrap().top(),
        position
    );
    resize(&mut visual, 368., 600.);
    assert!(visual.debug_bounds("compare-card-1").is_some());
    let top = visual.debug_bounds("compare-markdown-1").unwrap().top();
    visual.simulate_keystrokes("pagedown");
    visual.run_until_parked();
    assert!(visual.debug_bounds("compare-markdown-1").unwrap().top() < top);
    tab_to(&mut visual, "Read reply A");
    visual.update(|w, cx| w.press("enter", cx));
    visual.run_until_parked();
    assert!(visual.debug_bounds("compare-card-0").is_some());
    tab_to(&mut visual, "Read reply B");
    visual.update(|w, cx| w.press("enter", cx));
    visual.run_until_parked();
    assert!(visual.debug_bounds("compare-markdown-1").unwrap().top() < top);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("compare-models").is_none());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
}

#[gpui_kit::test]
fn expanded_question_pages_without_moving_either_reply(cx: &mut TestAppContext) {
    let ports = connected();
    long_reply(&ports, "First");
    long_reply(&ports, "Second");
    let (mut visual, view) = open_comparison(cx, ports, 368., 600.);
    visual.update(|w, _| w.activate_window());
    visual.simulate_input(&"How does field order affect the ABI?\n".repeat(24));
    visual.run_until_parked();
    click(&mut visual, "compare-start");
    tab_to(&mut visual, "Expand original question");
    visual.update(|w, cx| w.press("enter", cx));
    visual.run_until_parked();
    assert_eq!(
        visual.update(|w, _| w.find_by_label("Original question").focused()),
        Some(true)
    );
    let footer = visual.debug_bounds("compare-footer").unwrap();
    let top = visual.debug_bounds("compare-original-text").unwrap().top();
    for key in ["pagedown", "end", "home"] {
        visual.simulate_keystrokes(key);
        visual.run_until_parked();
        let position = visual.debug_bounds("compare-original-text").unwrap().top();
        if key == "home" {
            assert_eq!(position, top);
        } else {
            assert!(position < top);
        }
        assert_eq!(visual.debug_bounds("compare-footer").unwrap(), footer);
        view.read_with(cx, |main, _| {
            for reply in &main.comparison.as_ref().unwrap().scroll {
                assert_eq!(reply.offset().y, px(0.));
            }
        });
    }
}

#[gpui_kit::test]
fn comparison_catalog_failure_survives_dismissal_in_chat(cx: &mut TestAppContext) {
    let ports = connected();
    let (mut visual, view) = open_comparison(cx, ports.clone(), 368., 600.);
    ports.fail_models.store(true, Ordering::SeqCst);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| main.load_models(window, cx));
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("compare-reload").is_some());
    assert!(visual.update(|w, cx| w.notifications(cx).is_empty()));
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("compare-models").is_none());
    assert_eq!(visual.update(|w, cx| w.notifications(cx).len()), 1);
    assert!(ports.captured.lock().is_empty());
}

#[gpui_kit::test]
fn tab_keeps_blind_comparison_visible_above_the_footer(cx: &mut TestAppContext) {
    let (mut visual, _) = open_comparison(cx, connected(), 368., 600.);
    visual.update(|w, _| w.activate_window());
    tab_to(&mut visual, "Blind comparison");
    // The focus event schedules reveal for the following frame.
    visual.update(gpui_kit::test::TestWindowExt::render_frame);
    let toggle = visual.debug_bounds("compare-blind").unwrap();
    let footer = visual.debug_bounds("compare-footer").unwrap();
    assert!(
        toggle.bottom() <= footer.top(),
        "{toggle:?} overlaps {footer:?}"
    );
}

fn resize(visual: &mut VisualTestContext, width: f32, height: f32) {
    visual.update(|w, cx| {
        w.resize(size(px(width), px(height)));
        w.bounds_changed(cx);
    });
    visual.run_until_parked();
    visual.update(gpui_kit::test::TestWindowExt::render_frame);
}

#[gpui_kit::test]
fn compact_stop_stays_on_reply_b_after_resizing(cx: &mut TestAppContext) {
    let ports = connected();
    let (a, first) = mpsc::unbounded();
    let (b, second) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(first));
    ports.streams.lock().push_back(Box::pin(second));
    let (mut visual, _) = open_comparison(cx, ports.clone(), 1080., 720.);
    visual.update(|w, _| w.activate_window());
    click(&mut visual, "compare-start");
    tab_to(&mut visual, "Reply A");
    tab_to(&mut visual, "Stop reply B");
    resize(&mut visual, 368., 600.);
    assert!(visual.debug_bounds("compare-stop-1").is_some());
    assert_eq!(
        visual.update(|w, _| w.find_by_label("Stop reply B").focused()),
        Some(true)
    );
    assert!(!a.is_closed() && !b.is_closed());
    visual.update(|w, cx| w.press("enter", cx));
    visual.run_until_parked();
    assert!(!a.is_closed() && b.is_closed());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
}

#[gpui_kit::test]
fn compact_rerun_stays_on_reply_b_without_sending(cx: &mut TestAppContext) {
    let ports = connected();
    long_reply(&ports, "First");
    long_reply(&ports, "Second");
    let (mut visual, _) = open_comparison(cx, ports.clone(), 1080., 720.);
    visual.update(|w, _| w.activate_window());
    click(&mut visual, "compare-start");
    tab_to(&mut visual, "Reply A");
    tab_to(&mut visual, "Rerun reply B");
    for width in [809., 368., 1080.] {
        resize(&mut visual, width, 600.);
        assert!(visual.debug_bounds("compare-rerun-1").is_some());
        assert_eq!(
            visual.update(|w, _| w.find_by_label("Rerun reply B").focused()),
            Some(true)
        );
    }
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
}

#[gpui_kit::test]
fn compact_blind_switch_is_visible_before_tab_and_after_resizing(cx: &mut TestAppContext) {
    let (mut visual, _) = open_comparison(cx, connected(), 368., 600.);
    visual.update(|w, _| w.activate_window());
    let visible = |visual: &mut VisualTestContext| {
        let toggle = visual.debug_bounds("compare-blind").unwrap();
        let footer = visual.debug_bounds("compare-footer").unwrap();
        assert!(
            toggle.bottom() + px(4.) <= footer.top(),
            "{toggle:?} overlaps {footer:?}"
        );
    };
    visible(&mut visual);
    resize(&mut visual, 1080., 720.);
    tab_to(&mut visual, "Blind comparison");
    resize(&mut visual, 368., 600.);
    visible(&mut visual);
    assert_eq!(
        visual.update(|w, _| w.find_by_label("Blind comparison").focused()),
        Some(true)
    );
}

#[gpui_kit::test]
fn disconnected_reply_explains_recovery_without_hover(cx: &mut TestAppContext) {
    let ports = connected();
    let account = ports.account.lock().clone();
    let question = "Edited question\nKeep the exact second line.";
    let (first, a) = mpsc::unbounded();
    let (second, b) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(a));
    ports.streams.lock().push_back(Box::pin(b));
    let (mut visual, view) = open_comparison(cx, ports.clone(), 368., 600.);
    visual.update(|w, cx| {
        w.activate_window();
        view.update(cx, |main, cx| {
            main.tab.composer.update(cx, |composer, cx| {
                composer.insert_prompt("Unrelated draft", w, cx);
            });
        });
    });
    click(&mut visual, "compare-question");
    visual.simulate_keystrokes("ctrl-a");
    visual.simulate_input(question);
    click(&mut visual, "compare-start");
    first
        .unbounded_send(Ok(GenerationEvent::TextDelta(
            "```rust\nlet a = 1;\n```".into(),
        )))
        .unwrap();
    second
        .unbounded_send(Ok(GenerationEvent::TextDelta("Second".into())))
        .unwrap();
    click(&mut visual, "compare-focus-1");
    visual.update(|w, cx| {
        view.update(cx, |main, cx| {
            main.run_account_action(crate::app::AccountAction::Disconnect, w, cx);
        });
    });
    visual.run_until_parked();
    assert!(first.is_closed() && second.is_closed());
    tab_to(&mut visual, "Reply B");
    visual.update(|w, _| {
        assert_eq!(w.find_by_label("Retry reply B").disabled(), Some(true));
    });
    check_question_copy(&mut visual, cx, question);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx)),
        "Unrelated draft"
    );
    *ports.account.lock() = account;
    visual.update(|w, cx| view.update(cx, |main, cx| main.restore_account(w, cx)));
    visual.run_until_parked();
    click(&mut visual, "prompt-add-menu-trigger");
    click(&mut visual, "prompt-compare");
    visual.simulate_keystrokes("ctrl-a ctrl-v");
    visual.run_until_parked();
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    click(&mut visual, "compare-start");
    let sent = ports.captured.lock();
    assert_eq!(sent.len(), 4);
    assert!(sent.iter().all(|r| r.messages[0].content == question));
    drop(sent);
    assert_eq!(
        view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx)),
        "Unrelated draft"
    );
}

fn check_question_copy(visual: &mut VisualTestContext, cx: &TestAppContext, question: &str) {
    let ready = "Disconnected. Copy the question last. Close and reconnect. In Compare, select all and paste.";
    let copied =
        "Disconnected. Question copied. Close and reconnect. In Compare, select all and paste.";
    let status = |visual: &mut VisualTestContext, message: &str| {
        visual.update(|w, _| {
            assert_eq!(
                w.find_by_label(message).role(),
                Some(gpui_kit::Role::Status)
            );
        });
    };
    assert!(cx.read_from_clipboard().is_none());
    tab_to(visual, "Copy question");
    visual.update(|w, cx| w.press("enter", cx));
    visual.run_until_parked();
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), question);
    visual.update(|w, cx| w.click(("comparison-copy", 1_usize), cx));
    visual.run_until_parked();
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "Second");
    status(visual, ready);
    click(visual, "compare-copy-question");
    status(visual, copied);
    visual.update(|w, cx| w.click(("comparison-copy", 1_usize), cx));
    visual.run_until_parked();
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "Second");
    status(visual, ready);
    click(visual, "compare-copy-question");
    tab_to(visual, "Copy reply B as Markdown");
    visual.update(|w, cx| w.press("enter", cx));
    visual.run_until_parked();
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), "Second");
    status(visual, ready);
    click(visual, "compare-focus-0");
    click(visual, "compare-copy-question");
    tab_to(visual, "Copy code block 1 from reply A");
    visual.update(|w, cx| w.press("enter", cx));
    visual.run_until_parked();
    assert_eq!(
        cx.read_from_clipboard().unwrap().text().unwrap(),
        "let a = 1;"
    );
    status(visual, ready);
    click(visual, "compare-copy-question");
    visual
        .background_executor
        .advance_clock(std::time::Duration::from_secs(3));
    visual.run_until_parked();
    status(visual, ready);
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), question);
}

#[gpui_kit::test]
fn failed_refresh_explains_how_to_reload_a_finished_comparison(cx: &mut TestAppContext) {
    check_finished_reload(cx, false);
}

#[gpui_kit::test]
fn failed_refresh_requires_replacing_a_removed_effort_after_edit(cx: &mut TestAppContext) {
    check_finished_reload(cx, true);
}

fn check_finished_reload(cx: &mut TestAppContext, remove_effort: bool) {
    let ports = connected();
    complete_reply(&ports, "First answer".into());
    complete_reply(&ports, "Second answer".into());
    let (mut visual, view) = open_comparison(cx, ports.clone(), 368., 600.);
    select_third_high(&mut visual);
    click(&mut visual, "compare-start");
    ports.fail_models.store(true, Ordering::SeqCst);
    visual.update(|w, cx| view.update(cx, |main, cx| main.load_models(w, cx)));
    visual.run_until_parked();
    visual.update(|w, _| {
        assert_eq!(w.find_by_label("Rerun reply A").disabled(), Some(true));
        assert_eq!(
            w.find_by_label(
                "Model list unavailable. Edit clears both replies. Then choose Reload models."
            )
            .role(),
            Some(gpui_kit::Role::Status)
        );
    });
    assert!(visual.update(|w, cx| w.notifications(cx).is_empty()));
    click(&mut visual, "compare-rerun-0");
    assert!(visual.debug_bounds("compare-markdown-0").is_some());
    click(&mut visual, "compare-edit");
    ports.models.lock().rotate_left(1);
    if remove_effort {
        ports.models.lock()[1].supported_efforts = vec![EffortLevel::Medium];
    }
    ports.fail_models.store(false, Ordering::SeqCst);
    click(&mut visual, "compare-reload");
    if remove_effort {
        assert!(visual.debug_bounds("compare-unavailable").is_some());
        click(&mut visual, "compare-start");
        assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
        click(&mut visual, "compare-effort-0");
        visual.simulate_keystrokes("down enter");
        visual.run_until_parked();
    }
    assert!(visual.debug_bounds("compare-unavailable").is_none());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    click(&mut visual, "compare-start");
    let sent = ports.captured.lock();
    assert_eq!(sent.len(), 4);
    assert_eq!(sent[2].generation.model, ModelId::new("third"));
    assert_eq!(
        sent[2].generation.effort,
        if remove_effort {
            EffortLevel::Medium
        } else {
            EffortLevel::High
        }
    );
    assert_eq!(sent[3].generation.model, ModelId::new("right"));
    assert_eq!(sent[3].generation.effort, EffortLevel::Medium);
}

fn select_third_high(visual: &mut VisualTestContext) {
    click(visual, "compare-model-0");
    visual.simulate_input("third");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    click(visual, "compare-effort-0");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
}

#[gpui_kit::test]
fn comparison_code_actions_keep_distinct_names_and_expiring_feedback(cx: &mut TestAppContext) {
    let ports = connected();
    let answer = "π\n\n```rust\nlet a = 1;\n```\n\nSecond\n\n```rust\nlet b = 2;\n```";
    complete_reply(&ports, answer.into());
    complete_reply(&ports, answer.replace("let ", "let mut "));
    let (mut visual, _) = open_comparison(cx, ports.clone(), 1100., 900.);
    visual.update(|w, _| w.activate_window());
    click(&mut visual, "compare-start");
    let first = "Copy code block 1 from reply A";
    let second = "Copy code block 2 from reply A";
    let check = |visual: &mut VisualTestContext, active: Option<&str>| {
        visual.update(|w, _| {
            for label in [first, second] {
                assert_eq!(
                    w.find_by_label(label).description() == Some("Copied"),
                    active == Some(label)
                );
            }
        });
    };
    let copy = |visual: &mut VisualTestContext, label: &str, expected: &str| {
        visual.update(|w, cx| {
            assert_eq!(w.find_by_label(label).focused(), Some(true));
            w.press("enter", cx);
        });
        visual.run_until_parked();
        assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), expected);
        check(visual, Some(label));
    };
    let advance = |visual: &VisualTestContext, millis| {
        visual
            .background_executor
            .advance_clock(std::time::Duration::from_millis(millis));
        visual.run_until_parked();
    };
    check(&mut visual, None);
    tab_to(&mut visual, first);
    copy(&mut visual, first, "let a = 1;");
    advance(&visual, 700);
    visual.simulate_keystrokes("tab");
    visual.run_until_parked();
    copy(&mut visual, second, "let b = 2;");
    resize(&mut visual, 368., 600.);
    check(&mut visual, Some(second));
    resize(&mut visual, 1100., 900.);
    advance(&visual, 600);
    visual.simulate_keystrokes("shift-tab");
    visual.run_until_parked();
    copy(&mut visual, first, "let a = 1;");
    advance(&visual, 1500);
    check(&mut visual, Some(first));
    advance(&visual, 600);
    check(&mut visual, None);
    tab_to(&mut visual, "Copy reply A as Markdown");
    visual.update(|w, cx| w.press("enter", cx));
    visual.run_until_parked();
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), answer);
    for (index, code) in [(1, "let mut a = 1;"), (2, "let mut b = 2;")] {
        let label = format!("Copy code block {index} from reply B");
        tab_to(&mut visual, &label);
        visual.update(|w, cx| w.press("enter", cx));
        visual.run_until_parked();
        assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), code);
    }
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
}
