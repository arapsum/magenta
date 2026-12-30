use super::*;
use gpui_kit::{
    AppContext as _, Focusable as _, Modifiers, ScrollDelta, ScrollEvent,
    component::Root,
    point, px,
    test::{TestQueryExt as _, TestWindowExt as _},
};

#[cfg(target_os = "macos")]
const SELECT_ALL: &str = "cmd-a";
#[cfg(not(target_os = "macos"))]
const SELECT_ALL: &str = "ctrl-a";

#[gpui_kit::test]
fn long_catalog_keeps_new_models_reachable_and_selectable(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(960.), px(720.)), PromptComposer::new);
    let mut catalog = (0..16)
        .map(|index| model(&format!("catalog-model-{index}"), EffortLevel::Medium))
        .collect::<Vec<_>>();
    catalog.push(ModelDescriptor {
        supported_efforts: vec![EffortLevel::Low, EffortLevel::High],
        ..model("gpt-6.1-terra", EffortLevel::High)
    });
    window
        .update(cx, |composer, _, cx| composer.set_models(catalog, cx))
        .unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let trigger = visual.debug_bounds("prompt-model-selector").unwrap();
    visual.simulate_click(trigger.center(), Modifiers::default());
    visual.run_until_parked();
    let list = visual.debug_bounds("prompt-model-list").unwrap();
    let surface = visual.debug_bounds("prompt-model-picker-surface").unwrap();
    assert!(surface.size.height <= px(420.));
    let latest = "model-openai-gpt-6.1-terra";
    let before = visual.debug_bounds(latest).unwrap();
    assert!(before.top() >= surface.bottom());
    visual.simulate_event(ScrollEvent {
        position: list.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-1600.))),
        ..Default::default()
    });
    visual.run_until_parked();
    let after = visual.debug_bounds(latest).unwrap();
    assert!(after.top() < before.top());
    assert!(after.center().y >= surface.top() && after.center().y <= surface.bottom());
    visual.simulate_click(after.center(), Modifiers::default());
    visual.run_until_parked();
    let commit = visual.debug_bounds("model-confirm").unwrap();
    visual.simulate_click(commit.center(), Modifiers::default());
    visual.run_until_parked();
    window
        .update(cx, |composer, _, _| {
            assert_eq!(
                composer.model.as_ref().map(|model| model.id.0.as_str()),
                Some("gpt-6.1-terra")
            );
            assert_eq!(composer.effort, Some(EffortLevel::High));
            assert_eq!(
                composer
                    .model
                    .as_ref()
                    .map(|model| model.supported_efforts.as_slice()),
                Some([EffortLevel::Low, EffortLevel::High].as_slice())
            );
        })
        .unwrap();
}

#[gpui_kit::test]
fn compact_search_shows_both_matches_and_cancel_keeps_the_current_model(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    for (width, height) in [
        (344., 480.),
        (374., 480.),
        (374., 519.),
        (374., 520.),
        (374., 560.),
        (452., 560.),
    ] {
        let window = cx.open_window(size(px(width), px(height)), PromptComposer::new);
        window
            .update(cx, |composer, window, cx| {
                let first = model("terra", EffortLevel::Low);
                composer.set_models(
                    vec![first.clone(), model("terra-mini", EffortLevel::High)],
                    cx,
                );
                composer.select_model(first, cx);
                composer.focus_model_selector(window, cx);
            })
            .unwrap();
        let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        visual.simulate_keystrokes("enter");
        visual.simulate_input("terra");
        visual.run_until_parked();
        let list = visual.debug_bounds("prompt-model-list").unwrap();
        for id in ["model-openai-terra", "model-openai-terra-mini"] {
            let row = visual.debug_bounds(id).unwrap();
            assert!(
                row.top() >= list.top() && row.bottom() <= list.bottom(),
                "{row:?} {list:?}"
            );
        }
        visual.simulate_keystrokes("down enter");
        visual.run_until_parked();
        window
            .update(&mut visual, |composer, _, _| {
                assert_eq!(
                    composer.model_picker.pending.as_ref().unwrap().id.0,
                    "terra-mini"
                );
            })
            .unwrap();
        let picker = visual.debug_bounds("prompt-model-picker-surface").unwrap();
        assert!(picker.left() >= px(8.) && picker.right() <= px(width - 8.));
        for id in ["model-cancel", "model-confirm"] {
            let bounds = visual.debug_bounds(id).unwrap();
            assert!(bounds.left() >= picker.left() && bounds.right() <= picker.right());
            assert!(bounds.top() >= px(0.) && bounds.bottom() <= px(height));
        }
        visual.simulate_keystrokes("escape");
        visual.run_until_parked();
        assert!(visual.debug_bounds("prompt-model-picker-surface").is_none());
        window
            .update(cx, |composer, _, _| {
                assert_eq!(composer.model.as_ref().unwrap().id.0, "terra");
                assert_eq!(composer.effort, Some(EffortLevel::Low));
            })
            .unwrap();
    }
}

#[gpui_kit::test]
fn automatic_names_the_policy_until_the_user_stages_an_effort(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(374.), px(560.)), PromptComposer::new);
    window
        .update(cx, |composer, window, cx| {
            composer.set_models(
                vec![ModelDescriptor {
                    supported_efforts: vec![EffortLevel::Low, EffortLevel::High],
                    ..model("terra", EffortLevel::Low)
                }],
                cx,
            );
            assert!(composer.active_generation_is_automatic());
            composer.insert_prompt("Keep this draft", window, cx);
            composer.focus_model_selector(window, cx);
        })
        .unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    for query in ["", "nebula"] {
        if !query.is_empty() {
            visual.simulate_input(query);
            visual.run_until_parked();
            assert!(visual.debug_bounds("prompt-model-picker-empty").is_some());
        }
        visual.update(|w, _| {
            assert_eq!(w.find("model-confirm").label(), Some("Use Automatic"));
        });
    }
    visual.simulate_keystrokes("ctrl-enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-model-picker-surface").is_none());
    window
        .update(&mut visual, |composer, _, cx| {
            assert!(composer.active_generation_is_automatic());
            assert_eq!(composer.prompt_text(cx), "Keep this draft");
        })
        .unwrap();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    let high = visual.debug_bounds("effort-high").unwrap().center();
    visual.simulate_click(high, Modifiers::default());
    visual.run_until_parked();
    // Filtering to the same resolved model must keep the proposed effort.
    let search = visual.debug_bounds("prompt-model-search").unwrap().center();
    visual.simulate_click(search, Modifiers::default());
    visual.simulate_input("terra");
    visual.run_until_parked();
    visual.update(|w, _| {
        assert_eq!(w.find("model-confirm").label(), Some("Use terra, High"));
    });
    visual.simulate_keystrokes("ctrl-enter");
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, _| {
            assert!(!composer.active_generation_is_automatic());
            assert_eq!(composer.effort, Some(EffortLevel::High));
        })
        .unwrap();
}

#[gpui_kit::test]
fn staged_effort_keeps_its_model_when_the_catalog_changes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    for manual in [true, false] {
        let window = cx.open_window(size(px(374.), px(560.)), PromptComposer::new);
        window
            .update(cx, |composer, window, cx| {
                let current = model("terra", EffortLevel::Low);
                composer.set_models(vec![current.clone()], cx);
                if manual {
                    composer.select_model(current, cx);
                }
                composer.insert_prompt("Keep this draft", window, cx);
                composer.focus_model_selector(window, cx);
            })
            .unwrap();
        let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        for id in ["effort-high", "prompt-model-search"] {
            let center = visual.debug_bounds(id).unwrap().center();
            visual.simulate_click(center, Modifiers::default());
            visual.run_until_parked();
        }
        visual.simulate_input("terra");
        visual.run_until_parked();
        visual.update(|w, _| {
            assert_eq!(w.find("model-confirm").label(), Some("Use terra, High"));
        });
        window
            .update(&mut visual, |composer, _, cx| {
                composer.set_models(vec![model("terra-mini", EffortLevel::Low)], cx);
            })
            .unwrap();
        visual.run_until_parked();
        visual.simulate_keystrokes("ctrl-enter");
        visual.run_until_parked();
        assert!(visual.debug_bounds("prompt-model-picker-surface").is_some());
        window
            .update(&mut visual, |composer, _, cx| {
                assert_eq!(
                    composer.model_picker.pending.as_ref().unwrap().id.0,
                    "terra"
                );
                assert_eq!(composer.model_picker.effort, Some(EffortLevel::High));
                assert_eq!(composer.prompt_text(cx), "Keep this draft");
                assert_eq!(composer.active_generation_is_automatic(), !manual);
            })
            .unwrap();
    }
}

#[gpui_kit::test]
fn refresh_requires_a_supported_replacement_for_a_removed_staged_effort(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    for (replacement, id) in [
        (EffortLevel::Low, "effort-low"),
        (EffortLevel::None, "effort-none"),
    ] {
        let mut composer = None;
        let window = cx.open_window(size(px(374.), px(480.)), |window, cx| {
            let view = cx.new(|cx| {
                let mut composer = PromptComposer::new(window, cx);
                composer.set_models(vec![model("terra", EffortLevel::Low)], cx);
                composer.insert_prompt("Keep this draft", window, cx);
                composer.focus_model_selector(window, cx);
                composer
            });
            composer = Some(view.clone());
            Root::new(view, window, cx)
        });
        let composer = composer.unwrap();
        let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
        visual.update(|w, _| w.activate_window());
        visual.run_until_parked();
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        let high = visual.debug_bounds("effort-high").unwrap().center();
        visual.simulate_click(high, Modifiers::default());
        visual.run_until_parked();
        composer.update(&mut visual, |composer, cx| {
            assert_eq!(composer.model_picker.effort, Some(EffortLevel::High));
            composer.set_models(
                vec![ModelDescriptor {
                    supported_efforts: vec![replacement.clone()],
                    ..model("terra", replacement.clone())
                }],
                cx,
            );
        });
        visual.run_until_parked();
        visual.simulate_keystrokes("ctrl-enter");
        visual.run_until_parked();
        assert!(visual.debug_bounds("prompt-model-picker-surface").is_some());
        assert!(visual.debug_bounds("prompt-effort-unavailable").is_some());
        assert!(visual.debug_bounds("effort-high").is_none());
        visual.update(|w, _| assert_eq!(w.find("model-confirm").label(), Some("Confirm")));
        if replacement == EffortLevel::None {
            let search = visual.debug_bounds("prompt-model-search").unwrap().center();
            visual.simulate_click(search, Modifiers::default());
            visual.run_until_parked();
            visual.simulate_keystrokes("tab");
            visual.run_until_parked();
            visual.update(|w, _| {
                assert_eq!(w.find_by_label("None effort").focused(), Some(true));
            });
            visual.update(|w, cx| w.press("enter", cx));
        } else {
            let choice = visual.debug_bounds(id).unwrap().center();
            visual.simulate_click(choice, Modifiers::default());
        }
        visual.run_until_parked();
        visual.update(|w, cx| {
            let picker = &composer.read(cx).model_picker;
            assert_eq!(picker.effort.as_ref(), Some(&replacement));
            if replacement == EffortLevel::None {
                assert!(picker.search.focus_handle(cx).is_focused(w));
            }
        });
        assert!(visual.debug_bounds("prompt-effort-unavailable").is_none());
        assert!(visual.debug_bounds("prompt-model-picker-surface").is_some());
        visual.simulate_keystrokes("ctrl-enter");
        visual.run_until_parked();
        assert!(visual.debug_bounds("prompt-model-picker-surface").is_none());
        composer.update(&mut visual, |composer, cx| {
            assert_eq!(composer.effort.as_ref(), Some(&replacement));
            assert_eq!(composer.prompt_text(cx), "Keep this draft");
            assert!(!composer.active_generation_is_automatic());
        });
    }
}

#[gpui_kit::test]
fn saved_effort_recovers_to_the_only_catalog_default(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(374.), px(560.)), PromptComposer::new);
    window
        .update(cx, |composer, window, cx| {
            let current = ModelDescriptor {
                supported_efforts: vec![],
                ..model("terra", EffortLevel::Low)
            };
            let saved = GenerationConfig::new(
                current.provider.clone(),
                current.id.clone(),
                EffortLevel::High,
            );
            composer.set_models(vec![current], cx);
            composer.set_configuration(&saved, cx);
            composer.focus_model_selector(window, cx);
        })
        .unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    visual.simulate_keystrokes("ctrl-enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-effort-unavailable").is_some());
    let low = visual.debug_bounds("effort-low").unwrap().center();
    visual.simulate_click(low, Modifiers::default());
    visual.run_until_parked();
    visual.simulate_keystrokes("ctrl-enter");
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, _| {
            assert!(composer.active_effort_available());
            assert_eq!(composer.effort, Some(EffortLevel::Low));
        })
        .unwrap();
}

#[gpui_kit::test]
fn model_confirmation_omits_effort_when_the_model_has_no_effort_control(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let long = "local-for-the-development-workspace-small-quantized";
    for (width, height, name, efforts) in [
        (344., 480., long, vec![EffortLevel::None]),
        (374., 480., long, vec![]),
        (374., 480., "local", vec![EffortLevel::None]),
        (1180., 800., "local", vec![]),
    ] {
        let window = cx.open_window(size(px(width), px(height)), PromptComposer::new);
        window
            .update(cx, |composer, window, cx| {
                composer.set_models(
                    vec![ModelDescriptor {
                        supported_efforts: efforts,
                        ..model(name, EffortLevel::None)
                    }],
                    cx,
                );
                composer.focus_model_selector(window, cx);
            })
            .unwrap();
        let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.simulate_input("local");
        visual.run_until_parked();
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        assert!(visual.debug_bounds("prompt-model-efforts").is_none());
        visual.update(|w, _| {
            let confirm = w.find("model-confirm");
            assert_eq!(confirm.label(), Some(format!("Use {name}").as_str()));
            let picker = w.find("prompt-model-picker-surface").bounds();
            let cancel = w.find("model-cancel").bounds();
            assert!(confirm.bounds().is_contained_within(&picker));
            assert!(confirm.bounds().left() > cancel.right());
            assert_eq!(confirm.description(), None);
        });
        visual.simulate_keystrokes("ctrl-enter");
        visual.run_until_parked();
        window
            .update(&mut visual, |composer, _, _| {
                assert!(!composer.active_generation_is_automatic());
                assert_eq!(composer.effort, Some(EffortLevel::None));
            })
            .unwrap();
    }
}

#[gpui_kit::test]
fn model_confirmation_names_the_staged_choice_even_after_search_changes(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(374.), px(480.)), PromptComposer::new);
    window
        .update(cx, |composer, window, cx| {
            let first = model("terra", EffortLevel::Low);
            composer.set_models(
                vec![first.clone(), model("terra-mini", EffortLevel::High)],
                cx,
            );
            composer.select_model(first, cx);
            composer.insert_prompt("Keep this draft", window, cx);
            composer.focus_model_selector(window, cx);
        })
        .unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    for (stage, filter_out, expected) in [
        (false, false, "terra"),
        (true, true, "terra"),
        (true, false, "terra-mini"),
    ] {
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        visual.simulate_input("terra");
        visual.simulate_keystrokes("down");
        visual.run_until_parked();
        visual.update(|w, _| {
            assert_eq!(w.find("model-confirm").label(), Some("Use terra"));
        });
        if stage {
            visual.simulate_keystrokes("enter");
            visual.run_until_parked();
            visual.update(|w, _| {
                assert_eq!(
                    w.find("model-confirm").label(),
                    Some("Use terra-mini, High")
                );
            });
        }
        if filter_out {
            // A new search discards an ineligible preview. Confirm names
            // the retained selection even when no result matches.
            visual.simulate_keystrokes(SELECT_ALL);
            visual.simulate_input("nebula");
            visual.run_until_parked();
            assert!(visual.debug_bounds("prompt-model-picker-empty").is_some());
            visual.update(|w, _| {
                assert_eq!(w.find("model-confirm").label(), Some("Use terra"));
            });
        }
        visual.simulate_keystrokes("ctrl-enter");
        visual.run_until_parked();
        window
            .update(&mut visual, |composer, _, cx| {
                assert_eq!(composer.model.as_ref().unwrap().id.0, expected);
                assert_eq!(composer.prompt_text(cx), "Keep this draft");
            })
            .unwrap();
    }
}

#[gpui_kit::test]
fn compact_picker_keeps_effort_selection_inside_the_window(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(374.), px(480.)), PromptComposer::new);
    window
        .update(cx, |composer, window, cx| {
            composer.set_agent_capability(AgentCapability::Files, cx);
            let model = ModelDescriptor {
                description: Some("Handles long documents and multi-step tasks.".into()),
                supported_efforts: EffortLevel::ALL.to_vec(),
                limits: GenerationLimits {
                    context_window_tokens: 400_000,
                    max_output_tokens: 128_000,
                },
                ..model("a-long-model-name-that-needs-truncation", EffortLevel::Low)
            };
            composer.set_models(vec![model.clone()], cx);
            composer.select_model(model, cx);
            composer.focus(window, cx);
        })
        .unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let trigger = visual.debug_bounds("prompt-model-selector").unwrap();
    assert!(visual.debug_bounds("prompt-workspace").unwrap().right() <= trigger.left());
    assert!(trigger.right() < px(342.));
    visual.simulate_click(trigger.center(), Modifiers::default());
    visual.run_until_parked();
    let picker = visual.debug_bounds("prompt-model-picker-surface").unwrap();
    let list = visual.debug_bounds("prompt-model-list").unwrap();
    let details = visual.debug_bounds("prompt-model-details").unwrap();
    let limits = visual.debug_bounds("prompt-model-limits").unwrap();
    visual.update(|w, _| {
        assert_eq!(
            w.find_by_label("Model and effort").role(),
            Some(gpui_kit::Role::Group)
        );
        for label in [
            "Context window, 400,000 tokens",
            "Max output, 128,000 tokens",
        ] {
            assert!(
                w.find_all_by_role(gpui_kit::Role::Label)
                    .iter()
                    .any(|n| n.value() == Some(label)),
                "{label}"
            );
        }
    });
    let description = visual.debug_bounds("prompt-model-description").unwrap();
    let effort = visual.debug_bounds("effort-max").unwrap();
    assert!(picker.left() >= px(0.) && picker.right() <= px(374.));
    assert!(details.top() >= list.bottom());
    assert!(limits.top() >= details.top());
    assert!(description.top() >= limits.bottom());
    assert!(effort.top() >= description.bottom());
    assert!(effort.right() < picker.right() && effort.bottom() < picker.bottom());
    visual.simulate_click(effort.center(), Modifiers::default());
    visual.run_until_parked();
    let cancel = visual.debug_bounds("model-cancel").unwrap();
    visual.simulate_click(cancel.center(), Modifiers::default());
    visual.run_until_parked();
    window
        .update(cx, |composer, window, cx| {
            assert_eq!(composer.effort, Some(EffortLevel::Low));
            assert!(composer.model_picker.trigger.is_focused(window));
            assert_eq!(composer.prompt_text(cx), "");
        })
        .unwrap();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    let effort = visual.debug_bounds("effort-max").unwrap();
    visual.simulate_click(effort.center(), Modifiers::default());
    visual.run_until_parked();
    let commit = visual.debug_bounds("model-confirm").unwrap();
    visual.simulate_click(commit.center(), Modifiers::default());
    visual.run_until_parked();
    window
        .update(cx, |composer, window, _| {
            assert_eq!(composer.effort, Some(EffortLevel::Max));
            assert!(composer.model_picker.trigger.is_focused(window));
        })
        .unwrap();
}

#[gpui_kit::test]
fn model_search_preserves_the_choice_until_keyboard_confirmation(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(720.), px(540.)), PromptComposer::new);
    let initial = model("everyday-1", EffortLevel::Low);
    let small = ModelDescriptor {
        display_name: "Café Small".into(),
        ..model("lookup-10", EffortLevel::Low)
    };
    let large = ModelDescriptor {
        display_name: "Café Large".into(),
        ..model("lookup-20", EffortLevel::High)
    };
    window
        .update(cx, |composer, window, cx| {
            composer.set_models(vec![initial.clone(), small, large], cx);
            composer.select_model(initial, cx);
            composer.insert_prompt("Keep working on this draft", window, cx);
            composer.focus_model_selector(window, cx);
        })
        .unwrap();

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-model-search").is_some());
    window
        .update(&mut visual, |composer, window, cx| {
            assert!(
                composer
                    .model_picker
                    .search
                    .focus_handle(cx)
                    .is_focused(window)
            );
        })
        .unwrap();

    visual.simulate_input("  CAFÉ  ");
    visual.run_until_parked();
    assert!(visual.debug_bounds("model-openai-lookup-10").is_some());
    assert!(visual.debug_bounds("model-openai-lookup-20").is_some());
    assert!(visual.debug_bounds("model-openai-everyday-1").is_none());
    visual.simulate_keystrokes("down");
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, _| {
            assert_eq!(composer.model.as_ref().unwrap().id.0, "everyday-1");
        })
        .unwrap();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, _| {
            assert_eq!(composer.model.as_ref().unwrap().id.0, "everyday-1");
        })
        .unwrap();
    visual.simulate_keystrokes("ctrl-enter");
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.model.as_ref().unwrap().id.0, "lookup-20");
            assert_eq!(composer.effort, Some(EffortLevel::High));
            assert_eq!(composer.prompt_text(cx), "Keep working on this draft");
        })
        .unwrap();

    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("unknown model");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-model-picker-empty").is_some());
    assert!(visual.debug_bounds("model-openai-lookup-20").is_none());
    assert!(visual.debug_bounds("prompt-model-details").is_some());

    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-model-picker-surface").is_none());
    window
        .update(&mut visual, |composer, window, cx| {
            assert_eq!(composer.model.as_ref().unwrap().id.0, "lookup-20");
            assert_eq!(composer.prompt_text(cx), "Keep working on this draft");
            assert!(composer.model_picker.trigger.is_focused(window));
        })
        .unwrap();

    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("model-automatic").is_some());
    visual.simulate_input("LOOKUP-10");
    visual.run_until_parked();
    assert!(visual.debug_bounds("model-openai-lookup-10").is_some());
    assert!(visual.debug_bounds("model-openai-lookup-20").is_none());
    visual.simulate_keystrokes("enter ctrl-enter");
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, _| {
            assert_eq!(composer.model.as_ref().unwrap().id.0, "lookup-10");
        })
        .unwrap();
}

#[gpui_kit::test]
fn picker_can_replace_an_unavailable_saved_effort_with_a_catalog_choice(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let mut composer = None;
    let window = cx.open_window(size(px(360.), px(460.)), |window, cx| {
        let view = cx.new(|cx| {
            let mut composer = PromptComposer::new(window, cx);
            let live = ModelDescriptor {
                supported_efforts: vec![EffortLevel::Low, EffortLevel::Medium],
                ..model("current", EffortLevel::Low)
            };
            let saved =
                GenerationConfig::new(live.provider.clone(), live.id.clone(), EffortLevel::High);
            composer.set_models(vec![live], cx);
            composer.set_configuration(&saved, cx);
            composer.focus_model_selector(window, cx);
            composer
        });
        composer = Some(view.clone());
        Root::new(view, window, cx)
    });
    let composer = composer.unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
    visual.update(|window, cx| window.press("enter", cx));
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-effort-unavailable").is_some());
    assert!(visual.debug_bounds("effort-high").is_none());
    // The shortcut must respect the same disabled state as the button.
    visual.simulate_keystrokes("ctrl-enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-effort-unavailable").is_some());
    visual.update(|window, cx| {
        window.press("tab", cx);
        window.press("enter", cx);
        window.render_frame(cx);
        window.press("ctrl-enter", cx);
    });
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-model-picker-surface").is_none());
    visual.update(|window, cx| {
        let composer = composer.read(cx);
        assert!(composer.active_effort_available());
        assert_eq!(composer.effort, Some(EffortLevel::Low));
        assert!(composer.model_picker.trigger.is_focused(window));
    });

    visual.update(|window, cx| window.press("enter", cx));
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-model-picker-surface").is_some());
    visual.update(|window, cx| window.press("shift-tab", cx));
    visual.run_until_parked();
    visual.update(gpui_kit::test::TestWindowExt::render_frame);
    assert!(visual.debug_bounds("prompt-model-picker-surface").is_none());
}
