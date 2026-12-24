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
