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
            "Active now · OpenAI · ChatGPT. Restart Magenta to use Anthropic · Cloud."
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
