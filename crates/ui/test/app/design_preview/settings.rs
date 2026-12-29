mod model_defaults;
mod provider_save;

use super::*;
use gpui_kit::{
    AppContext, Modifiers, VisualTestContext, point,
    test::{TestEventExt as _, TestQueryExt as _},
};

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

fn apply_appearance(visual: &mut VisualTestContext) {
    let bounds = visual
        .debug_bounds("studio-save")
        .expect("a pending change has a save action");
    visual.simulate_click(bounds.center(), Modifiers::default());
    visual.run_until_parked();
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

fn open_setup_settings(
    cx: &mut impl AppContext,
    main_window: WindowHandle<Root>,
    view: &Entity<MainView>,
) -> WindowHandle<Root> {
    cx.update_window(main_window.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            main.open_setup(window, cx);
            main.settings_window.expect("open Setup & readiness")
        })
    })
    .unwrap()
}

#[gpui_kit::test]
fn setup_settings_accept_tab_without_a_pointer_click(cx: &mut TestAppContext) {
    let (main_window, view) = super::super::setup(cx, Arc::new(TestPorts::default()));
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let handle = open_setup_settings(cx, main_window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();
    let origin = visual.update(|window, cx| window.focused(cx).unwrap());
    visual.simulate_keystrokes("tab");
    let first = visual.update(|window, cx| window.focused(cx).unwrap());
    assert_ne!(origin, first);
    visual.simulate_keystrokes("tab");
    visual.update(|window, _| assert!(!first.is_focused(window)));
    visual.simulate_keystrokes("shift-tab");
    visual.update(|window, _| assert!(first.is_focused(window)));
}

#[gpui_kit::test]
fn failed_setup_reset_can_be_retried_from_settings(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (main_window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let handle = open_setup_settings(cx, main_window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.simulate_resize(size(px(720.), px(1100.)));
    visual.run_until_parked();

    for fail in [true, false] {
        ports.fail_settings_save.store(fail, Ordering::SeqCst);
        visual.update(|window, cx| {
            window.render_frame(cx);
            window.click("setup-settings-show-again", cx);
        });
        visual.run_until_parked();
        assert_eq!(visual.debug_bounds("setup-guidance-error").is_some(), fail);
        view.read_with(cx, |main, cx| {
            let setup = main.setup_readiness(cx);
            assert_eq!(setup.acknowledged, fail);
            assert_eq!(setup.error.is_some(), fail);
            assert!(!setup.saving);
        });
    }
    assert_eq!(ports.saved_settings.lock().len(), 1);
}

struct DelayedSetupSave {
    ports: Arc<TestPorts>,
    first_save: Mutex<Option<futures_channel::oneshot::Receiver<bool>>>,
}

impl SettingsStore for DelayedSetupSave {
    fn load(&self) -> SettingsFuture<AppSettings> {
        SettingsStore::load(&*self.ports)
    }

    fn save(&self, settings: AppSettings) -> SettingsFuture<()> {
        let wait = self.first_save.lock().take();
        let ports = self.ports.clone();
        Box::pin(async move {
            if let Some(wait) = wait
                && wait.await.unwrap()
            {
                return Err(SettingsError::new(std::io::Error::other(
                    "delayed write failed",
                )));
            }
            SettingsStore::save(&*ports, settings).await
        })
    }

    fn reset(&self) -> SettingsFuture<AppSettings> {
        SettingsStore::reset(&*self.ports)
    }

    fn path(&self) -> PathBuf {
        SettingsStore::path(&*self.ports)
    }
}

#[gpui_kit::test]
fn delayed_setup_save_keeps_a_newer_appearance(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();

    let (resume, wait) = futures_channel::oneshot::channel();
    let store = Arc::new(DelayedSetupSave {
        ports: ports.clone(),
        first_save: Mutex::new(Some(wait)),
    });
    cx.update_window(window.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            main.settings_store = store.clone();
            main.show_setup_on_new_chat(window, cx);
        });
    })
    .unwrap();
    cx.run_until_parked();
    assert!(store.first_save.lock().is_none());
    view.read_with(cx, |main, cx| assert!(main.setup_readiness(cx).saving));
    let updated = cx.update(|cx| {
        crate::settings::update(|settings| settings.appearance = AppearanceMode::Light, cx)
    });
    futures_util::FutureExt::now_or_never(store.save(updated))
        .unwrap()
        .unwrap();
    resume.send(false).unwrap();
    cx.run_until_parked();

    let current = cx.update(|cx| crate::settings::current(cx));
    assert_eq!(current.appearance, AppearanceMode::Light);
    assert!(!current.onboarding.is_setup_acknowledged());
    assert_eq!(current, *ports.settings.lock());
    view.read_with(cx, |main, cx| assert!(!main.setup_readiness(cx).saving));
}

#[gpui_kit::test]
fn setup_dismissal_keeps_live_theme(cx: &mut TestAppContext) {
    let (window, view) = super::super::setup(cx, Arc::new(TestPorts::default()));
    cx.update(crate::theme::init);
    cx.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        crate::theme::toggle(cx).unwrap();
        assert!(!gpui_kit::component::Theme::global(cx).is_dark());
        view.update(cx, |main, cx| main.acknowledge_setup(false, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        assert!(crate::settings::setup_acknowledged(cx));
        assert!(!gpui_kit::component::Theme::global(cx).is_dark());
    });
}

#[gpui_kit::test]
fn setup_holds_appearance_writes_until_the_preference_settles(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let store = Arc::new(DelayedSetupSave {
        ports: ports.clone(),
        first_save: Mutex::new(None),
    });
    cx.update(|cx| view.update(cx, |main, _| main.settings_store = store.clone()));
    let handle = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();

    for fail in [true, false] {
        let (resume, wait) = futures_channel::oneshot::channel();
        *store.first_save.lock() = Some(wait);
        cx.update_window(window.into(), |_, window, cx| {
            view.update(cx, |main, cx| main.show_setup_on_new_chat(window, cx));
        })
        .unwrap();
        cx.run_until_parked();
        assert!(store.first_save.lock().is_none());
        let before = ports.saved_settings.lock().len();
        for name in ["settings-theme-light", "settings-theme-dark"] {
            let center = visual.debug_bounds(name).unwrap().center();
            visual.simulate_click(center, Modifiers::default());
            visual.run_until_parked();
        }
        assert_eq!(ports.saved_settings.lock().len(), before);
        if fail {
            visual.simulate_keystrokes("home");
            visual.run_until_parked();
        }
        if fail {
            apply_appearance(&mut visual);
        } else {
            // Returning to the original theme leaves no pending write.
            assert!(visual.debug_bounds("studio-save").is_none());
        }
        resume.send(fail).unwrap();
        cx.run_until_parked();
        let current = cx.update(|cx| crate::settings::current(cx));
        assert_eq!(current.onboarding.is_setup_acknowledged(), fail);
        assert_eq!(
            current.appearance,
            if fail {
                AppearanceMode::System
            } else {
                AppearanceMode::Dark
            }
        );
        assert_eq!(current, *ports.settings.lock());
        if fail {
            let dark = visual.debug_bounds("settings-theme-dark").unwrap();
            visual.simulate_click(dark.center(), Modifiers::default());
            visual.run_until_parked();
            apply_appearance(&mut visual);
            visual.run_until_parked();
            assert_eq!(ports.settings.lock().appearance, AppearanceMode::Dark);
        }
    }
}

#[gpui_kit::test]
fn setup_reopening_settings_keeps_a_deferred_theme_on_failure(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let (resume, wait) = futures_channel::oneshot::channel();
    let store = Arc::new(DelayedSetupSave {
        ports: ports.clone(),
        first_save: Mutex::new(Some(wait)),
    });
    cx.update(|cx| view.update(cx, |main, _| main.settings_store = store.clone()));
    let handle = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();
    cx.update_window(window.into(), |_, window, cx| {
        view.update(cx, |main, cx| main.show_setup_on_new_chat(window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    let light = visual.debug_bounds("settings-theme-light").unwrap();
    visual.simulate_click(light.center(), Modifiers::default());
    visual.run_until_parked();
    apply_appearance(&mut visual);
    assert_eq!(
        cx.update(|cx| crate::settings::current(cx).appearance),
        AppearanceMode::Light
    );
    visual.update(|window, _| window.remove_window());
    cx.run_until_parked();
    let reopened = open_appearance(cx, window, &view);
    cx.run_until_parked();
    assert_ne!(handle.window_id(), reopened.window_id());
    resume.send(true).unwrap();
    cx.run_until_parked();
    let saved = ports.settings.lock();
    assert!(saved.onboarding.is_setup_acknowledged());
    assert_eq!(saved.appearance, AppearanceMode::Light);
}

#[gpui_kit::test]
fn setup_provider_change_keeps_live_theme(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    cx.update(|cx| crate::theme::toggle(cx).unwrap());
    let handle = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    select_anthropic(&mut visual);
    assert_eq!(
        ports.settings.lock().chat_backend,
        magenta_core::ChatBackend::Anthropic
    );
    cx.update(|cx| {
        assert_eq!(
            crate::settings::active_backend(cx),
            magenta_core::ChatBackend::OpenAi
        );
        assert!(!gpui_kit::component::Theme::global(cx).is_dark());
    });
}

fn show_providers(visual: &mut VisualTestContext) {
    visual.run_until_parked();
    let providers = visual.update(|window, cx| {
        window.render_frame(cx);
        let caret = window.find_by_label("Toggle Providers submenu").bounds();
        point(px(80.), caret.center().y)
    });
    visual.simulate_click(providers, Modifiers::default());
    visual.run_until_parked();
}

fn select_anthropic(visual: &mut VisualTestContext) {
    show_providers(visual);
    let button = visual.debug_bounds("settings-provider-anthropic").unwrap();
    visual.simulate_click(button.center(), Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn setup_provider_failure_survives_reopening_settings(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let (resume, wait) = futures_channel::oneshot::channel();
    let store = Arc::new(DelayedSetupSave {
        ports: ports.clone(),
        first_save: Mutex::new(Some(wait)),
    });
    cx.update(|cx| view.update(cx, |main, _| main.settings_store = store.clone()));
    let handle = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    select_anthropic(&mut visual);
    assert!(store.first_save.lock().is_none());
    visual.update(|window, _| window.remove_window());
    cx.run_until_parked();
    let reopened = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(reopened.into(), cx);
    visual.run_until_parked();
    resume.send(true).unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("settings-provider-error").is_some());
    assert_eq!(
        ports.settings.lock().chat_backend,
        magenta_core::ChatBackend::OpenAi
    );
    assert!(!cx.update(|cx| crate::settings::provider_restart_pending(cx)));
    assert!(visual.debug_bounds("settings-retry-save").is_none());
    select_anthropic(&mut visual);
    assert!(visual.debug_bounds("settings-provider-error").is_none());
    assert_eq!(
        ports.settings.lock().chat_backend,
        magenta_core::ChatBackend::Anthropic
    );
    assert!(cx.update(|cx| crate::settings::provider_restart_pending(cx)));
}

#[gpui_kit::test]
fn setup_waits_for_an_earlier_settings_write(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let (resume, wait) = futures_channel::oneshot::channel();
    let store = Arc::new(DelayedSetupSave {
        ports: ports.clone(),
        first_save: Mutex::new(Some(wait)),
    });
    cx.update(|cx| view.update(cx, |main, _| main.settings_store = store.clone()));
    let handle = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();
    let light = visual.debug_bounds("settings-theme-light").unwrap();
    visual.simulate_click(light.center(), Modifiers::default());
    visual.run_until_parked();
    apply_appearance(&mut visual);
    assert!(store.first_save.lock().is_none());

    cx.update_window(window.into(), |_, window, cx| {
        view.update(cx, |main, cx| main.acknowledge_setup(false, window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    view.read_with(cx, |main, cx| assert!(main.setup_readiness(cx).saving));
    resume.send(false).unwrap();
    cx.run_until_parked();
    let current = cx.update(|cx| crate::settings::current(cx));
    assert!(current.onboarding.is_setup_acknowledged());
    assert_eq!(current.appearance, AppearanceMode::Light);
    assert_eq!(current, *ports.settings.lock());
}

#[gpui_kit::test]
fn setup_folder_follows_active_composer_availability(cx: &mut TestAppContext) {
    let (window, view) = super::super::setup(cx, Arc::new(TestPorts::default()));
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let composer = view.read_with(cx, |main, _| main.tab.composer.clone());
    cx.update(|cx| {
        composer.update(cx, |composer, cx| {
            composer.set_agent_capability(AgentCapability::Files, cx);
        });
    });
    let _settings = open_setup_settings(cx, window, &view);
    for busy in [false, true, false] {
        cx.update(|cx| composer.update(cx, |composer, cx| composer.set_generating(busy, cx)));
        cx.run_until_parked();
        view.read_with(cx, |main, cx| {
            let expected = if busy {
                crate::app::setup::ProjectPicker::Disabled
            } else {
                crate::app::setup::ProjectPicker::Available
            };
            assert_eq!(main.setup_readiness(cx).project_picker, expected);
            assert_eq!(
                main.settings_view
                    .as_ref()
                    .unwrap()
                    .read(cx)
                    .project_picker(),
                expected
            );
        });
    }
}

#[test]
#[ignore = "Exports compact project guidance and failed setup reset through the native renderer"]
fn export_setup_previews() {
    for (backend, provider) in [
        (ChatBackend::OpenAi, "openai"),
        (ChatBackend::Anthropic, "anthropic"),
        (ChatBackend::Ollama, "ollama"),
    ] {
        let (mut cx, window, view) = preview(AppearanceMode::Dark, (344., 910.), true);
        cx.update_window(window.into(), |_, window, cx| {
            crate::settings::set_active_backend(backend, cx);
            crate::settings::update(|settings| settings.chat_backend = backend, cx);
            view.update(cx, |main, cx| {
                if !backend.supports_projects() {
                    main.tab.composer.update(cx, |composer, cx| {
                        composer.set_agent_capability(AgentCapability::Unavailable, cx);
                    });
                }
                let mut account = main.account_state.connected().unwrap().clone();
                account.provider = ProviderId::new(provider);
                account.email =
                    Some("a.long.example.account.for.compact.windows@example.com".into());
                main.account_state = crate::app::AccountState::Connected(account);
                let mut fixture = model("example-model");
                fixture.provider = ProviderId::new(provider);
                if !backend.supports_projects() {
                    fixture.default_effort = EffortLevel::None;
                    fixture.supported_efforts = vec![EffortLevel::None];
                }
                main.set_model_catalog(vec![fixture], window, cx);
            });
        })
        .unwrap();
        save(&mut cx, window, &format!("dark-setup-{provider}"));
        if !backend.supports_projects() {
            let settings = open_setup_settings(&mut cx, window, &view);
            save(&mut cx, settings, &format!("dark-readiness-{provider}"));
        }
    }

    for (appearance, name, width) in [
        (AppearanceMode::Dark, "dark", 344.),
        (AppearanceMode::Light, "light", 360.),
    ] {
        settings_failure(appearance.clone(), name);
        let (mut cx, window, _) = preview(appearance.clone(), (width, 810.), true);
        save(&mut cx, window, &format!("{name}-setup-folder"));

        let (mut cx, window, view) = preview(appearance, (720., 960.), false);
        let ports = Arc::new(TestPorts::default());
        ports.fail_settings_save.store(true, Ordering::SeqCst);
        cx.update(|cx| view.update(cx, |main, _| main.settings_store = ports));
        let settings = open_setup_settings(&mut cx, window, &view);
        cx.update_window(settings.into(), |_, window, cx| {
            window.resize(size(px(640.), px(1100.)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.click("setup-settings-show-again", cx);
        })
        .unwrap();
        cx.run_until_parked();
        view.read_with(&cx, |main, cx| {
            assert!(main.setup_readiness(cx).error.is_some());
        });
        save(&mut cx, settings, &format!("{name}-setup-retry"));
        for (busy, state) in [(true, "busy"), (false, "idle")] {
            cx.update(|cx| {
                view.update(cx, |main, cx| {
                    main.tab
                        .composer
                        .update(cx, |composer, cx| composer.set_generating(busy, cx));
                });
            });
            save(&mut cx, settings, &format!("{name}-setup-{state}"));
        }
    }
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
    assert_eq!(
        view.read_with(cx, |main, cx| main
            .settings_view
            .as_ref()
            .unwrap()
            .read(cx)
            .preview_settings(cx)
            .appearance),
        AppearanceMode::System
    );
    visual.simulate_keystrokes("right");
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, cx| main
            .settings_view
            .as_ref()
            .unwrap()
            .read(cx)
            .preview_settings(cx)
            .appearance),
        AppearanceMode::Light
    );
    visual.simulate_keystrokes("left left");
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, cx| main
            .settings_view
            .as_ref()
            .unwrap()
            .read(cx)
            .preview_settings(cx)
            .appearance),
        AppearanceMode::Dark
    );
    visual.simulate_keystrokes("home");
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, cx| main
            .settings_view
            .as_ref()
            .unwrap()
            .read(cx)
            .preview_settings(cx)
            .appearance),
        AppearanceMode::System
    );

    assert_eq!(ports.settings.lock().appearance, AppearanceMode::Dark);
    apply_appearance(&mut visual);
    assert_eq!(ports.settings.lock().appearance, AppearanceMode::System);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("reset", cx);
        window.render_frame(cx);
        window.click("studio-save", cx);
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
    assert_eq!(ports.settings.lock().typography.ui_size, 16);
    let ui_after = sample_height(&mut visual, ui_sample);
    assert!(ui_after > ui_before);
    assert_eq!(sample_height(&mut visual, code_sample), code_before);

    change_font_size(&mut visual, "Monospace font size", "20");
    assert_eq!(ports.settings.lock().typography.monospace_size, 18);
    assert!(sample_height(&mut visual, code_sample) > code_before);
    assert_eq!(sample_height(&mut visual, ui_sample), ui_after);
    apply_appearance(&mut visual);
    assert_eq!(ports.settings.lock().typography.ui_size, 18);
    assert_eq!(ports.settings.lock().typography.monospace_size, 20);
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

fn settings_failure(appearance: AppearanceMode, name: &str) {
    let (mut cx, window, view) = preview(appearance, (900., 650.), false);
    let ports = Arc::new(TestPorts::default());
    ports.fail_settings_save.store(true, Ordering::SeqCst);
    cx.update(|cx| view.update(cx, |main, _| main.settings_store = ports));
    let settings = open_appearance(&mut cx, window, &view);
    // Exercise the shared write failure banner without depending on
    // which setting happens to be visible in the scroll viewport.
    cx.update(|cx| {
        let page = view.read(cx).settings_view.clone().unwrap();
        page.update(cx, |page, cx| page.update_generation_settings(|_| {}, cx));
    });
    cx.run_until_parked();
    for (label, w, h) in [("wide", 900., 650.), ("compact", 640., 480.)] {
        cx.update_window(settings.into(), |_, window, cx| {
            window.resize(size(px(w), px(h)));
            window.bounds_changed(cx);
            window.render_frame(cx);
        })
        .unwrap();
        save(
            &mut cx,
            settings,
            &format!("{name}-{label}-settings-failure"),
        );
    }

    cx.update_window(settings.into(), |_, window, cx| {
        crate::settings::set_preferred_backend(magenta_core::ChatBackend::Anthropic, cx);
        window.render_frame(cx);
        let caret = window.find_by_label("Toggle Providers submenu").bounds();
        let position = point(px(80.), caret.center().y);
        window.pointer_move(position, None, cx);
        window.pointer_down(position, gpui_kit::MouseButton::Left, cx);
        window.pointer_up(position, gpui_kit::MouseButton::Left, cx);
        window.find_by_label("Selected Anthropic · Cloud");
    })
    .unwrap();
    save(&mut cx, settings, &format!("{name}-provider-restart"));
    cx.update(|cx| {
        crate::settings::set_preferred_backend(ChatBackend::OpenAi, cx);
        let page = view.read(cx).settings_view.clone().unwrap();
        page.update(cx, |page, cx| {
            page.select_provider(ChatBackend::Anthropic, cx);
        });
    });
    cx.run_until_parked();
    save(&mut cx, settings, &format!("{name}-provider-failure"));
}
