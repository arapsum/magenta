use super::*;
use gpui_kit::{AppContext, Modifiers, VisualTestContext, point, test::TestQueryExt as _};

#[test]
#[ignore = "Exports Appearance settings through the native offscreen renderer"]
fn export_appearance_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark-appearance", (900., 760.)),
        (AppearanceMode::Light, "light-appearance", (900., 760.)),
        (AppearanceMode::System, "compact-appearance", (640., 480.)),
    ] {
        let (mut cx, main_window, view) = preview(appearance, viewport, false);
        let handle = open_appearance(&mut cx, main_window, &view);
        cx.update_window(handle.into(), |_, window, cx| {
            window.resize(size(px(viewport.0), px(viewport.1)));
            window.bounds_changed(cx);
        })
        .unwrap();
        save(&mut cx, handle, name);
    }
}

fn open_appearance(
    cx: &mut impl AppContext,
    main_window: WindowHandle<Root>,
    view: &Entity<MainView>,
) -> WindowHandle<Root> {
    cx.update_window(main_window.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            main.open_settings(window, cx);
            main.settings_window.expect("open the Appearance window")
        })
    })
    .unwrap()
}

#[gpui_kit::test]
fn appearance_cards_select_and_reset_with_pointer_and_keyboard(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (main_window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let handle = open_appearance(cx, main_window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.simulate_resize(size(px(640.), px(480.)));
    visual.run_until_parked();

    let system = visual.debug_bounds("settings-theme-system").unwrap();
    let light = visual.debug_bounds("settings-theme-light").unwrap();
    let dark = visual.debug_bounds("settings-theme-dark").unwrap();
    assert!(system.left() >= px(220.) && dark.right() <= px(640.));
    assert!(system.right() < light.left() && light.right() < dark.left());

    visual.simulate_click(system.center(), Modifiers::default());
    visual.run_until_parked();
    assert_eq!(ports.settings.lock().appearance, AppearanceMode::System);
    visual.simulate_keystrokes("right");
    visual.run_until_parked();
    assert_eq!(ports.settings.lock().appearance, AppearanceMode::Light);
    visual.simulate_keystrokes("left left");
    visual.run_until_parked();
    assert_eq!(ports.settings.lock().appearance, AppearanceMode::Dark);
    visual.simulate_keystrokes("home");
    visual.run_until_parked();
    assert_eq!(ports.settings.lock().appearance, AppearanceMode::System);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("reset", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(ports.settings.lock().appearance, AppearanceMode::Dark);
    cx.update(|cx| {
        assert_eq!(
            crate::settings::current(cx).appearance,
            AppearanceMode::Dark
        );
        assert!(gpui_kit::component::Theme::global(cx).is_dark());
    });
}

#[gpui_kit::test]
fn appearance_font_sizes_update_each_sample_while_settings_is_open(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (main_window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let handle = open_appearance(cx, main_window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.simulate_click(point(px(80.), px(25.)), Modifiers::default());
    visual.simulate_input("font size");
    visual.run_until_parked();

    let sample_height = |visual: &mut VisualTestContext, selector| {
        visual.debug_bounds(selector).unwrap().size.height
    };
    let ui_sample = "settings-ui-font-sample";
    let code_sample = "settings-monospace-font-sample";
    let ui_before = sample_height(&mut visual, ui_sample);
    let code_before = sample_height(&mut visual, code_sample);

    change_font_size(&mut visual, "UI font size", "18");
    assert_eq!(ports.settings.lock().typography.ui_size, 18);
    let ui_after = sample_height(&mut visual, ui_sample);
    assert!(ui_after > ui_before);
    assert_eq!(sample_height(&mut visual, code_sample), code_before);

    change_font_size(&mut visual, "Monospace font size", "20");
    assert_eq!(ports.settings.lock().typography.monospace_size, 20);
    assert!(sample_height(&mut visual, code_sample) > code_before);
    assert_eq!(sample_height(&mut visual, ui_sample), ui_after);
}

fn change_font_size(visual: &mut VisualTestContext, label: &str, size: &str) {
    let (position, select_all) = visual.update(|window, cx| {
        window.render_frame(cx);
        let field = window.find_by_label(label);
        assert!(field.visible(), "{label} should be visible while editing");
        (
            field.bounds().center(),
            if cx.platform_info().is_mac() {
                "cmd-a"
            } else {
                "ctrl-a"
            },
        )
    });
    visual.simulate_click(position, Modifiers::default());
    visual.simulate_keystrokes(select_all);
    visual.simulate_input(size);
    visual.run_until_parked();
}
