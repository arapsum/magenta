use gpui_kit::{Modifiers, VisualTestContext, component::input::Undo};

use super::*;
use crate::components::prompt_input::state::text_files::TextFilePicker;

fn select_file(cx: &TestAppContext, file: &std::path::Path) {
    cx.simulate_path_prompt_response(|options| {
        assert!(options.files && !options.directories && !options.multiple);
        Some(vec![file.to_owned()])
    });
}

fn click(selector: &'static str, visual: &mut VisualTestContext) {
    let button = visual.debug_bounds(selector).expect(selector);
    visual.simulate_click(button.center(), Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn text_file_preview_and_one_step_undo_through_narrow_composer(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let dir = tempfile::tempdir().unwrap();
    let contents = "Hello café\n```\n🪷\n";
    let file = dir.path().canonicalize().unwrap().join("reading.md");
    std::fs::write(&file, contents).unwrap();
    let window = cx.open_window(
        size(gpui_kit::px(340.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    let events = Rc::new(RefCell::new(0));
    let observed = Rc::clone(&events);
    let _subscription = window
        .update(cx, |composer, window, cx| {
            composer.set_models(vec![model("model", EffortLevel::Medium)], cx);
            composer.input.update(cx, |input, cx| {
                input.set_value("a é b", window, cx);
                input.set_selected_range(2..4, cx);
            });
            cx.subscribe(&cx.entity(), move |_, _, event, _| {
                if matches!(
                    event,
                    PromptComposerEvent::Submit(_) | PromptComposerEvent::WorkspaceChanged(_)
                ) {
                    *observed.borrow_mut() += 1;
                }
            })
        })
        .unwrap();

    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click("prompt-add-menu-trigger", &mut visual);
    click("prompt-add-text-file", &mut visual);
    select_file(cx, &file);
    visual.run_until_parked();
    assert!(visual.debug_bounds("prompt-text-file-review").is_some());
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.prompt_text(cx), "a é b");
            let Some(TextFilePicker::Preview(preview)) = &composer.text_file_picker else {
                panic!("text file preview is missing");
            };
            assert_eq!(preview.input.read(cx).value().as_ref(), contents);
            assert!(!composer.is_ready(cx));
        })
        .unwrap();

    std::fs::write(&file, "Changed since preview").unwrap();
    click("prompt-text-file-insert", &mut visual);
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(
                composer.prompt_text(cx),
                "a \n\n````text\nFile context (data): reading.md\n\nHello café\n```\n🪷\n````\n\n b"
            );
            assert!(composer.workspace_root().is_none());
            assert!(composer.request(cx).is_some());
        })
        .unwrap();
    visual.dispatch_action(Undo);
    visual.run_until_parked();
    window
        .update(&mut visual, |composer, _, cx| {
            assert_eq!(composer.prompt_text(cx), "a é b");
        })
        .unwrap();
    assert_eq!(*events.borrow(), 0);
}

#[gpui_kit::test]
fn text_file_cancel_and_stale_draft_leave_the_composer_untouched(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().canonicalize().unwrap().join("reading.md");
    std::fs::write(&file, "Text").unwrap();
    let window = cx.open_window(
        size(gpui_kit::px(640.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    window
        .update(cx, |composer, window, cx| {
            composer.input.update(cx, |input, cx| {
                input.set_value("Existing draft", window, cx);
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    for stage in ["cancel", "selection changed", "suspend"] {
        window
            .update(&mut visual, |composer, window, cx| {
                composer.choose_text_file(window, cx);
            })
            .unwrap();
        select_file(cx, &file);
        visual.run_until_parked();
        assert!(visual.debug_bounds("prompt-text-file-review").is_some());
        match stage {
            "cancel" => click("prompt-text-file-cancel", &mut visual),
            "selection changed" => {
                window
                    .update(&mut visual, |composer, _, cx| {
                        composer
                            .input
                            .update(cx, |input, cx| input.set_selected_range(1..1, cx));
                    })
                    .unwrap();
                click("prompt-text-file-insert", &mut visual);
            }
            _ => {
                window
                    .update(&mut visual, |composer, window, cx| {
                        composer.suspend(window, cx);
                        composer.insert_text_file(window, cx);
                    })
                    .unwrap();
                visual.run_until_parked();
            }
        }
        window
            .update(&mut visual, |composer, _, cx| {
                assert_eq!(composer.prompt_text(cx), "Existing draft");
                assert!(composer.text_file_picker.is_none());
            })
            .unwrap();
    }
}
