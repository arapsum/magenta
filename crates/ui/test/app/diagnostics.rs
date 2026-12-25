use std::sync::Arc;

use gpui_kit::{Modifiers, TestAppContext, VisualTestContext, point, size};
use magenta_core::{
    AppSettings, ChatBackend, ProviderAccount, ProviderId, SettingsFuture, SettingsStore,
};

use super::*;
use crate::app::{
    AccountState,
    settings_window::SettingsDestination,
    setup::{ProjectPicker, SetupItem, SetupPrimaryAction},
};

struct FixtureStore(PathBuf);

impl SettingsStore for FixtureStore {
    fn load(&self) -> SettingsFuture<AppSettings> {
        Box::pin(async { Ok(AppSettings::default()) })
    }

    fn save(&self, _: AppSettings) -> SettingsFuture<()> {
        panic!("diagnostics must leave settings untouched")
    }

    fn reset(&self) -> SettingsFuture<AppSettings> {
        panic!("diagnostics must leave settings untouched")
    }

    fn path(&self) -> PathBuf {
        self.0.clone()
    }
}

fn fixture_readiness() -> SetupReadiness {
    let item = |state| SetupItem {
        title: "Test detail",
        detail: "private model ID, account and project /private/work".to_owned(),
        state,
    };
    SetupReadiness {
        acknowledged: true,
        chat_ready: true,
        primary_action: SetupPrimaryAction::Finish,
        account: item(SetupItemState::Ready),
        models: item(SetupItemState::Ready),
        workspace: item(SetupItemState::Ready),
        project_picker: ProjectPicker::Available,
        file_tools: item(SetupItemState::Ready),
        commands: item(SetupItemState::Unavailable),
        bubblewrap: item(SetupItemState::Ready),
        saving: false,
        error: None,
    }
}

#[test]
fn diagnostics_use_only_allowlisted_readiness_fields() {
    let setup = fixture_readiness();
    let overview = shareable_summary(ChatBackend::Ollama, &setup, "/private/display.sock");
    let expected: [&str; 9] = [
        &format!("Magenta {VERSION}"),
        &format!(
            "Platform  {} ({})",
            std::env::consts::OS,
            std::env::consts::ARCH
        ),
        "Display  Unavailable",
        "Provider  ollama",
        "Provider status  Ready",
        "Models  Ready",
        "File tools  Ready",
        "Commands  Unavailable",
        "Bubblewrap  Ready",
    ];
    assert_eq!(overview.lines().collect::<Vec<_>>(), expected);
    assert!(!overview.contains("private"));
}

#[test]
fn directory_actions_use_only_matching_existing_local_locations() {
    let local = tempfile::tempdir().unwrap();
    let config = local.path().join("settings.toml");
    std::fs::write(&config, "local test configuration").unwrap();
    assert!(Location::Settings.is_available(&config));
    assert!(!Location::Settings.is_available(local.path()));
    assert!(Location::Data.is_available(local.path()));
    assert!(!Location::Logs.is_available(&config));
    assert!(!Location::Logs.is_available(&local.path().join("missing")));
}

#[gpui_kit::test]
fn compact_settings_inspect_copy_and_report_without_sending_the_summary(cx: &TestAppContext) {
    let readiness = fixture_readiness();
    let expected = shareable_summary(ChatBackend::OpenAi, &readiness, "");
    let (handle, _) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::init_settings(cx);
        set_diagnostic_locations(
            PathBuf::from("/private/local-data"),
            Some(PathBuf::from("/private/logs")),
            cx,
        );
        SettingsWindow::open(
            Arc::new(FixtureStore("/private/settings.toml".into())),
            AccountState::Connected(ProviderAccount {
                provider: ProviderId::new("openai"),
                name: Some("Private account name".to_owned()),
                email: Some("private@example.test".to_owned()),
                plan: Some("Private plan".to_owned()),
            }),
            Vec::new(),
            true,
            readiness,
            SettingsDestination::Appearance,
            cx,
        )
        .unwrap()
    });
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.simulate_resize(size(px(640.), px(480.)));
    visual.run_until_parked();
    visual.simulate_click(point(px(90.), px(23.)), Modifiers::default());
    visual.simulate_input("diagnostic summary");
    visual.run_until_parked();
    let preview = visual
        .debug_bounds("settings-diagnostic-preview")
        .expect("the diagnostic preview should be visible at the minimum settings width");
    assert!(preview.left() >= px(220.) && preview.right() <= px(640.));
    assert!(cx.read_from_clipboard().is_none());

    let report = visual.debug_bounds("settings-report-problem").unwrap();
    visual.simulate_click(report.center(), Modifiers::default());
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://github.com/arapsum/magenta/issues/new/choose")
    );
    assert!(cx.read_from_clipboard().is_none());

    let copy = visual.debug_bounds("settings-copy-diagnostics").unwrap();
    visual.simulate_click(copy.center(), Modifiers::default());
    visual.run_until_parked();
    assert_eq!(cx.read_from_clipboard().unwrap().text().unwrap(), expected);
}
