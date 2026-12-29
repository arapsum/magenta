mod about;
mod appearance;
mod configuration;
mod models;
mod providers;
mod setup;
mod studio;
mod theme_picker;
mod typography_preview;

use std::sync::Arc;

use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::Button,
    h_flex,
    setting::{SelectIndex, SettingGroup, SettingItem, SettingPage, Settings},
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, EventEmitter, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Task, Window,
    WindowHandle, WindowOptions, div, prelude::FluentBuilder as _, px, size,
};
use magenta_core::{AppSettings, ModelDescriptor, ProviderId, SettingsStore};

use self::{
    appearance::{installed_font_options, mathematics_group, theme_group, typography_group},
    configuration::configuration_group,
    models::models_page,
    setup::setup_page,
};
use super::{
    AccountAction, AccountState,
    setup::{ProjectPicker, SetupReadiness},
};
use crate::{
    ErrorPresentation,
    components::{provider_icon, titlebar},
    settings,
};
pub use about::set_diagnostic_locations;

#[derive(Clone, Copy, Debug)]
pub enum SettingsWindowEvent {
    Account(AccountAction),
    TypographyChanged,
    GenerationDefaultsChanged,
    ReloadModels,
    ChooseWorkspace,
    ShowSetupOnNewChat,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SettingsDestination {
    Setup,
    #[default]
    Appearance,
}

pub struct SettingsWindow {
    focus: gpui_kit::FocusHandle,
    store: Arc<dyn SettingsStore>,
    account: AccountState,
    models: Vec<ModelDescriptor>,
    model_catalog_loaded: bool,
    setup: SetupReadiness,
    destination: SettingsDestination,
    appearance_draft: Option<studio::Draft>,
    save_task: Option<Task<()>>,
    pending_provider: Option<magenta_core::ChatBackend>,
    rejected_provider: Option<magenta_core::ChatBackend>,
    deferred_save: bool,
    unsaved: bool,
    feedback: Option<SettingsFeedback>,
    pending_focus: Option<gpui_kit::FocusHandle>,
}

#[derive(Clone, Debug)]
enum SettingsFeedback {
    Notice(String),
    Error(ErrorPresentation),
}

const SETTINGS_ERROR: ErrorPresentation = ErrorPresentation {
    code: "MAG-SETTINGS-IO",
    severity: crate::ErrorSeverity::Error,
    title: "Settings could not be saved",
    message: "Magenta could not update local settings. Retry, or keep using the current values.",
};

impl EventEmitter<SettingsWindowEvent> for SettingsWindow {}

impl SettingsWindow {
    #[cfg(test)]
    pub fn open(
        store: Arc<dyn SettingsStore>,
        account: AccountState,
        models: Vec<ModelDescriptor>,
        model_catalog_loaded: bool,
        setup: SetupReadiness,
        destination: SettingsDestination,
        cx: &mut App,
    ) -> anyhow::Result<(WindowHandle<gpui_kit::component::Root>, Entity<Self>)> {
        let view = Self::create(
            store,
            account,
            models,
            model_catalog_loaded,
            setup,
            destination,
            cx,
        );
        Self::show(view, cx)
    }

    pub(super) fn create(
        store: Arc<dyn SettingsStore>,
        account: AccountState,
        models: Vec<ModelDescriptor>,
        model_catalog_loaded: bool,
        setup: SetupReadiness,
        destination: SettingsDestination,
        cx: &mut App,
    ) -> Entity<Self> {
        cx.new(|cx| Self {
            focus: cx.focus_handle(),
            store,
            account,
            models,
            model_catalog_loaded,
            setup,
            destination,
            appearance_draft: None,
            save_task: None,
            pending_provider: None,
            rejected_provider: None,
            deferred_save: false,
            unsaved: false,
            feedback: None,
            pending_focus: None,
        })
    }

    // The main window keeps this view alive. A replacement window must
    // observe the same write task and its completion, including failures.
    pub(super) fn show(
        view: Entity<Self>,
        cx: &mut App,
    ) -> anyhow::Result<(WindowHandle<gpui_kit::component::Root>, Entity<Self>)> {
        let content = view.clone();
        let handle = cx.open_window(settings_window_options(cx), move |window, cx| {
            window.focus(&content.read(cx).focus.clone(), cx);
            cx.new(|cx| gpui_kit::component::Root::new(content, window, cx))
        })?;
        Ok((handle, view))
    }

    pub fn set_account(&mut self, account: AccountState, cx: &mut Context<'_, Self>) {
        self.account = account;
        cx.notify();
    }

    pub fn set_models(&mut self, models: Vec<ModelDescriptor>, cx: &mut Context<'_, Self>) {
        self.models = models;
        self.model_catalog_loaded = true;
        cx.notify();
    }

    pub fn clear_models(&mut self, cx: &mut Context<'_, Self>) {
        self.models.clear();
        self.model_catalog_loaded = false;
        cx.notify();
    }

    pub(super) const fn project_picker(&self) -> ProjectPicker {
        self.setup.project_picker
    }

    pub fn set_setup(&mut self, setup: SetupReadiness, cx: &mut Context<'_, Self>) {
        let finished = self.setup.saving && !setup.saving;
        self.setup = setup;
        // A successful setup write already includes intervening preferences.
        // On failure, still save them with the original acknowledgement.
        let deferred = finished && std::mem::take(&mut self.deferred_save);
        if finished && self.setup.error.is_none() {
            self.unsaved = false;
        } else if deferred {
            self.persist(settings::current(cx), cx);
        }
        cx.notify();
    }

    pub fn set_destination(
        &mut self,
        destination: SettingsDestination,
        cx: &mut Context<'_, Self>,
    ) {
        self.destination = destination;
        cx.notify();
    }

    fn update_settings(
        &mut self,
        update: impl FnOnce(&mut AppSettings),
        cx: &mut Context<'_, Self>,
    ) {
        let draft = self
            .appearance_draft
            .get_or_insert_with(|| studio::Draft::new(settings::current(cx)));
        update(&mut draft.value);
        if draft.value == draft.original {
            self.appearance_draft = None;
        }
        cx.notify();
    }

    pub(super) fn update_generation_settings(
        &mut self,
        update: impl FnOnce(&mut magenta_core::GenerationSettings),
        cx: &mut Context<'_, Self>,
    ) {
        let active = settings::active_backend(cx);
        let saved = settings::update(
            |settings| settings.update_generation_for(active, update),
            cx,
        );
        self.persist(saved, cx);
        cx.emit(SettingsWindowEvent::GenerationDefaultsChanged);
        cx.notify();
    }

    pub(super) const fn take_pending_save(&mut self) -> Option<Task<()>> {
        self.save_task.take()
    }

    fn persist(&mut self, mut value: AppSettings, cx: &Context<'_, Self>) {
        // Cancelling a task cannot undo a write that has reached disk.
        // Keep the provider result and coalesce subsequent appearance edits.
        if self.setup.saving || (self.pending_provider.is_some() && self.save_task.is_some()) {
            self.deferred_save = true;
            return;
        }
        self.feedback = None;
        if let Some(backend) = self.pending_provider {
            value.chat_backend = backend;
        }
        self.save_task.take();
        let store = Arc::clone(&self.store);
        self.save_task = Some(cx.spawn(async move |view, cx| {
            let result = store.save(value).await;
            _ = view.update(cx, |view, cx| {
                view.save_task = None;
                let provider = view.pending_provider.take();
                if result.is_ok() {
                    if let Some(backend) = provider {
                        settings::set_preferred_backend(backend, cx);
                        view.rejected_provider = None;
                    }
                    if !view.deferred_save {
                        view.unsaved = false;
                    }
                } else if let Some(backend) = provider {
                    // Retrying unrelated edits must never reselect a failed provider.
                    view.rejected_provider = Some(backend);
                } else {
                    view.unsaved = true;
                }
                if !view.setup.saving && std::mem::take(&mut view.deferred_save) {
                    view.persist(settings::current(cx), cx);
                }
                cx.notify();
            });
        }));
    }

    fn reload(&mut self, cx: &mut Context<'_, Self>) {
        let store = Arc::clone(&self.store);
        self.save_task.take();
        self.save_task = Some(cx.spawn(async move |view, cx| {
            let result = store.load().await;
            _ = view.update(cx, |view, cx| {
                view.save_task = None;
                match result {
                    Ok(value) => {
                        settings::replace(value, cx);
                        view.unsaved = false;
                        view.rejected_provider = None;
                        view.feedback = Some(SettingsFeedback::Notice(
                            "Reloaded settings from disk.".to_owned(),
                        ));
                        cx.emit(SettingsWindowEvent::TypographyChanged);
                        cx.emit(SettingsWindowEvent::GenerationDefaultsChanged);
                    }
                    Err(_) => {
                        view.feedback = Some(SettingsFeedback::Error(ErrorPresentation {
                            title: "Couldn’t reload settings",
                            message: "Check file access and the TOML syntax. The current values are unchanged.",
                            ..SETTINGS_ERROR
                        }));
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn open_settings_file(&mut self, cx: &mut Context<'_, Self>) {
        let store = Arc::clone(&self.store);
        let path = store.path();
        let value = settings::current(cx);
        self.save_task.take();
        self.save_task = Some(cx.spawn(async move |view, cx| {
            let result = store.save(value).await;
            _ = view.update(cx, |view, cx| {
                view.save_task = None;
                match result {
                    Ok(()) => {
                        view.unsaved = false;
                        cx.open_with_system(&path);
                        view.feedback =
                            Some(SettingsFeedback::Notice("Opened settings file.".to_owned()));
                    }
                    Err(_) => {
                        view.feedback = Some(SettingsFeedback::Error(ErrorPresentation {
                            title: "Couldn’t open the settings file",
                            message: "Magenta needs to save your preferences before opening this file.",
                            ..SETTINGS_ERROR
                        }));
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<'_, Self>) {
        let store = Arc::clone(&self.store);
        self.save_task.take();
        self.save_task = Some(cx.spawn(async move |view, cx| {
            let result = store.reset().await;
            _ = view.update(cx, |view, cx| {
                view.save_task = None;
                match result {
                    Ok(value) => {
                        settings::replace(value, cx);
                        view.unsaved = false;
                        view.rejected_provider = None;
                        view.feedback = Some(SettingsFeedback::Notice(
                            "Restored default settings.".to_owned(),
                        ));
                        cx.emit(SettingsWindowEvent::TypographyChanged);
                        cx.emit(SettingsWindowEvent::GenerationDefaultsChanged);
                    }
                    Err(_) => {
                        view.feedback = Some(SettingsFeedback::Error(ErrorPresentation {
                            title: "Couldn’t restore defaults",
                            message: "Check the TOML syntax and make sure the settings folder is writable.",
                            ..SETTINGS_ERROR
                        }));
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn settings_pages(&self, _: &mut Window, cx: &Context<'_, Self>) -> Vec<SettingPage> {
        let view = cx.entity();
        vec![
            setup_page(&view, &self.setup, cx),
            Self::appearance_page(&view, cx),
            models_page(&view, &self.models, self.model_catalog_loaded, cx),
            self.providers_page(&view, cx),
            self.about_page(&view, cx),
        ]
    }

    fn appearance_page(view: &Entity<Self>, cx: &App) -> SettingPage {
        let fonts = installed_font_options(cx);
        let header_style = settings_page_header_style();
        SettingPage::new("Appearance")
            .default_open(true)
            .icon(Icon::new(IconName::Settings))
            .description("Change Magenta's appearance and typography.")
            .header_style(&header_style)
            .groups([
                theme_group(view),
                typography_group(view, fonts),
                mathematics_group(view),
                configuration_group(view),
            ])
    }

    fn providers_page(&self, view: &Entity<Self>, cx: &App) -> SettingPage {
        let backend = settings::active_backend(cx);
        let page = SettingPage::new("Providers")
            .icon(provider_icon(Some(&ProviderId::new(backend.as_str()))))
            .description("Choose where Magenta sends your messages.")
            .resettable(false)
            .header_style(&settings_page_header_style())
            .group(providers::choices(
                view,
                self.provider_status(cx),
                self.selected_provider(cx),
                self.provider_saving(),
            ));
        if backend != magenta_core::ChatBackend::OpenAi {
            return page.group(providers::preview_status(view, &self.setup));
        }
        page.group(self.openai_account(view))
    }

    fn openai_account(&self, view: &Entity<Self>) -> SettingGroup {
        let (status, detail) = match &self.account {
            AccountState::Connected(account) => (
                "Connected",
                account
                    .email
                    .clone()
                    .unwrap_or_else(|| "ChatGPT account".to_owned()),
            ),
            AccountState::WaitingForBrowser => (
                "Waiting for sign-in",
                "Finish signing in through your browser.".to_owned(),
            ),
            AccountState::Restoring => (
                "Checking account",
                "Looking for a saved sign-in…".to_owned(),
            ),
            AccountState::Disconnecting => {
                ("Disconnecting", "Removing the saved sign-in…".to_owned())
            }
            AccountState::SignedOut => (
                "Not connected",
                "Connect ChatGPT to use your subscription.".to_owned(),
            ),
            AccountState::Failed { error, .. } => (
                error.title,
                format!("{}\nReference: {}", error.message, error.code),
            ),
        };
        let action = self.account.action();
        let event_view = view.clone();
        SettingGroup::new().title("OpenAI").item(
            SettingItem::render(move |options, _, cx| {
                let label = action.map_or("Waiting…", AccountAction::label);
                let detail = detail.clone();
                let event_view = event_view.clone();
                h_flex()
                    .id("provider-account-status")
                    .role(gpui_kit::Role::Group)
                    .aria_label(format!("{status}. {detail}"))
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(3.))
                            .child(div().font_medium().child(status))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(detail),
                            ),
                    )
                    .child(
                        Button::new("settings-openai-account")
                            .flex_none()
                            .outline()
                            .with_size(options.size())
                            .disabled(action.is_none())
                            .label(label)
                            .on_click(move |_, _, cx| {
                                if let Some(action) = action {
                                    event_view.update(cx, |_, cx| {
                                        cx.emit(SettingsWindowEvent::Account(action));
                                    });
                                }
                            }),
                    )
                    .into_any_element()
            })
            .description("Magenta stores your ChatGPT sign-in in the system keyring."),
        )
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if let Some(target) = self.pending_focus.take()
            && self.focus.contains_focused(window, cx)
        {
            target.focus(window, cx);
        }
        let pages = self.settings_pages(window, cx);
        let settings_id = match self.destination {
            SettingsDestination::Setup => "magenta-settings-setup",
            SettingsDestination::Appearance => "magenta-settings-appearance",
        };
        v_flex()
            .track_focus(&self.focus)
            .relative()
            .size_full()
            .bg(cx.theme().background)
            .child(
                div().flex().flex_1().min_h_0().child(
                    Settings::new(settings_id)
                        .sidebar_width(px(220.))
                        .sidebar_size_range(px(220.)..px(220.))
                        .default_selected_index(SelectIndex {
                            page_ix: match self.destination {
                                SettingsDestination::Setup => 0,
                                SettingsDestination::Appearance => 1,
                            },
                            group_ix: None,
                        })
                        .pages(pages),
                ),
            )
            .when(self.appearance_draft.is_some(), |v| {
                v.child(Self::studio_footer(
                    &cx.entity(),
                    self,
                    window.viewport_size().width,
                    cx,
                ))
            })
            .when_some(self.provider_error(), |this, message| {
                this.child(
                    div()
                        .id("settings-provider-error")
                        .debug_selector(|| "settings-provider-error".into())
                        .role(gpui_kit::Role::Alert)
                        .aria_label(message.clone())
                        .flex_none()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .px(px(16.))
                        .py(px(8.))
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(cx.theme().danger)
                        .child(message),
                )
            })
            .when_some(self.feedback.clone(), |this, feedback| {
                this.child(feedback.render(None, cx))
            })
            .when(self.unsaved, |this| {
                let warning = SettingsFeedback::Error(ErrorPresentation {
                    title: "Local preferences couldn’t be saved",
                    message: "These preferences apply only to this session.",
                    ..SETTINGS_ERROR
                });
                this.child(warning.render(Some(self.provider_saving()), cx))
            })
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(220.))
                    .right_0()
                    .h(px(32.))
                    .child(titlebar::render_minimize_close(
                        settings_titlebar_content(),
                        |window, _| window.remove_window(),
                    )),
            )
    }
}

fn settings_page_header_style() -> gpui_kit::StyleRefinement {
    gpui_kit::StyleRefinement::default().pt(px(48.))
}

fn settings_titlebar_content() -> impl IntoElement {
    h_flex()
        .id("settings-titlebar-content")
        .h_full()
        .items_center()
        .px(px(12.))
        .text_size(px(13.))
        .font_medium()
        .child("Settings")
}

fn settings_window_options(cx: &App) -> WindowOptions {
    let bounds = gpui_kit::Bounds::centered(None, size(px(900.), px(650.)), cx);
    let mut options = gpui_kit::component::TitleBar::window_options();
    options.window_bounds = Some(gpui_kit::WindowBounds::Windowed(bounds));
    options.window_min_size = Some(size(px(640.), px(480.)));
    if let Some(titlebar) = options.titlebar.as_mut() {
        titlebar.title = Some("Magenta Settings".into());
    }
    options
}

impl SettingsFeedback {
    fn render(
        self,
        retry_busy: Option<bool>,
        cx: &Context<'_, SettingsWindow>,
    ) -> impl IntoElement {
        let unsaved = retry_busy.is_some();
        let (icon, title, message, code, color) = match self {
            Self::Notice(message) => (
                IconName::Info,
                "",
                message,
                None,
                cx.theme().muted_foreground,
            ),
            Self::Error(error) => (
                IconName::CircleX,
                error.title,
                error.message.to_owned(),
                Some(error.code),
                cx.theme().danger,
            ),
        };
        div()
            .id(if unsaved {
                "settings-unsaved"
            } else {
                "settings-feedback"
            })
            .when(code.is_none(), |this| {
                this.debug_selector(|| "settings-notice".into())
                    .role(gpui_kit::Role::Status)
                    .aria_label(message.clone())
            })
            .when_some(code, |this, code| {
                this.debug_selector(move || {
                    if unsaved {
                        "settings-save-error".into()
                    } else {
                        "settings-file-error".into()
                    }
                })
                .role(gpui_kit::Role::Alert)
                .aria_label(format!("{title}. {message} Reference: {code}"))
            })
            .px(px(16.))
            .py(px(8.))
            .text_size(px(12.))
            .text_color(color)
            .flex_none()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .items_start()
                    .gap(px(6.))
                    .child(
                        h_flex()
                            .h(px(18.))
                            .items_center()
                            .child(Icon::new(icon).xsmall()),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .line_height(px(18.))
                            .gap(px(2.))
                            .when(!title.is_empty(), |this| {
                                this.child(div().font_medium().child(title))
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .gap_x(px(4.))
                                    .child(div().min_w_0().child(message))
                                    .when_some(code, |row, code| {
                                        row.child(
                                            div()
                                                .flex_none()
                                                .whitespace_nowrap()
                                                .child(format!("Reference: {code}")),
                                        )
                                    }),
                            ),
                    )
                    .when_some(retry_busy, |row, busy| row.child(retry_save(busy, cx))),
            )
    }
}

fn retry_save(busy: bool, cx: &Context<'_, SettingsWindow>) -> impl IntoElement {
    let retry = Button::new("settings-retry-save")
        .debug_selector(|| "settings-retry-save".into())
        .small()
        .outline()
        .label("Retry save")
        .accessibility_label("Retry save")
        .disabled(busy)
        .on_click(cx.listener(|settings, _, window, cx| {
            if !settings.provider_saving() && settings.unsaved {
                settings.focus.focus(window, cx);
                settings.persist(settings::current(cx), cx);
                cx.notify();
            }
        }));
    crate::components::tabbable_button(retry, !busy)
}
