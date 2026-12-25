use gpui_kit::{App, Context, Window};
use magenta_application::resolve_generation_defaults;
use magenta_core::ConversationMode;

use super::{
    AccountAction, AccountState, AgentCapability, BubblewrapCapability, MainView, ModelCatalogState,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetupItemState {
    Loading,
    Ready,
    Attention,
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SetupPrimaryAction {
    Account(AccountAction),
    ReloadModels,
    Finish,
    CheckingAccount,
    LoadingModels,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetupItem {
    pub(crate) title: &'static str,
    pub(crate) detail: String,
    pub(crate) state: SetupItemState,
}

impl SetupItem {
    pub(crate) fn accessible_label(&self) -> String {
        format!("{}. {}", self.title, self.detail)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProjectPicker {
    Unsupported,
    Disabled,
    Available,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SetupReadiness {
    pub(crate) acknowledged: bool,
    pub(crate) chat_ready: bool,
    pub(crate) primary_action: SetupPrimaryAction,
    pub(crate) account: SetupItem,
    pub(crate) models: SetupItem,
    pub(crate) workspace: SetupItem,
    pub(crate) project_picker: ProjectPicker,
    pub(crate) file_tools: SetupItem,
    pub(crate) commands: SetupItem,
    pub(crate) bubblewrap: SetupItem,
    pub(crate) saving: bool,
    pub(crate) error: Option<crate::ErrorPresentation>,
}

const SETUP_SAVE_ERROR: crate::ErrorPresentation = crate::ErrorPresentation {
    code: "MAG-SETUP-SAVE",
    severity: crate::ErrorSeverity::Error,
    title: "Setup preference could not be saved",
    message: "Magenta kept the setup panel open. Check the settings file and try again.",
};

impl MainView {
    fn provider_status(&self, backend: magenta_core::ChatBackend) -> SetupItem {
        if backend == magenta_core::ChatBackend::OpenAi {
            account_item(&self.account_state)
        } else {
            SetupItem {
                title: crate::backend::label(backend),
                detail: crate::backend::description(backend).to_owned(),
                state: if self.model_catalog_state.is_loaded() {
                    SetupItemState::Ready
                } else {
                    SetupItemState::Attention
                },
            }
        }
    }

    pub(crate) fn setup_readiness(&self, cx: &App) -> SetupReadiness {
        let settings = crate::settings::current(cx);
        let backend = crate::settings::active_backend(cx);
        let account = self.provider_status(backend);
        let generation = settings.generation_for(backend);
        let models = model_item(self.model_catalog_state, &self.models, &generation);
        let chat_ready = matches!(self.account_state, AccountState::Connected(_))
            && self.model_catalog_state.is_loaded()
            && resolve_generation_defaults(ConversationMode::Chat, &generation, &self.models)
                .config
                .is_some();
        let composer = self.tab.composer.read(cx);
        let capability = composer.agent_capability();
        let workspace = composer.workspace_root();

        SetupReadiness {
            acknowledged: settings.onboarding.is_setup_acknowledged(),
            chat_ready,
            primary_action: match &self.account_state {
                AccountState::Connected(_) => match self.model_catalog_state {
                    ModelCatalogState::Loading => SetupPrimaryAction::LoadingModels,
                    ModelCatalogState::Loaded if chat_ready => SetupPrimaryAction::Finish,
                    ModelCatalogState::NotLoaded
                    | ModelCatalogState::Loaded
                    | ModelCatalogState::Failed(_) => SetupPrimaryAction::ReloadModels,
                },
                state => state.action().map_or(
                    SetupPrimaryAction::CheckingAccount,
                    SetupPrimaryAction::Account,
                ),
            },
            account,
            models,
            project_picker: self.project_picker(cx),
            workspace: workspace.map_or_else(
                || SetupItem {
                    title: "Project folder",
                    detail: if backend.supports_projects() {
                        "Read files and review edits."
                    } else {
                        "Project requests require OpenAI. Existing reviews remain available."
                    }
                    .to_owned(),
                    state: SetupItemState::Unavailable,
                },
                |root| SetupItem {
                    title: "Project folder",
                    detail: root.display().to_string(),
                    state: SetupItemState::Ready,
                },
            ),
            file_tools: match capability {
                AgentCapability::Unavailable => SetupItem {
                    title: "File tools",
                    detail: "Project tools are unavailable for this provider.".to_owned(),
                    state: SetupItemState::Unavailable,
                },
                AgentCapability::Files | AgentCapability::Commands => SetupItem {
                    title: "File tools",
                    detail: "Project search and edit previews are available.".to_owned(),
                    state: SetupItemState::Ready,
                },
            },
            commands: match capability {
                AgentCapability::Commands => SetupItem {
                    title: "Commands",
                    detail: "Sandboxed project commands are available.".to_owned(),
                    state: SetupItemState::Ready,
                },
                AgentCapability::Files => SetupItem {
                    title: "Commands",
                    detail: "Unavailable until the project can be mounted safely.".to_owned(),
                    state: SetupItemState::Unavailable,
                },
                AgentCapability::Unavailable => SetupItem {
                    title: "Commands",
                    detail: "Project tools are unavailable for this provider.".to_owned(),
                    state: SetupItemState::Unavailable,
                },
            },
            bubblewrap: match self.work_runtime.bubblewrap() {
                BubblewrapCapability::Available => SetupItem {
                    title: "Bubblewrap",
                    detail: "Installed and able to start an isolated process.".to_owned(),
                    state: SetupItemState::Ready,
                },
                BubblewrapCapability::Unavailable => SetupItem {
                    title: "Bubblewrap",
                    detail: "Not installed or unable to start an isolated process.".to_owned(),
                    state: SetupItemState::Unavailable,
                },
            },
            saving: self.setup_save_task.is_some(),
            error: self.setup_error,
        }
    }

    fn project_picker(&self, cx: &App) -> ProjectPicker {
        let composer = self.tab.composer.read(cx);
        if !crate::settings::active_backend(cx).supports_projects() {
            ProjectPicker::Unsupported
        } else if composer.agent_capability().available() && composer.can_change_project() {
            ProjectPicker::Available
        } else {
            ProjectPicker::Disabled
        }
    }

    pub(super) fn sync_project_picker(&self, cx: &mut Context<'_, Self>) {
        if let Some(view) = &self.settings_view
            && view.read(cx).project_picker() != self.project_picker(cx)
        {
            self.sync_settings_setup(cx);
        }
    }

    pub(crate) fn sync_settings_setup(&self, cx: &mut Context<'_, Self>) {
        let Some(settings_view) = self.settings_view.as_ref() else {
            return;
        };
        let setup = self.setup_readiness(cx);
        settings_view.update(cx, |settings, cx| settings.set_setup(setup, cx));
    }

    pub(crate) fn acknowledge_setup(
        &mut self,
        focus_composer: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.persist_setup_acknowledgement(true, focus_composer, window, cx);
    }

    pub(crate) fn show_setup_on_new_chat(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.persist_setup_acknowledgement(false, false, window, cx);
    }

    fn persist_setup_acknowledgement(
        &mut self,
        acknowledged: bool,
        focus_composer: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.setup_save_task.is_some() {
            return;
        }

        // Finish any earlier Settings write before this window saves its snapshot.
        let prior = self
            .settings_view
            .as_ref()
            .and_then(|view| view.update(cx, |settings, _| settings.take_pending_save()));
        let mut next = crate::settings::current(cx);
        next.onboarding.set_setup_acknowledged(acknowledged);
        let store = Arc::clone(&self.settings_store);
        self.setup_error = None;
        self.setup_save_task = Some(cx.spawn_in(window, async move |view, window| {
            if let Some(task) = prior {
                task.await;
                // A provider preference becomes current only after its save succeeds.
                if let Ok(backend) =
                    window.update(|_, cx| crate::settings::current(cx).chat_backend)
                {
                    next.chat_backend = backend;
                }
            }
            let result = store.save(next.clone()).await;
            _ = view.update_in(window, |main, window, cx| {
                main.setup_save_task = None;
                match result {
                    Ok(()) => {
                        // Settings can change in another window while this write is in
                        // flight. Reapply only our preference to the latest values.
                        let mut latest = crate::settings::current(cx);
                        latest.onboarding.set_setup_acknowledged(acknowledged);
                        if latest != next {
                            main.persist_setup_acknowledgement(
                                acknowledged,
                                focus_composer,
                                window,
                                cx,
                            );
                            return;
                        }
                        crate::settings::set_setup_acknowledged(acknowledged, cx);
                        main.sync_prompt_feedback(window, cx);
                        main.setup_error = None;
                        if focus_composer && !main.has_dialog() && !main.finder_open.is_open() {
                            main.tab.composer.update(cx, |composer, cx| {
                                composer.focus(window, cx);
                            });
                        }
                    }
                    Err(error) => {
                        tracing::warn!(
                            error = %error.source,
                            operation = "setup.save",
                            "could not save setup acknowledgement"
                        );
                        main.setup_error = Some(SETUP_SAVE_ERROR);
                    }
                }
                main.sync_settings_setup(cx);
                cx.notify();
            });
        }));
        self.sync_settings_setup(cx);
        cx.notify();
    }
}

fn account_item(state: &AccountState) -> SetupItem {
    match state {
        AccountState::Restoring => SetupItem {
            title: "ChatGPT account",
            detail: "Checking the saved sign-in…".to_owned(),
            state: SetupItemState::Loading,
        },
        AccountState::SignedOut => SetupItem {
            title: "ChatGPT account",
            detail: "Connect your account to load available models.".to_owned(),
            state: SetupItemState::Attention,
        },
        AccountState::WaitingForBrowser => SetupItem {
            title: "ChatGPT account",
            detail: "Finish signing in through your browser.".to_owned(),
            state: SetupItemState::Loading,
        },
        AccountState::Connected(account) => SetupItem {
            title: "ChatGPT account",
            detail: account
                .email
                .clone()
                .unwrap_or_else(|| "Connected".to_owned()),
            state: SetupItemState::Ready,
        },
        AccountState::Disconnecting => SetupItem {
            title: "ChatGPT account",
            detail: "Removing the saved sign-in…".to_owned(),
            state: SetupItemState::Loading,
        },
        AccountState::Failed { error, .. } => SetupItem {
            title: "ChatGPT account",
            detail: format!("{}\nReference: {}", error.message, error.code),
            state: SetupItemState::Attention,
        },
    }
}

fn model_item(
    state: ModelCatalogState,
    models: &[magenta_core::ModelDescriptor],
    generation: &magenta_core::GenerationSettings,
) -> SetupItem {
    match state {
        ModelCatalogState::NotLoaded => SetupItem {
            title: "Default model",
            detail: "Models load after your account is connected.".to_owned(),
            state: SetupItemState::Unavailable,
        },
        ModelCatalogState::Loading => SetupItem {
            title: "Default model",
            detail: "Loading available models…".to_owned(),
            state: SetupItemState::Loading,
        },
        ModelCatalogState::Loaded => {
            let resolution =
                resolve_generation_defaults(ConversationMode::Chat, generation, models);
            resolution.config.map_or_else(
                || SetupItem {
                    title: "Default model",
                    detail: "No usable models are available for this account.".to_owned(),
                    state: SetupItemState::Attention,
                },
                |configuration| SetupItem {
                    title: "Default model",
                    detail: if configuration.effort == magenta_core::EffortLevel::None {
                        configuration.model.0
                    } else {
                        format!(
                            "{} · {} effort",
                            configuration.model.0,
                            configuration.effort.label()
                        )
                    },
                    state: SetupItemState::Ready,
                },
            )
        }
        ModelCatalogState::Failed(error) => SetupItem {
            title: "Default model",
            detail: format!("{}\nReference: {}", error.message, error.code),
            state: SetupItemState::Attention,
        },
    }
}

use std::sync::Arc;
