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

#[gpui_kit::test]
fn correcting_an_image_selection_does_not_replay_the_warning_on_return(cx: &mut TestAppContext) {
    let (window, view) = setup(cx, super::temporary::connected());
    cx.run_until_parked();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let bad = root.join("README.md");
    let good = root.join("../../assets/magenta-workbench-empty.png");
    let pick = |visual: &mut VisualTestContext, paths| {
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
    };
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
    pick(&mut visual, vec![bad.clone()]);
    assert_eq!(notice_count(&mut visual), 1);
    pick(&mut visual, vec![good.clone()]);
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
    pick(&mut visual, vec![bad, other]);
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
