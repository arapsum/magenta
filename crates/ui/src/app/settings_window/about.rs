use std::path::{Path, PathBuf};

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::Button,
    h_flex,
    scroll::ScrollableElement as _,
    setting::{SettingGroup, SettingItem, SettingPage},
    v_flex,
};
use gpui_kit::{
    App, ClipboardItem, Context, Entity, Global, InteractiveElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};

use super::{SettingsFeedback, SettingsWindow, settings_page_header_style};
use crate::app::setup::{SetupItemState, SetupReadiness};
use crate::components::tabbable_button;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const ALPHA_PLATFORM: &str = "Ubuntu 24.04 · Wayland and X11";
const ISSUE_FORMS: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/issues/new/choose");

struct DiagnosticLocations {
    data: PathBuf,
    logs: Option<PathBuf>,
}

impl Global for DiagnosticLocations {}

/// Provides the exact local directories selected by the desktop startup code.
pub fn set_diagnostic_locations(data: PathBuf, logs: Option<PathBuf>, cx: &mut App) {
    cx.set_global(DiagnosticLocations { data, logs });
}

impl SettingsWindow {
    pub(super) fn about_page(&self, view: &Entity<Self>, cx: &App) -> SettingPage {
        let locations = cx.try_global::<DiagnosticLocations>();
        SettingPage::new("About")
            .icon(Icon::new(IconName::Info))
            .description("Check your Magenta version, find local files, and report a problem.")
            .header_style(&settings_page_header_style())
            .resettable(false)
            .groups([
                application_group(),
                local_files_group(view, self.store.path(), locations),
                diagnostics_group(
                    view,
                    shareable_summary(
                        crate::settings::active_backend(cx),
                        &self.setup,
                        cx.compositor_name(),
                    ),
                ),
            ])
    }

    fn open_about_location(&mut self, path: PathBuf, kind: Location, cx: &mut Context<'_, Self>) {
        self.feedback = None;
        cx.notify();
        let existing = cx
            .background_executor()
            .spawn(async move { kind.is_available(&path).then_some(path) });
        cx.spawn(async move |view, cx| {
            let result = existing.await;
            _ = view.update(cx, |settings, cx| {
                if let Some(path) = result {
                    cx.open_with_system(&path);
                    settings.feedback = None;
                } else {
                    settings.feedback = Some(SettingsFeedback::Notice(format!(
                        "{} is unavailable.",
                        kind.label()
                    )));
                }
                cx.notify();
            });
        })
        .detach();
    }
}

fn application_group() -> SettingGroup {
    SettingGroup::new().title("Application").item(
        SettingItem::render(|_, _, cx| {
            v_flex()
                .id("settings-about-application")
                .debug_selector(|| "settings-about-application".into())
                .w_full()
                .min_w_0()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(16.))
                        .font_semibold()
                        .child(format!("Magenta {VERSION}")),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("Supported Alpha platform · {ALPHA_PLATFORM}")),
                )
        })
        .keywords(["version", "platform"]),
    )
}

fn local_files_group(
    view: &Entity<SettingsWindow>,
    config: PathBuf,
    locations: Option<&DiagnosticLocations>,
) -> SettingGroup {
    SettingGroup::new().title("Local files").items([
        location_setting(
            view,
            Location::Data,
            locations.map(|locations| locations.data.clone()),
        ),
        location_setting(view, Location::Settings, Some(config)),
        location_setting(
            view,
            Location::Logs,
            locations.and_then(|locations| locations.logs.clone()),
        ),
    ])
}

#[derive(Clone, Copy)]
enum Location {
    Data,
    Settings,
    Logs,
}

impl Location {
    const fn id(self) -> &'static str {
        match self {
            Self::Data => "about-open-data-folder",
            Self::Settings => "about-open-settings-file",
            Self::Logs => "about-open-log-folder",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Data => "Data folder",
            Self::Settings => "Settings file",
            Self::Logs => "Logs folder",
        }
    }

    const fn action(self) -> &'static str {
        match self {
            Self::Data => "Open data folder",
            Self::Settings => "Open settings file",
            Self::Logs => "Open logs folder",
        }
    }

    fn is_available(self, path: &Path) -> bool {
        match self {
            Self::Settings => path.is_file(),
            Self::Data | Self::Logs => path.is_dir(),
        }
    }
}

fn location_setting(
    view: &Entity<SettingsWindow>,
    kind: Location,
    path: Option<PathBuf>,
) -> SettingItem {
    let view = view.clone();
    let display = path.as_ref().map_or_else(
        || "Unavailable".to_owned(),
        |path| path.display().to_string(),
    );
    SettingItem::render(move |_, _, cx| {
        let path = path.clone();
        let enabled = path.is_some();
        let view = view.clone();
        v_flex()
            .w_full()
            .min_w_0()
            .items_start()
            .gap(px(6.))
            .child(div().text_size(px(13.)).font_medium().child(kind.label()))
            .child(
                div()
                    .id(kind.label())
                    .w_full()
                    .min_w_0()
                    .overflow_x_scrollbar()
                    .whitespace_nowrap()
                    .font_family(cx.theme().mono_font_family.clone())
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(display.clone()),
            )
            .child(tabbable_button(
                Button::new(kind.id())
                    .debug_selector(move || kind.id().into())
                    .outline()
                    .small()
                    .disabled(path.is_none())
                    .icon(IconName::ExternalLink)
                    .label(kind.action())
                    .on_click(move |_, _, cx| {
                        if let Some(path) = path.clone() {
                            view.update(cx, |settings, cx| {
                                settings.open_about_location(path, kind, cx);
                            });
                        }
                    }),
                enabled,
            ))
    })
    .keywords([kind.label(), kind.action()])
}

fn diagnostics_group(view: &Entity<SettingsWindow>, summary: String) -> SettingGroup {
    let view = view.clone();
    let hint = format!(
        "Review all {} lines before sharing. You choose what to paste into the public GitHub report.",
        summary.lines().count()
    );
    SettingGroup::new().title("Diagnostics").item(
        SettingItem::render(move |_, _, cx| {
            let copied = summary.clone();
            let view = view.clone();
            v_flex()
                .id("settings-about-diagnostics")
                .debug_selector(|| "settings-about-diagnostics".into())
                .w_full()
                .min_w_0()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(hint.clone()),
                )
                .child(
                    h_flex()
                        .w_full()
                        .flex_wrap()
                        .gap(px(8.))
                        .child(tabbable_button(
                            Button::new("settings-copy-diagnostics")
                                .debug_selector(|| "settings-copy-diagnostics".into())
                                .outline()
                                .small()
                                .icon(IconName::Copy)
                                .label("Copy diagnostics")
                                .on_click(move |_, _, cx| {
                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                        copied.clone(),
                                    ));
                                    view.update(cx, |settings, cx| {
                                        settings.feedback = Some(SettingsFeedback::Notice(
                                            "Copied diagnostic summary.".to_owned(),
                                        ));
                                        cx.notify();
                                    });
                                }),
                            true,
                        ))
                        .child(tabbable_button(
                            Button::new("settings-report-problem")
                                .debug_selector(|| "settings-report-problem".into())
                                .outline()
                                .small()
                                .icon(IconName::ExternalLink)
                                .label("Report a problem")
                                .on_click(|_, _, cx| cx.open_url(ISSUE_FORMS)),
                            true,
                        )),
                )
                .child(
                    div()
                        .id("settings-diagnostic-preview")
                        .debug_selector(|| "settings-diagnostic-preview".into())
                        .role(gpui_kit::Role::Group)
                        .aria_label(summary.clone())
                        .w_full()
                        .min_w_0()
                        .p(px(10.))
                        .rounded(px(7.))
                        .bg(cx.theme().secondary)
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .child(summary.clone()),
                )
        })
        .keywords(["diagnostic summary", "report a problem", "feedback"]),
    )
}

fn shareable_summary(
    backend: magenta_core::ChatBackend,
    setup: &SetupReadiness,
    compositor: &str,
) -> String {
    // Only compile-time identifiers and typed readiness states belong here.
    // The settings view also holds account and project details, which can be private.
    let platform = std::env::consts::OS;
    let arch = std::env::consts::ARCH;
    let display = match compositor {
        "Wayland" => "Wayland",
        "X11" => "X11",
        "headless" => "Headless",
        _ => "Unavailable",
    };
    let provider = backend.as_str();
    let provider_status = status_label(setup.account.state);
    let models = status_label(setup.models.state);
    let files = status_label(setup.file_tools.state);
    let commands = status_label(setup.commands.state);
    let bubblewrap = status_label(setup.bubblewrap.state);
    format!(
        "Magenta {VERSION}\nPlatform  {platform} ({arch})\nDisplay  {display}\nProvider  {provider}\nProvider status  {provider_status}\nModels  {models}\nFile tools  {files}\nCommands  {commands}\nBubblewrap  {bubblewrap}",
    )
}

const fn status_label(state: SetupItemState) -> &'static str {
    match state {
        SetupItemState::Ready => "Ready",
        SetupItemState::Loading => "Loading",
        SetupItemState::Attention => "Needs attention",
        SetupItemState::Unavailable => "Unavailable",
    }
}

#[cfg(test)]
#[path = "../../../test/app/diagnostics.rs"]
mod diagnostics_tests;
