//! Native previews of the two-reply comparison and the synthesis draft.
use super::*;
use futures_channel::mpsc;
use gpui_kit::ElementId;
use std::time::Duration;

const QUESTION: &str = "How should our team hand off an incident between shifts?";
const FIRST: &str = "### Start with what changed\n\nPut the current impact in the first sentence. The incoming shift should know who is affected and whether the situation is improving.\n\n1. **Name the owner.** Give the outgoing and incoming leads a moment to confirm the transfer.\n2. **Record the last action.** Include the result and when it was observed.\n3. **Set the next check.** Give it a time and name the signal to watch.\n\nKeep the longer timeline in the incident log so the handoff stays easy to scan.";
const SECOND: &str = "### Write a note the next shift can act on\n\n> Checkout latency is back below 300 ms. The queue is still draining. Priya takes over at 18:00 and will check the backlog at 18:15.\n\nFollow the summary with two short sections.\n\n- **In progress** lists work someone has started and where it stands.\n- **If it gets worse** gives a threshold and an action, such as paging the on-call lead if the queue grows for ten minutes.\n\nHave the next owner repeat the next action before the outgoing shift leaves.";
const UPDATED: &str = "### Use a short handoff with an explicit owner\n\nLead with the incident’s current impact and the latest confirmed change. Then record the incoming owner, the next check, and the conditions that should trigger escalation.\n\nClose the handoff by asking the incoming owner to confirm the plan.";

fn press(cx: &mut HeadlessAppContext, handle: WindowHandle<Root>, id: impl Into<ElementId>) {
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

#[test]
#[ignore = "Exports comparison workflows through the native renderer"]
fn export_comparison_previews() {
    for (appearance, device, viewport) in [
        (AppearanceMode::Dark, "dark", (1260., 800.)),
        (AppearanceMode::Light, "compact", (390., 690.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        let ports = Arc::new(TestPorts::default());
        for (answer, output_tokens) in [(FIRST, 157), (SECOND, 173)] {
            ports
                .streams
                .lock()
                .push_back(Box::pin(futures_util::stream::iter([
                    Ok(GenerationEvent::TextDelta(answer.into())),
                    Ok(GenerationEvent::Completed(GenerationOutcome::new(
                        FinishReason::Stop,
                        Some(TokenUsage {
                            input_tokens: 21,
                            output_tokens,
                        }),
                    ))),
                ])));
        }
        let (retry, stream) = mpsc::unbounded();
        ports.streams.lock().push_back(Box::pin(stream));
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                main.send_message = SendMessage::new(ports.clone(), ports.clone());
                main.set_model_catalog(
                    vec![
                        ModelDescriptor {
                            display_name: "GPT-6.1 Terra".into(),
                            ..model("gpt-6.1-terra")
                        },
                        ModelDescriptor {
                            display_name: "GPT-6.1 Luna".into(),
                            default_effort: EffortLevel::High,
                            ..model("gpt-6.1-luna")
                        },
                    ],
                    window,
                    cx,
                );
                main.tab.composer.update(cx, |composer, cx| {
                    composer.insert_prompt("Update the handoff checklist", window, cx);
                });
                main.open_comparison(QUESTION.into(), window, cx);
            });
        })
        .unwrap();
        press(&mut cx, handle, "compare-blind");
        if device == "dark" {
            // Give the checked switch time to complete its travel before capture.
            cx.update_window(handle.into(), |_, window, cx| window.render_frame(cx))
                .unwrap();
            cx.advance_clock(Duration::from_millis(650));
            save(&mut cx, handle, "dark-comparison-setup");
        }
        press(&mut cx, handle, "compare-start");
        save(&mut cx, handle, &format!("{device}-blind-comparison"));
        if device == "compact" {
            press(&mut cx, handle, "compare-reveal");
            save(&mut cx, handle, "compact-revealed-a");
            press(&mut cx, handle, ("compare-focus", 1_usize));
            save(&mut cx, handle, "compact-revealed-b");
            continue;
        }
        press(&mut cx, handle, "compare-vote-a");
        save(&mut cx, handle, "dark-comparison-revealed");
        press(&mut cx, handle, ("comparison-reply-action", 0_usize));
        retry
            .unbounded_send(Ok(GenerationEvent::TextDelta(UPDATED.into())))
            .unwrap();
        save(&mut cx, handle, "dark-comparison-rerun");
        retry
            .unbounded_send(Ok(GenerationEvent::Completed(GenerationOutcome::new(
                FinishReason::Stop,
                None,
            ))))
            .unwrap();
        press(&mut cx, handle, "compare-synthesis");
        view.read_with(&cx, |main, cx| {
            assert!(main.tab.composer.read(cx).prompt_text(cx).contains(UPDATED));
        });
        assert_eq!(ports.requests.load(Ordering::SeqCst), 3);
        save(&mut cx, handle, "dark-comparison-synthesis");
    }
    export_short_reading();
}

fn export_short_reading() {
    let (mut cx, handle, view) = preview(AppearanceMode::Light, (368., 600.), false);
    let ports = Arc::new(TestPorts::default());
    for prefix in ["First", "Second"] {
        super::super::compare::long_reply(&ports, prefix);
    }
    cx.update_window(handle.into(), |_, w, cx| {
        view.update(cx, |main, cx| {
            main.send_message = SendMessage::new(ports.clone(), ports.clone());
            main.set_model_catalog(vec![model("terra"), model("luna")], w, cx);
            main.open_comparison(
                format!(
                    "{QUESTION}\n{}\nWhat is the next step?",
                    "Describe the pending checks.\n".repeat(14)
                ),
                w,
                cx,
            );
        });
    })
    .unwrap();
    press(&mut cx, handle, "compare-start");
    press(&mut cx, handle, ("compare-focus", 1_usize));
    for key in ["pagedown", "home"] {
        cx.update_window(handle.into(), |_, w, cx| {
            w.activate_window();
            w.press(key, cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("short-reply-{key}"));
    }
    press(&mut cx, handle, "compare-toggle-question");
    save(&mut cx, handle, "short-expanded-question");
    focus_control(&mut cx, handle, "Original question");
    cx.update_window(handle.into(), |_, w, cx| w.press("end", cx))
        .unwrap();
    save(&mut cx, handle, "short-question-end");
}

#[test]
#[ignore = "Exports a comparison awaiting a replacement model or effort"]
fn export_comparison_refresh_previews() {
    for (theme, size, name) in [
        (AppearanceMode::Dark, (1150., 760.), "wide"),
        (AppearanceMode::Light, (390., 690.), "compact"),
        (AppearanceMode::Light, (368., 600.), "short"),
    ] {
        let mut source = None;
        let (mut cx, handle, view) = preview_with(theme, size, false, |ports| {
            source = Some(ports.clone());
        });
        source.unwrap().fail_models.store(true, Ordering::SeqCst);
        let left = model("terra");
        let right = ModelDescriptor {
            default_effort: EffortLevel::High,
            ..model("luna")
        };
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                main.set_model_catalog(vec![left.clone(), right.clone()], window, cx);
                main.open_comparison(QUESTION.into(), window, cx);
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-comparison-before"));
        if name == "short" {
            cx.update_window(handle.into(), |_, w, cx| {
                w.activate_window();
                w.press("shift-tab", cx);
            })
            .unwrap();
            cx.run_until_parked();
            cx.update_window(handle.into(), |_, w, cx| w.press("pagedown", cx))
                .unwrap();
            save(&mut cx, handle, "short-comparison-scroll");
            cx.update_window(handle.into(), |_, w, cx| {
                w.press("home", cx);
            })
            .unwrap();
            save(&mut cx, handle, "short-comparison-home");
            cx.update_window(handle.into(), |_, w, cx| {
                w.press("tab", cx);
            })
            .unwrap();
        }
        if name == "short" {
            focus_control(&mut cx, handle, "Blind comparison");
            save(&mut cx, handle, "short-comparison-blind-focus");
            press(&mut cx, handle, "compare-blind");
            focus_control(&mut cx, handle, "Question for both models");
            cx.advance_clock(Duration::from_millis(650));
            save(&mut cx, handle, "short-comparison-blind-on");
            press(&mut cx, handle, "compare-close");
            cx.update_window(handle.into(), |_, w, cx| {
                view.update(cx, |main, cx| main.open_comparison(QUESTION.into(), w, cx));
            })
            .unwrap();
        }
        for (state, update) in [
            (
                "effort",
                ModelDescriptor {
                    default_effort: EffortLevel::Medium,
                    supported_efforts: vec![EffortLevel::Medium],
                    ..right
                },
            ),
            ("model", model("nova")),
        ] {
            cx.update_window(handle.into(), |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.set_model_catalog(vec![left.clone(), update], window, cx);
                });
            })
            .unwrap();
            save(&mut cx, handle, &format!("{name}-comparison-{state}"));
        }
        cx.update_window(handle.into(), |_, w, cx| {
            view.update(cx, |main, cx| main.load_models(w, cx));
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-comparison-failure"));
    }
}

fn focus_control(cx: &mut HeadlessAppContext, handle: WindowHandle<Root>, label: &'static str) {
    use gpui_kit::test::TestQueryExt as _;
    cx.update_window(handle.into(), |_, w, cx| {
        for _ in 0..18 {
            w.render_frame(cx);
            if w.find_by_label(label).focused() == Some(true) {
                return;
            }
            w.press("tab", cx);
        }
        panic!("{label} is unreachable");
    })
    .unwrap();
    cx.run_until_parked();
}

#[test]
#[ignore = "Exports the running and disconnected comparison and failed model discovery"]
fn export_comparison_recovery_previews() {
    for (theme, name, pending) in [
        (AppearanceMode::Light, "short", true),
        (AppearanceMode::Dark, "dark", false),
    ] {
        let mut source = None;
        let (mut cx, handle, view) = preview_with(theme, (368., 600.), false, |ports| {
            source = Some(ports.clone());
            ports.models.lock().push(model("luna"));
        });
        let ports = source.unwrap();
        // This fixture owns both streams, including cancellation on disconnect.
        ports.streams.lock().clear();
        let (first, a) = mpsc::unbounded();
        let (second, b) = mpsc::unbounded();
        if pending {
            ports.streams.lock().push_back(Box::pin(a));
            ports.streams.lock().push_back(Box::pin(b));
        } else {
            for text in [FIRST, SECOND] {
                super::super::compare::complete_reply(&ports, text.into());
            }
        }
        cx.update_window(handle.into(), |_, w, cx| {
            view.update(cx, |main, cx| main.open_comparison(QUESTION.into(), w, cx));
        })
        .unwrap();
        press(&mut cx, handle, "compare-start");
        if pending {
            first
                .unbounded_send(Ok(GenerationEvent::TextDelta(
                    "```rust\nlet owner = team.on_call();\n```".into(),
                )))
                .unwrap();
            second
                .unbounded_send(Ok(GenerationEvent::TextDelta(
                    "Agree on the next check.".into(),
                )))
                .unwrap();
            save(&mut cx, handle, "short-comparison-streams");
            cx.update_window(handle.into(), |_, w, cx| w.hover("compare-close", cx))
                .unwrap();
            cx.run_until_parked();
            cx.advance_clock(Duration::from_millis(900));
            save(&mut cx, handle, "short-comparison-close");
            press(&mut cx, handle, ("compare-focus", 1_usize));
            // Let the close tooltip finish its 300 ms grace period.
            cx.advance_clock(Duration::from_millis(400));
        }
        cx.update_window(handle.into(), |_, w, cx| {
            view.update(cx, |main, cx| {
                if pending {
                    main.run_account_action(crate::app::AccountAction::Disconnect, w, cx);
                } else {
                    ports.fail_models.store(true, Ordering::SeqCst);
                    main.load_models(w, cx);
                }
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-comparison-recovery"));
        assert_eq!(ports.requests.load(Ordering::SeqCst), 2);
        if pending {
            assert!(first.is_closed() && second.is_closed());
            cx.update_window(handle.into(), |_, w, cx| w.hover("compare-close", cx))
                .unwrap();
            cx.run_until_parked();
            cx.advance_clock(Duration::from_millis(900));
            save(&mut cx, handle, "short-comparison-stopped-close");
            press(&mut cx, handle, "compare-copy-question");
            cx.advance_clock(Duration::from_millis(400));
            save(&mut cx, handle, "short-comparison-copied");
            cx.advance_clock(Duration::from_secs(2));
            save(&mut cx, handle, "short-comparison-copy-reset");
            press(&mut cx, handle, ("comparison-copy", 1_usize));
            save(&mut cx, handle, "short-comparison-copy-reply");
            press(&mut cx, handle, ("compare-focus", 0_usize));
            press(&mut cx, handle, "compare-copy-question");
            press(&mut cx, handle, ("comparison-code-a", 0_usize));
            save(&mut cx, handle, "short-comparison-copy-code");
        }
    }
}
