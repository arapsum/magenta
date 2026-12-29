use super::reuse_prompt::{click, load_page, stored_message};
use super::*;
use futures_channel::mpsc;
use gpui_kit::{VisualTestContext, test::TestQueryExt as _};

fn connected() -> Arc<TestPorts> {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports
        .models
        .lock()
        .extend([model("left"), model("right"), model("third")]);
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    ports
}

#[gpui_kit::test]
fn compare_requires_confirmation_and_stopping_one_model_preserves_the_other(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    let (a, first) = mpsc::unbounded();
    let (b, second) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(first));
    ports.streams.lock().push_back(Box::pin(second));
    let mut original = page(7);
    original.conversation.mode = ConversationMode::Agent;
    original.conversation.workspace_root = Some(std::env::temp_dir());
    let mut prompt = stored_message(&original, 1, MessageRole::User, "Question");
    prompt.message.command_id = Some(CommandId::new("review"));
    original.page.messages = vec![
        prompt,
        stored_message(&original, 2, MessageRole::Assistant, "Sensitive answer"),
    ];
    let (window, view) = load_page(cx, ports.clone(), original);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Unrelated draft");
    click(&mut visual, "compare-prompt-1");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    visual.simulate_keystrokes("ctrl-t");
    visual.run_until_parked();
    assert_eq!(view.read_with(cx, |main, _| main.open_tabs().count()), 1);
    click(&mut visual, "compare-start");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    let captured = ports.captured.lock().clone();
    assert_ne!(captured[0].generation.model, captured[1].generation.model);
    for request in captured {
        assert!(request.instructions.is_none());
        assert_eq!(request.messages.len(), 1);
        let message = &request.messages[0];
        assert_eq!(message.content, "Question");
        assert!(message.command_id.is_none() && message.attachments.is_empty());
    }
    a.unbounded_send(Ok(GenerationEvent::TextDelta("Partial".into())))
        .unwrap();
    b.unbounded_send(Ok(GenerationEvent::TextDelta("Answer".into())))
        .unwrap();
    visual.run_until_parked();
    click(&mut visual, "compare-stop-0");
    assert!(a.is_closed());
    assert!(!b.is_closed());
    b.unbounded_send(Ok(GenerationEvent::TextDelta(" B".into())))
        .unwrap();
    b.unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
        FinishReason::Stop,
        None,
    ))))
    .unwrap();
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        let round = main.comparison.as_ref().unwrap().round.as_ref().unwrap();
        assert_eq!(round.replies[0].answer.status.label(), "Stopped");
        assert_eq!(round.replies[0].answer.text, "Partial");
        assert_eq!(round.replies[1].answer.status.label(), "Complete");
        assert_eq!(round.replies[1].answer.text, "Answer B");
    });
    click(&mut visual, "compare-close");
    view.read_with(cx, |main, cx| {
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Unrelated draft"
        );
        assert!(main.tab.composer.read(cx).workspace_root().is_some());
    });
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn compare_from_add_menu_allows_editing_before_sending_and_closing_stops_both(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    let (a, first) = mpsc::unbounded();
    let (b, second) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(first));
    ports.streams.lock().push_back(Box::pin(second));
    let (window, view) = setup_at(cx, ports.clone(), size(px(420.), px(710.)));
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "prompt-add-menu-trigger");
    click(&mut visual, "prompt-compare");
    click(&mut visual, "compare-start");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
    click(&mut visual, "compare-question");
    visual.simulate_input("New question");
    click(&mut visual, "compare-start");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    assert_eq!(ports.captured.lock()[0].messages[0].content, "New question");
    click(&mut visual, "compare-close");
    assert!(a.is_closed() && b.is_closed());
    assert!(view.read_with(cx, |main, _| main.comparison.is_none()));
}

fn open_comparison(
    cx: &mut TestAppContext,
    ports: Arc<TestPorts>,
    width: f32,
    height: f32,
) -> (VisualTestContext, Entity<MainView>) {
    let (window, view) = setup_at(cx, ports, size(px(width), px(height)));
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.open_comparison(
                    "Explain `#[repr(C)]` with Rust and C examples".into(),
                    window,
                    cx,
                );
            });
        })
        .unwrap();
    cx.run_until_parked();
    (VisualTestContext::from_window(window.into(), cx), view)
}

fn long_reply(ports: &TestPorts, prefix: &str) {
    let markdown = format!(
        "### {prefix}\n\n**Layout** and `alignment`\n\n```rust\n#[repr(C)]\nstruct Point {{ x: f64, y: f64 }}\n```\n\n{}",
        "A paragraph about field order, alignment and padding.\n\n".repeat(42)
    );
    complete_reply(ports, markdown);
}

fn complete_reply(ports: &TestPorts, markdown: String) {
    let events = [
        Ok(GenerationEvent::TextDelta(markdown)),
        Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            Some(TokenUsage {
                input_tokens: 24,
                output_tokens: 580,
            }),
        ))),
    ];
    ports
        .streams
        .lock()
        .push_back(Box::pin(futures_util::stream::iter(events)));
}

#[gpui_kit::test]
fn a_blind_vote_reveals_the_matching_models_and_stays_local(cx: &mut TestAppContext) {
    let ports = connected();
    for vote in ["compare-vote-a", "compare-vote-b", "compare-vote-tie"] {
        complete_reply(&ports, "Left model’s reply".into());
        complete_reply(&ports, "Right model’s reply".into());
        let (mut visual, view) = open_comparison(cx, ports.clone(), 1100., 760.);
        let prior = ports.requests.load(Ordering::SeqCst);
        click(&mut visual, "compare-blind");
        assert_eq!(ports.requests.load(Ordering::SeqCst), prior);

        click(&mut visual, "compare-start");
        for identity in [
            "compare-identity-0",
            "compare-identity-1",
            "compare-backend",
        ] {
            assert!(visual.debug_bounds(identity).is_none());
        }
        assert!(visual.debug_bounds("compare-card-0").is_some());
        assert!(visual.debug_bounds("compare-card-1").is_some());
        view.read_with(cx, |main, _| {
            let round = main.comparison.as_ref().unwrap().round.as_ref().unwrap();
            for reply in &round.replies {
                assert_eq!(
                    reply.answer.text,
                    if reply.answer.model == "left" {
                        "Left model’s reply"
                    } else {
                        "Right model’s reply"
                    }
                );
            }
        });
        click(&mut visual, vote);
        assert!(visual.debug_bounds("compare-identity-0").is_some());
        assert!(visual.debug_bounds("compare-identity-1").is_some());
        assert!(visual.debug_bounds("compare-preference").is_some());
        assert!(visual.debug_bounds("compare-vote-a").is_none());
        assert_eq!(ports.requests.load(Ordering::SeqCst), prior + 2);
        click(&mut visual, "compare-close");
    }
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn blind_models_can_be_revealed_on_compact_while_replies_are_pending(cx: &mut TestAppContext) {
    let ports = connected();
    let (a, first) = mpsc::unbounded();
    let (b, second) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(first));
    ports.streams.lock().push_back(Box::pin(second));
    let (mut visual, _) = open_comparison(cx, ports.clone(), 390., 700.);
    click(&mut visual, "compare-blind");
    click(&mut visual, "compare-start");
    assert!(visual.debug_bounds("compare-identity-0").is_none());
    assert!(visual.debug_bounds("compare-vote-a").is_none());

    click(&mut visual, "compare-reveal");
    assert!(visual.debug_bounds("compare-identity-0").is_some());
    assert!(visual.debug_bounds("compare-preference").is_none());
    click(&mut visual, "compare-focus-1");
    assert!(visual.debug_bounds("compare-identity-1").is_some());
    assert!(!a.is_closed() && !b.is_closed());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    click(&mut visual, "compare-close");
    assert!(a.is_closed() && b.is_closed());
}

#[gpui_kit::test]
fn rerunning_a_reply_reuses_its_effort_and_leaves_the_other_stream_running(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    ports.models.lock().truncate(1);
    let (left, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    complete_reply(&ports, "Original right reply".into());
    let (stopped, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    ports
        .streams
        .lock()
        .push_back(Box::pin(futures_util::stream::iter([
            Ok(GenerationEvent::TextDelta("Incomplete retry".into())),
            Ok(GenerationEvent::Completed(GenerationOutcome::new(
                FinishReason::Length,
                None,
            ))),
        ])));
    complete_reply(&ports, "Replacement right reply".into());
    let (mut visual, view) = open_comparison(cx, ports.clone(), 1100., 760.);
    click(&mut visual, "compare-start");
    left.unbounded_send(Ok(GenerationEvent::TextDelta("Left reply".into())))
        .unwrap();
    visual.run_until_parked();

    click(&mut visual, "compare-rerun-1");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 3);
    assert!(visual.debug_bounds("compare-markdown-1").is_none());
    assert!(visual.debug_bounds("compare-markdown-0").is_some());
    click(&mut visual, "compare-stop-1");
    assert!(stopped.is_closed() && !left.is_closed());

    click(&mut visual, "compare-rerun-1");
    view.read_with(cx, |main, _| {
        let round = main.comparison.as_ref().unwrap().round.as_ref().unwrap();
        assert_eq!(
            round.replies[1].answer.status.label(),
            "Output limit reached"
        );
        assert_eq!(round.replies[1].answer.text, "Incomplete retry");
    });
    click(&mut visual, "compare-rerun-1");
    assert!(!left.is_closed());
    left.unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
        FinishReason::Stop,
        None,
    ))))
    .unwrap();
    visual.run_until_parked();
    view.read_with(cx, |main, _| {
        let round = main.comparison.as_ref().unwrap().round.as_ref().unwrap();
        for reply in &round.replies {
            assert_eq!(reply.answer.status.label(), "Complete");
        }
        assert_eq!(round.replies[0].answer.text, "Left reply");
        assert_eq!(round.replies[1].answer.text, "Replacement right reply");
    });
    let requests = ports.captured.lock();
    assert_eq!(requests.len(), 5);
    assert_ne!(requests[0].generation.effort, requests[1].generation.effort);
    assert!(requests[2..].iter().all(|request| request == &requests[1]));
    drop(requests);
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn synthesis_opens_an_editable_new_draft_only_after_both_replies_complete(cx: &mut TestAppContext) {
    let ports = connected();
    let question = "How should I organize the **handoff**?";
    let first = "### Reply one\n\nName the owner.";
    let second = "### Reply two\n\nRecord the next check-in.";
    complete_reply(&ports, first.into());
    let (right, stream) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(stream));
    let (window, view) = setup_at(cx, ports.clone(), size(px(368.), px(600.)));
    cx.run_until_parked();
    let source = view.read_with(cx, |main, _| main.tab.key());
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.composer.update(cx, |composer, cx| {
                    composer.insert_prompt("Keep this draft", window, cx);
                });
                main.open_comparison(question.into(), window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    click(&mut visual, "compare-start");
    click(&mut visual, "compare-synthesis");
    assert_eq!(view.read_with(cx, |main, _| main.open_tabs().count()), 1);
    right
        .unbounded_send(Ok(GenerationEvent::TextDelta(second.into())))
        .unwrap();
    right
        .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
            FinishReason::Stop,
            None,
        ))))
        .unwrap();
    visual.run_until_parked();
    let footer = visual.debug_bounds("compare-footer").unwrap();
    let action = visual.debug_bounds("compare-synthesis").unwrap();
    assert!(footer.contains(&action.origin) && action.right() <= footer.right());
    click(&mut visual, "compare-synthesis");
    view.read_with(cx, |main, cx| {
        assert!(main.comparison.is_none());
        assert_ne!(main.tab.key(), source);
        assert!(main.tab.id.is_none());
        assert_eq!(main.open_tabs().count(), 2);
        let composer = main.tab.composer.read(cx);
        let contents = composer.prompt_text(cx);
        assert!(contents.contains(&format!("## Original question\n\n{question}")));
        assert!(contents.contains(&format!("## Reply A\n\n{first}")));
        assert!(contents.contains(&format!("## Reply B\n\n{second}")));
        assert!(composer.workspace_root().is_none());
        let original = main.open_tabs().find(|tab| tab.key() == source).unwrap();
        assert_eq!(
            original.composer.read(cx).prompt_text(cx),
            "Keep this draft"
        );
    });
    #[cfg(target_os = "macos")]
    visual.simulate_keystrokes("cmd-a");
    #[cfg(not(target_os = "macos"))]
    visual.simulate_keystrokes("ctrl-a");
    visual.simulate_input("A revised synthesis request");
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, cx| main.tab.composer.read(cx).prompt_text(cx)),
        "A revised synthesis request"
    );
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    assert!(ports.saves.lock().is_empty());
}

#[gpui_kit::test]
fn each_side_uses_the_effort_selected_in_its_own_menu(cx: &mut TestAppContext) {
    let ports = connected();
    let (mut visual, view) = open_comparison(cx, ports.clone(), 1040., 760.);
    click(&mut visual, "compare-effort-1");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    assert!(ports.captured.lock().is_empty());
    click(&mut visual, "compare-start");
    // At 1040px the visible sidebar leaves a narrower chat panel, but both
    // answers still fit because the dialog spans the full window.
    assert!(visual.debug_bounds("compare-card-0").is_some());
    assert!(visual.debug_bounds("compare-card-1").is_some());
    let requests = ports.captured.lock().clone();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].generation.effort, EffortLevel::Medium);
    assert_eq!(requests[1].generation.effort, EffortLevel::High);
    click(&mut visual, "compare-edit");
    click(&mut visual, "compare-start");
    assert_eq!(
        ports.captured.lock()[3].generation.effort,
        EffortLevel::High
    );
    click(&mut visual, "compare-close");
    assert_eq!(
        view.read_with(cx, |main, cx| main
            .tab
            .composer
            .read(cx)
            .selected_generation()
            .unwrap()
            .effort),
        EffortLevel::Medium
    );
}

#[gpui_kit::test]
fn switching_models_keeps_supported_effort_and_resets_an_incompatible_choice(
    cx: &mut TestAppContext,
) {
    let ports = connected();
    {
        let mut models = ports.models.lock();
        models[2].display_name = "Fixed model".into();
        models[2].supported_efforts = vec![EffortLevel::XHigh];
        models[2].default_effort = EffortLevel::XHigh;
    }
    let (mut visual, _) = open_comparison(cx, ports.clone(), 1040., 760.);
    click(&mut visual, "compare-effort-0");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    // Switching A to the same model as B is valid because A keeps High.
    click(&mut visual, "compare-model-0");
    visual.simulate_input("right");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    click(&mut visual, "compare-start");
    let first = ports.captured.lock().clone();
    assert_eq!(first.len(), 2);
    assert_eq!(first[0].generation.model, first[1].generation.model);
    assert_eq!(first[0].generation.effort, EffortLevel::High);
    assert_eq!(first[1].generation.effort, EffortLevel::Medium);
    click(&mut visual, "compare-edit");
    click(&mut visual, "compare-model-1");
    visual.simulate_input("fixed");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    click(&mut visual, "compare-start");
    let requests = ports.captured.lock();
    assert_eq!(requests.len(), 4);
    assert_eq!(requests[2].generation.effort, EffortLevel::High);
    assert_eq!(requests[3].generation.model, ModelId::new("third"));
    assert_eq!(requests[3].generation.effort, EffortLevel::XHigh);
}

#[gpui_kit::test]
fn discovery_updates_open_choices_and_sign_out_stops_both_streams(cx: &mut TestAppContext) {
    let ports = connected();
    ports.models.lock().clear();
    let (a, first) = mpsc::unbounded();
    let (b, second) = mpsc::unbounded();
    ports.streams.lock().push_back(Box::pin(first));
    ports.streams.lock().push_back(Box::pin(second));
    let (mut visual, view) = open_comparison(cx, ports.clone(), 1100., 760.);
    assert!(visual.debug_bounds("compare-unavailable").is_some());
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.set_model_catalog(vec![model("left"), model("right")], window, cx);
        });
    });
    visual.run_until_parked();
    click(&mut visual, "compare-effort-1");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.set_model_catalog(vec![model("right"), model("left")], window, cx);
        });
    });
    visual.run_until_parked();
    assert!(ports.captured.lock().is_empty());
    click(&mut visual, "compare-start");
    let captured = ports.captured.lock().clone();
    assert_eq!(captured.len(), 2);
    assert_eq!(captured[0].generation.model, ModelId::new("left"));
    assert_eq!(captured[1].generation.model, ModelId::new("right"));
    assert_eq!(captured[1].generation.effort, EffortLevel::High);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| {
            main.run_account_action(super::super::AccountAction::Disconnect, window, cx);
        });
    });
    visual.run_until_parked();
    assert!(a.is_closed() && b.is_closed());
    click(&mut visual, "compare-rerun-0");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
    click(&mut visual, "compare-edit");
    assert!(visual.debug_bounds("compare-unavailable").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
}

#[gpui_kit::test]
fn a_single_model_can_compare_efforts_and_compact_view_keeps_both_answers(cx: &mut TestAppContext) {
    let ports = connected();
    ports.models.lock().truncate(1);
    long_reply(&ports, "Left");
    long_reply(&ports, "Right");
    let (mut visual, _) = open_comparison(cx, ports.clone(), 412., 640.);
    click(&mut visual, "compare-start");
    let requests = ports.captured.lock().clone();
    assert_eq!(requests.len(), 2);
    assert_eq!(requests[0].generation.model, requests[1].generation.model);
    assert_ne!(requests[0].generation.effort, requests[1].generation.effort);
    assert!(visual.debug_bounds("compare-markdown-0").is_some());
    assert!(visual.debug_bounds("compare-card-1").is_none());
    click(&mut visual, "compare-focus-1");
    assert!(visual.debug_bounds("compare-markdown-1").is_some());
    assert!(visual.debug_bounds("compare-card-0").is_none());
    click(&mut visual, "compare-focus-0");
    assert!(visual.debug_bounds("compare-markdown-0").is_some());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
}

#[gpui_kit::test]
fn long_answers_scroll_independently_below_headers_and_above_the_footer(cx: &mut TestAppContext) {
    let ports = connected();
    long_reply(&ports, "First");
    long_reply(&ports, "Second");
    let (mut visual, view) = open_comparison(cx, ports.clone(), 1920., 1010.);
    click(&mut visual, "compare-start");
    click(&mut visual, "compare-toggle-question");
    let question = visual.debug_bounds("compare-prompt").unwrap();
    let footer = visual.debug_bounds("compare-footer").unwrap();
    let left = visual.debug_bounds("compare-answer-0").unwrap();
    let right = visual.debug_bounds("compare-answer-1").unwrap();
    let heading = visual.debug_bounds("compare-heading-0").unwrap();
    assert!(
        heading.top() >= question.bottom(),
        "{heading:?} overlaps {question:?}"
    );
    assert!(left.top() >= heading.bottom());
    assert!(
        left.bottom() <= footer.top(),
        "{left:?} overlaps {footer:?}"
    );
    assert_eq!(left.top(), right.top());
    assert_eq!(left.bottom(), right.bottom());
    assert!(left.right() < right.left());
    assert!(left.size.width > px(520.));
    visual.simulate_event(gpui_kit::ScrollEvent {
        position: right.center(),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-340.))),
        ..Default::default()
    });
    visual.run_until_parked();
    let offsets = || {
        view.read_with(cx, |main, _| {
            let dialog = main.comparison.as_ref().unwrap();
            [dialog.scroll[0].offset().y, dialog.scroll[1].offset().y]
        })
    };
    let previous = offsets();
    assert_eq!(previous[0], px(0.));
    assert!(previous[1] < px(0.), "{previous:?}");
    assert_eq!(visual.debug_bounds("compare-heading-0").unwrap(), heading);
    assert_eq!(visual.debug_bounds("compare-footer").unwrap(), footer);
    click(&mut visual, "compare-focus-0");
    assert!(visual.debug_bounds("compare-card-1").is_none());
    click(&mut visual, "compare-focus-both");
    assert_eq!(offsets(), previous);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
}

#[gpui_kit::test]
fn comparison_catalog_refresh_requires_a_new_model_before_sending(cx: &mut TestAppContext) {
    check_comparison_catalog_refresh(cx, false);
}

#[gpui_kit::test]
fn comparison_catalog_refresh_requires_a_new_effort_before_sending(cx: &mut TestAppContext) {
    check_comparison_catalog_refresh(cx, true);
}

fn check_comparison_catalog_refresh(cx: &mut TestAppContext, keep_model: bool) {
    let ports = connected();
    let (mut visual, view) = open_comparison(cx, ports.clone(), 1100., 760.);
    click(&mut visual, "compare-effort-1");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    let replacement = if keep_model {
        ModelDescriptor {
            supported_efforts: vec![EffortLevel::Medium],
            ..model("right")
        }
    } else {
        model("third")
    };
    click(&mut visual, "compare-question");
    for _ in 0..2 {
        visual.update(|window, cx| {
            view.update(cx, |main, cx| {
                main.set_model_catalog(vec![model("left"), replacement.clone()], window, cx);
            });
        });
        visual.run_until_parked();
        assert!(visual.debug_bounds("compare-unavailable").is_some());
        let status = if keep_model {
            "Choose a new effort for model B."
        } else {
            "List changed. Choose model B."
        };
        visual.update(|window, _| {
            assert_eq!(
                window.find_by_label(status).role(),
                Some(gpui_kit::Role::Status)
            );
            assert_eq!(
                window.find_by_label("Question for both models").focused(),
                Some(true)
            );
        });
        click(&mut visual, "compare-start");
        assert!(ports.captured.lock().is_empty());
    }
    if keep_model {
        click(&mut visual, "compare-effort-1");
        visual.simulate_keystrokes("down enter");
    } else {
        click(&mut visual, "compare-model-1");
        visual.simulate_input("third");
        visual.run_until_parked();
        visual.simulate_keystrokes("enter");
    }
    visual.run_until_parked();
    assert!(visual.debug_bounds("compare-unavailable").is_none());
    click(&mut visual, "compare-start");
    let sent = ports.captured.lock();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].generation.model, ModelId::new("left"));
    assert_eq!(sent[1].generation.model, replacement.id);
    assert_eq!(sent[1].generation.effort, EffortLevel::Medium);
    for request in sent.iter() {
        assert_eq!(
            request.messages[0].content,
            "Explain `#[repr(C)]` with Rust and C examples"
        );
    }
}

#[gpui_kit::test]
fn comparison_reload_recovers_the_same_question_without_submitting(cx: &mut TestAppContext) {
    let ports = connected();
    let (mut visual, view) = open_comparison(cx, ports.clone(), 368., 600.);
    ports.fail_models.store(true, Ordering::SeqCst);
    visual.update(|window, cx| {
        view.update(cx, |main, cx| main.load_models(window, cx));
    });
    visual.run_until_parked();
    assert!(matches!(
        view.read_with(cx, |main, _| main.model_catalog_state),
        super::super::ModelCatalogState::Failed(_)
    ));
    assert!(visual.debug_bounds("compare-reload").is_some());
    assert!(visual.debug_bounds("compare-start").is_none());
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
    assert_eq!(sent[0].generation.model, ModelId::new("left"));
    assert_eq!(sent[1].generation.model, ModelId::new("right"));
    assert_eq!(
        sent[0].messages[0].content,
        "Explain `#[repr(C)]` with Rust and C examples"
    );
}

#[gpui_kit::test]
fn keyboard_pages_compact_setup_and_long_replies_above_comparison_footer(cx: &mut TestAppContext) {
    let ports = connected();
    long_reply(&ports, "First");
    long_reply(&ports, "Second");
    let (mut visual, _) = open_comparison(cx, ports, 368., 600.);
    visual.update(|w, _| w.activate_window());
    visual.run_until_parked();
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
