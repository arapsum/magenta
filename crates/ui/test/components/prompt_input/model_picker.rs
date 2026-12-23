use super::*;
use gpui_kit::{Focusable as _, Modifiers, ScrollDelta, ScrollEvent, point, px};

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
        position: point(list.center().x, list.top() + px(100.)),
        delta: ScrollDelta::Pixels(point(px(0.), px(-1600.))),
        ..Default::default()
    });
    visual.run_until_parked();
    let after = visual.debug_bounds(latest).unwrap();
    assert!(after.top() < before.top());
    assert!(after.center().y >= surface.top() && after.center().y <= surface.bottom());
    visual.simulate_click(after.center(), Modifiers::default());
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
fn compact_picker_keeps_effort_selection_inside_the_window(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(374.), px(480.)), PromptComposer::new);
    window
        .update(cx, |composer, _, cx| {
            composer.set_agent_capability(AgentCapability::Files, cx);
            let model = ModelDescriptor {
                supported_efforts: vec![EffortLevel::Low, EffortLevel::High],
                ..model("a-long-model-name-that-needs-truncation", EffortLevel::Low)
            };
            composer.set_models(vec![model.clone()], cx);
            composer.select_model(model, cx);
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
    let effort = visual.debug_bounds("effort-high").unwrap();
    assert!(picker.left() >= px(0.) && picker.right() <= px(374.));
    assert!(effort.right() < picker.right() && effort.bottom() < picker.bottom());
    visual.simulate_click(effort.center(), Modifiers::default());
    visual.run_until_parked();
    window
        .update(cx, |composer, _, _| {
            assert_eq!(composer.effort, Some(EffortLevel::High));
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
            composer.model_picker.trigger.focus(window, cx);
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
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.model.as_ref().unwrap().id.0, "lookup-20");
            assert_eq!(composer.effort, Some(EffortLevel::High));
            assert_eq!(composer.prompt_text(cx), "Keep working on this draft");
        })
        .unwrap();

    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("unknown model");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-model-picker-empty").is_some());
    assert!(visual.debug_bounds("model-openai-lookup-20").is_none());

    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-model-picker-surface").is_none());
    window
        .update(&mut visual, |composer, window, _| {
            assert_eq!(composer.model.as_ref().unwrap().id.0, "lookup-20");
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
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, _| {
            assert_eq!(composer.model.as_ref().unwrap().id.0, "lookup-10");
        })
        .unwrap();
}
