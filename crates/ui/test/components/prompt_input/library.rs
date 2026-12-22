use gpui_kit::{
    Focusable as _, Modifiers, VisualTestContext,
    component::input::{Redo, Undo},
};
use magenta_core::MessageId;

use super::*;

#[gpui_kit::test]
fn insertion_replaces_a_unicode_selection_and_keeps_other_draft_state(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    let prefix = "é → ";
    let selected = "🪷 café";
    let suffix = " → 終";
    let template = "  世界\n🦋  ";
    let draft = format!("{prefix}{selected}{suffix}");
    let inserted = format!("{prefix}{template}{suffix}");
    let project = std::env::temp_dir();
    let image = std::path::PathBuf::from("reference.png");

    window
        .update(cx, |composer, window, cx| {
            composer.set_agent_capability(AgentCapability::Commands, cx);
            composer.set_command_catalog(command_catalog(), cx);
            composer.set_workspace(Some(project.clone()), cx);
            composer.set_models(vec![model("model", EffortLevel::Medium)], cx);
            composer
                .attachments
                .push(super::super::state::ReferenceImage::new(image.clone()));
            composer.select_command_by_id("review", window, cx);
            composer.input.update(cx, |input, cx| {
                input.set_value(draft.as_str(), window, cx);
                input.set_selected_range_with_direction(
                    prefix.len()..prefix.len() + selected.len(),
                    true,
                    cx,
                );
            });
            composer.prepare_model_retry(MessageId(17), window, cx);
            assert_eq!(
                composer.prompt_selection(cx),
                prefix.len()..prefix.len() + selected.len()
            );
            composer.insert_prompt(template, window, cx);
            assert!(composer.prompt_selection(cx).is_empty());
            assert!(!composer.is_model_retry());
            assert_eq!(composer.prompt_text(cx), inserted);
            let input = composer.input.read(cx);
            assert_eq!(input.cursor(), prefix.len() + template.len());
            assert!(input.focus_handle(cx).is_focused(window));

            let request = composer.request(cx).unwrap();
            assert_eq!(request.workspace_root.as_ref(), Some(&project));
            assert_eq!(request.attachments, [image]);
            assert_eq!(request.command_id, Some(CommandId::new("review")));
        })
        .unwrap();

    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    visual.dispatch_action(Undo);
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.prompt_text(cx), draft);
            let input = composer.input.read(cx);
            assert_eq!(input.selected_value().as_ref(), selected);
            assert!(input.is_selection_reversed());
        })
        .unwrap();
    visual.dispatch_action(Redo);
    window
        .update(&mut visual, |composer, window, cx| {
            assert_eq!(composer.prompt_text(cx), inserted);
            composer.insert_prompt("💫", window, cx);
            assert_eq!(
                composer.prompt_text(cx),
                format!("{prefix}{template}💫{suffix}")
            );
        })
        .unwrap();
    visual.dispatch_action(Undo);
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.prompt_text(cx), inserted);
        })
        .unwrap();
}

#[gpui_kit::test]
fn slash_prefixed_templates_stay_literal_and_unsent(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    let submissions = Rc::new(RefCell::new(Vec::new()));
    let observed = Rc::clone(&submissions);
    let template = "/review\n日本語";
    let _subscription = window
        .update(cx, |composer, window, cx| {
            composer.set_agent_capability(AgentCapability::Commands, cx);
            composer.set_command_catalog(command_catalog(), cx);
            composer.set_workspace(Some(std::env::temp_dir()), cx);
            composer.set_models(vec![model("model", EffortLevel::Medium)], cx);
            let subscription = cx.subscribe(&cx.entity(), move |_, _, event, _| {
                if let PromptComposerEvent::Submit(request) = event {
                    observed.borrow_mut().push(request.clone());
                }
            });
            composer.insert_prompt(template, window, cx);
            subscription
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert!(submissions.borrow().is_empty());
    visual.dispatch_action(Undo);
    visual.dispatch_action(Redo);
    visual.run_until_parked();

    window
        .update(&mut visual, |composer, window, cx| {
            assert_eq!(composer.prompt_text(cx), template);
            assert!(!composer.command_palette_state.is_open());
            let restored = composer.snapshot_draft(cx);
            composer.clear_after_submit(window, cx);
            composer.restore_draft(restored, window, cx);
            let request = composer.request(cx).unwrap();
            assert!(request.command_id.is_none());
            assert_eq!(request.prompt.as_ref(), template);

            composer.restore_draft(super::super::Draft::from_prompt(template), window, cx);
            let request = composer.request(cx).unwrap();
            assert!(request.command_id.is_none());
            assert_eq!(request.prompt.as_ref(), template);
        })
        .unwrap();
    assert!(submissions.borrow().is_empty());

    #[cfg(target_os = "macos")]
    visual.simulate_keystrokes("cmd-a backspace");
    #[cfg(not(target_os = "macos"))]
    visual.simulate_keystrokes("ctrl-a backspace");
    visual.simulate_input("/");
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.prompt_text(cx), "/");
            assert!(composer.command_palette_state.is_open());
        })
        .unwrap();
}

#[gpui_kit::test]
fn prompt_library_trigger_opens_from_wide_and_narrow_composers(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    for (width, trigger) in [
        (720., "prompt-library-trigger"),
        (360., "prompt-open-library"),
    ] {
        let window = cx.open_window(
            size(gpui_kit::px(width), gpui_kit::px(420.)),
            PromptComposer::new,
        );
        let opens = Rc::new(RefCell::new(0));
        let observed = Rc::clone(&opens);
        let _subscription = window
            .update(cx, |_, _, cx| {
                cx.subscribe(&cx.entity(), move |_, _, event, _| {
                    if matches!(event, PromptComposerEvent::OpenPromptLibrary) {
                        *observed.borrow_mut() += 1;
                    }
                })
            })
            .unwrap();

        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        if trigger == "prompt-open-library" {
            let add = visual.debug_bounds("prompt-add-menu-trigger").unwrap();
            visual.simulate_click(add.center(), Modifiers::default());
            visual.run_until_parked();
        }
        let button = visual.debug_bounds(trigger).unwrap();
        visual.simulate_click(button.center(), Modifiers::default());
        visual.run_until_parked();
        assert_eq!(*opens.borrow(), 1);
    }
}
