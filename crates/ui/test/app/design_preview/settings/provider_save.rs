use super::*;

// A disk write can finish even if the caller drops its task. Pause
// after committing the provider, before reporting success to Settings.
struct CommittedProviderSave {
    ports: Arc<TestPorts>,
    resume: Mutex<Option<futures_channel::oneshot::Receiver<()>>>,
}

impl SettingsStore for CommittedProviderSave {
    fn load(&self) -> SettingsFuture<AppSettings> {
        SettingsStore::load(&*self.ports)
    }

    fn save(&self, settings: AppSettings) -> SettingsFuture<()> {
        let resume = self.resume.lock().take();
        let ports = self.ports.clone();
        Box::pin(async move {
            SettingsStore::save(&*ports, settings).await?;
            if let Some(resume) = resume {
                resume.await.unwrap();
            }
            Ok(())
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
fn setup_provider_commit_survives_a_later_failed_appearance_edit(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let (resume, wait) = futures_channel::oneshot::channel();
    let store = Arc::new(CommittedProviderSave {
        ports: ports.clone(),
        resume: Mutex::new(Some(wait)),
    });
    cx.update(|cx| view.update(cx, |main, _| main.settings_store = store));
    let handle = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    select_anthropic(&mut visual);
    assert_eq!(
        ports.settings.lock().chat_backend,
        magenta_core::ChatBackend::Anthropic
    );
    ports.fail_settings_save.store(true, Ordering::SeqCst);
    let appearance = visual.update(|window, cx| {
        window.render_frame(cx);
        let caret = window.find_by_label("Toggle Appearance submenu").bounds();
        point(px(80.), caret.center().y)
    });
    visual.simulate_click(appearance, Modifiers::default());
    visual.run_until_parked();
    let light = visual.debug_bounds("settings-theme-light").unwrap();
    visual.simulate_click(light.center(), Modifiers::default());
    visual.run_until_parked();
    apply_appearance(&mut visual);
    assert_eq!(
        cx.update(|cx| crate::settings::current(cx).appearance),
        AppearanceMode::Light
    );
    resume.send(()).unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("settings-save-error").is_some());
    show_providers(&mut visual);
    assert!(visual.debug_bounds("provider-status").is_some());
    view.read_with(cx, |main, cx| {
        let page = main.settings_view.as_ref().unwrap().read(cx);
        assert_eq!(
            page.provider_status(cx),
            "Active now · OpenAI · ChatGPT. Saved for restart · Anthropic · Cloud."
        );
    });
    assert!(visual.debug_bounds("settings-save-error").is_some());
    ports.fail_settings_save.store(false, Ordering::SeqCst);
    let retry = visual.debug_bounds("settings-retry-save").unwrap();
    visual.simulate_click(retry.center(), Modifiers::default());
    visual.run_until_parked();
    assert!(visual.debug_bounds("settings-save-error").is_none());
    assert_eq!(ports.settings.lock().appearance, AppearanceMode::Light);
    let backend = ports.settings.lock().chat_backend;
    assert_eq!(backend, magenta_core::ChatBackend::Anthropic);
    cx.update(|cx| {
        assert_eq!(crate::settings::current(cx).chat_backend, backend);
        assert!(crate::settings::provider_restart_pending(cx));
    });
}

#[gpui_kit::test]
fn setup_independent_recovery_when_both_provider_and_preferences_fail(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let (resume, wait) = futures_channel::oneshot::channel();
    let store = Arc::new(DelayedSetupSave {
        ports: ports.clone(),
        first_save: Mutex::new(Some(wait)),
    });
    cx.update(|cx| view.update(cx, |main, _| main.settings_store = store));
    let handle = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    select_anthropic(&mut visual);
    let page = view.read_with(cx, |main, _| main.settings_view.clone().unwrap());
    ports.fail_settings_save.store(true, Ordering::SeqCst);
    cx.update(|cx| page.update(cx, |page, cx| page.update_generation_settings(|_| {}, cx)));
    resume.send(true).unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("settings-provider-error").is_some());
    assert!(visual.debug_bounds("settings-retry-save").is_some());

    ports.fail_settings_save.store(false, Ordering::SeqCst);
    let retry = visual.debug_bounds("settings-retry-save").unwrap();
    visual.simulate_click(retry.center(), Modifiers::default());
    visual.run_until_parked();
    assert!(visual.debug_bounds("settings-retry-save").is_none());
    assert!(visual.debug_bounds("settings-provider-error").is_some());
    assert!(page.read_with(cx, |page, _| {
        page.provider_error().unwrap().contains("Anthropic")
    }));
    assert_eq!(ports.settings.lock().chat_backend, ChatBackend::OpenAi);

    select_anthropic(&mut visual);
    assert!(visual.debug_bounds("settings-provider-error").is_none());
    assert_eq!(ports.settings.lock().chat_backend, ChatBackend::Anthropic);
}

#[gpui_kit::test]
fn setup_a_successful_setup_snapshot_clears_only_saved_preferences(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports
        .settings
        .lock()
        .onboarding
        .set_setup_acknowledged(true);
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let handle = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    ports.fail_settings_save.store(true, Ordering::SeqCst);
    visual.run_until_parked();
    let light = visual.debug_bounds("settings-theme-light").unwrap();
    visual.simulate_click(light.center(), Modifiers::default());
    visual.run_until_parked();
    apply_appearance(&mut visual);
    assert!(visual.debug_bounds("settings-retry-save").is_some());
    select_anthropic(&mut visual);
    assert!(visual.debug_bounds("settings-provider-error").is_some());
    assert!(visual.debug_bounds("settings-retry-save").is_some());
    ports.fail_settings_save.store(false, Ordering::SeqCst);
    cx.update_window(window.into(), |_, w, cx| {
        view.update(cx, |main, cx| main.show_setup_on_new_chat(w, cx));
    })
    .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("settings-retry-save").is_none());
    assert!(visual.debug_bounds("settings-provider-error").is_some());
    assert_eq!(ports.settings.lock().appearance, AppearanceMode::Light);
    assert_eq!(ports.settings.lock().chat_backend, ChatBackend::OpenAi);
}

#[gpui_kit::test]
fn setup_unsaved_preferences_survive_an_unrelated_file_error_and_copying_diagnostics(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let handle = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    ports.fail_settings_save.store(true, Ordering::SeqCst);
    visual.simulate_resize(size(px(640.), px(480.)));
    visual.run_until_parked();
    let light = visual.debug_bounds("settings-theme-light").unwrap();
    visual.simulate_click(light.center(), Modifiers::default());
    visual.run_until_parked();
    apply_appearance(&mut visual);
    for (query, id) in [
        ("settings file", "settings-open-file"),
        ("diagnostic summary", "settings-copy-diagnostics"),
    ] {
        visual.update(|w, cx| {
            for _ in 0..24 {
                w.press("tab", cx);
                if w.within("settings-sidebar")
                    .try_find("input-state")
                    .is_some_and(|i| i.focused() == Some(true))
                {
                    return;
                }
            }
            panic!("keyboard entry into Settings search");
        });
        visual.simulate_keystrokes(if cfg!(target_os = "macos") {
            "cmd-a"
        } else {
            "ctrl-a"
        });
        visual.simulate_input(query);
        visual.run_until_parked();
        visual.update(|w, cx| activate(w, id, cx));
        visual.run_until_parked();
        assert!(visual.debug_bounds("settings-retry-save").is_some());
        assert!(visual.debug_bounds("settings-save-error").is_some());
        assert_eq!(
            visual.debug_bounds("settings-file-error").is_some(),
            id == "settings-open-file",
        );
    }
    assert!(visual.debug_bounds("settings-notice").is_some());
    assert!(
        cx.read_from_clipboard()
            .and_then(|c| c.text())
            .is_some_and(|text| text.contains("Bubblewrap"))
    );
    ports.fail_settings_save.store(false, Ordering::SeqCst);
    visual.update(|w, cx| activate(w, "settings-retry-save", cx));
    visual.run_until_parked();
    assert!(visual.debug_bounds("settings-save-error").is_none());
    assert_eq!(ports.settings.lock().appearance, AppearanceMode::Light);
}

fn activate(w: &mut gpui_kit::Window, id: &'static str, cx: &mut gpui_kit::App) {
    for _ in 0..16 {
        w.press("tab", cx);
        if w.try_find(id)
            .is_some_and(|button| button.focused() == Some(true))
        {
            assert!(w.find(id).visible(), "{id} offscreen");
            w.press("enter", cx);
            return;
        }
    }
    panic!("Tab did not reach {id}");
}

#[test]
#[ignore = "Renders diagnostics beside a retained local save warning"]
fn export_settings_recovery_previews() {
    for (mode, theme) in [
        (AppearanceMode::Dark, "dark"),
        (AppearanceMode::Light, "light"),
    ] {
        let (mut cx, window, view) = preview(mode, (900., 650.), false);
        let ports = Arc::new(TestPorts::default());
        ports.fail_settings_save.store(true, Ordering::SeqCst);
        cx.update(|cx| view.update(cx, |main, _| main.settings_store = ports));
        let settings = open_appearance(&mut cx, window, &view);
        cx.update(|cx| {
            let page = view.read(cx).settings_view.clone().unwrap();
            page.update(cx, |page, cx| page.update_generation_settings(|_| {}, cx));
        });
        cx.run_until_parked();
        cx.update_window(settings.into(), |_, w, cx| {
            w.resize(size(px(640.), px(480.)));
            w.bounds_changed(cx);
            w.render_frame(cx);
        })
        .unwrap();
        for (query, id, capture) in [
            ("settings file", "settings-open-file", "file-error"),
            (
                "diagnostic summary",
                "settings-copy-diagnostics",
                "diagnostics-copied",
            ),
        ] {
            cx.update_window(settings.into(), |_, w, cx| {
                let p = point(px(90.), px(23.));
                w.pointer_move(p, None, cx);
                w.pointer_down(p, gpui_kit::MouseButton::Left, cx);
                w.pointer_up(p, gpui_kit::MouseButton::Left, cx);
                w.press(
                    if cfg!(target_os = "macos") {
                        "cmd-a"
                    } else {
                        "ctrl-a"
                    },
                    cx,
                );
                let mut key = gpui_kit::Keystroke::parse("d").unwrap();
                key.key_char = Some(query.into());
                w.dispatch_keystroke(key, cx);
            })
            .unwrap();
            cx.run_until_parked();
            if id == "settings-copy-diagnostics" {
                save(&mut cx, settings, &format!("{theme}-diagnostics-unsaved"));
            }
            cx.update_window(settings.into(), |_, w, cx| activate(w, id, cx))
                .unwrap();
            save(&mut cx, settings, &format!("{theme}-{capture}"));
        }
    }
}

#[gpui_kit::test]
fn setup_provider_selection_accepts_tab_and_enter(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = super::super::setup(cx, ports.clone());
    cx.update(crate::theme::init);
    cx.run_until_parked();
    let handle = open_appearance(cx, window, &view);
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.simulate_resize(size(px(640.), px(480.)));
    visual.run_until_parked();
    show_providers(&mut visual);
    visual.update(|w, cx| activate(w, "settings-provider-anthropic", cx));
    visual.run_until_parked();
    assert_eq!(ports.settings.lock().chat_backend, ChatBackend::Anthropic);
}
