use super::*;
use gpui_kit::AppContext;

#[test]
#[ignore = "Exports Appearance settings through the native offscreen renderer"]
fn export_appearance_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark-appearance", (900., 650.)),
        (AppearanceMode::Light, "light-appearance", (900., 650.)),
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
    let mut visual = gpui_kit::VisualTestContext::from_window(handle.into(), cx);
    visual.simulate_resize(size(px(640.), px(480.)));
    visual.run_until_parked();

    let system = visual.debug_bounds("settings-theme-system").unwrap();
    let light = visual.debug_bounds("settings-theme-light").unwrap();
    let dark = visual.debug_bounds("settings-theme-dark").unwrap();
    assert!(system.left() >= px(220.) && dark.right() <= px(640.));
    assert!(system.right() < light.left() && light.right() < dark.left());

    visual.simulate_click(system.center(), gpui_kit::Modifiers::default());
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
