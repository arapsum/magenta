mod state;

use magenta_core::{ChatBackend, ProviderErrorKind};
pub use state::{AccountAction, AccountState};

use super::*;

impl MainView {
    // Entity::update requires mutable context access across its callback.
    #[allow(clippy::needless_pass_by_ref_mut)]
    pub(crate) fn refresh_composer_blocking_error(&self, cx: &mut Context<'_, Self>) {
        let error = match &self.account_state {
            AccountState::Failed { error, .. } => Some(*error),
            AccountState::SignedOut => Some(crate::ErrorPresentation {
                code: "MAG-ACCOUNT-SIGNED-OUT",
                severity: crate::ErrorSeverity::Warning,
                title: "Connect a provider account",
                message: "Connect ChatGPT to load models and send a response.",
            }),
            AccountState::Connected(_) => match self.model_catalog_state {
                ModelCatalogState::Failed(error) => Some(error),
                ModelCatalogState::NotLoaded
                | ModelCatalogState::Loading
                | ModelCatalogState::Loaded => None,
            },
            AccountState::Restoring
            | AccountState::WaitingForBrowser
            | AccountState::Disconnecting => None,
        };
        let error = if self.saved_provider_matches(cx) {
            error
        } else {
            Some(crate::backend::DIFFERENT_PROVIDER)
        };
        self.tab.composer.update(cx, |composer, cx| {
            composer.set_account_error(error, cx);
        });
    }

    pub(crate) fn run_account_action(
        &mut self,
        action: AccountAction,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        // Ignore stale events from a menu or settings window that was open
        // while the previous operation completed.
        if self.account_task.is_some() || self.account_state.action() != Some(action) {
            return;
        }
        match action {
            AccountAction::Connect => self.begin_login(window, cx),
            AccountAction::ReloadModels => self.load_models(window, cx),
            AccountAction::Disconnect | AccountAction::RetryDisconnect => self.sign_out(window, cx),
            AccountAction::RetryKeyring => {
                self.set_account_state(AccountState::Restoring, cx);
                self.restore_account(window, cx);
                cx.notify();
            }
        }
    }

    pub(super) fn restore_account(&mut self, window: &Window, cx: &Context<'_, Self>) {
        let authenticator = Arc::clone(&self.authenticator);
        self.account_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = authenticator.restore().await;
            _ = view.update_in(window, |main, window, cx| {
                main.account_task = None;
                match result {
                    Ok(Some(account)) => {
                        main.set_account_state(AccountState::Connected(account), cx);
                        main.load_models(window, cx);
                    }
                    Ok(None) => {
                        tracing::debug!(operation = "account.restore", "no saved account");
                        main.set_account_state(AccountState::SignedOut, cx);
                    }
                    Err(error) => {
                        tracing::warn!(
                            kind = ?error.kind,
                            operation = "account.restore",
                            "could not restore the provider session"
                        );
                        main.set_account_state(AccountState::failure(error.kind), cx);
                    }
                }
                cx.notify();
            });
        }));
    }

    pub(crate) fn load_models(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.model_task.take();
        self.model_catalog_state = ModelCatalogState::Loading;
        self.refresh_composer_blocking_error(cx);
        self.sync_settings_setup(cx);
        let catalog = Arc::clone(&self.model_catalog);
        let backend = crate::settings::active_backend(cx);
        self.model_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = catalog.models().await;
            _ = view.update_in(window, |main, window, cx| {
                main.model_task = None;
                match result {
                    Ok(models) if models.is_empty() && backend == ChatBackend::Ollama => {
                        main.clear_model_catalog(cx);
                        main.model_catalog_state =
                            ModelCatalogState::Failed(crate::backend::catalog_error(
                                backend,
                                ProviderErrorKind::ServiceUnavailable,
                            ));
                        main.refresh_composer_blocking_error(cx);
                        main.sync_settings_setup(cx);
                    }
                    Ok(models) => main.set_model_catalog(models, window, cx),
                    Err(error) => {
                        tracing::warn!(
                            kind = ?error.kind,
                            operation = "models.load",
                            "could not load provider models"
                        );
                        main.clear_model_catalog(cx);
                        if backend == ChatBackend::OpenAi
                            && matches!(
                                error.kind,
                                ProviderErrorKind::AuthenticationRequired
                                    | ProviderErrorKind::CredentialStore
                            )
                        {
                            main.set_account_state(AccountState::failure(error.kind), cx);
                        } else {
                            main.model_catalog_state = ModelCatalogState::Failed(
                                crate::backend::catalog_error(backend, error.kind),
                            );
                            main.refresh_composer_blocking_error(cx);
                            main.sync_settings_setup(cx);
                        }
                    }
                }
                cx.notify();
            });
        }));
    }

    fn begin_login(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.set_account_state(AccountState::WaitingForBrowser, cx);
        let authenticator = Arc::clone(&self.authenticator);
        self.account_task = Some(cx.spawn_in(window, async move |view, window| {
            let session = match authenticator.begin_login().await {
                Ok(session) => session,
                Err(error) => {
                    _ = view.update_in(window, |main, _, cx| {
                        main.account_task = None;
                        main.set_account_state(AccountState::failure(error.kind), cx);
                        cx.notify();
                    });
                    return;
                }
            };
            let url = session.authorization_url.clone();
            _ = view.update_in(window, |_, _, cx| {
                cx.open_url(&url);
            });
            let result = session.completion.await;
            _ = view.update_in(window, |main, window, cx| {
                main.account_task = None;
                match result {
                    Ok(account) => {
                        main.set_account_state(AccountState::Connected(account), cx);
                        main.load_models(window, cx);
                    }
                    Err(error) => {
                        main.set_account_state(AccountState::failure(error.kind), cx);
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn sign_out(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.model_task.take();
        let authenticator = Arc::clone(&self.authenticator);
        self.set_account_state(AccountState::Disconnecting, cx);
        self.clear_model_catalog(cx);
        self.account_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = authenticator.sign_out().await;
            _ = view.update_in(window, |main, _, cx| {
                main.account_task = None;
                if let Err(error) = result {
                    tracing::warn!(kind = ?error.kind, operation = "account.disconnect", "could not remove the saved sign-in");
                    main.set_account_state(AccountState::disconnect_failed(), cx);
                } else {
                    main.set_account_state(AccountState::SignedOut, cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn set_account_state(&mut self, state: AccountState, cx: &mut Context<'_, Self>) {
        if let Some(chat) = &mut self.temporary {
            chat.disconnect();
        }
        if let Some(panel) = &mut self.project_tasks {
            panel.disconnect();
        }
        if let Some(comparison) = &mut self.comparison {
            comparison.stop();
        }
        self.title_tasks.clear();
        self.account_state = state;
        self.refresh_composer_blocking_error(cx);
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.set_account(self.account_state.clone(), cx);
        });
        if let Some(settings_view) = self.settings_view.as_ref() {
            settings_view.update(cx, |settings, cx| {
                settings.set_account(self.account_state.clone(), cx);
            });
        }
        self.sync_settings_setup(cx);
    }

    pub(crate) fn load_settings(&mut self, window: &Window, cx: &Context<'_, Self>) {
        let store = Arc::clone(&self.settings_store);
        self.settings_load_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = store.load().await;
            _ = view.update_in(window, |main, window, cx| {
                main.settings_load_task = None;
                match result {
                    Ok(value) => crate::settings::replace(value, cx),
                    Err(error) => {
                        tracing::warn!(
                            error = %error.source,
                            operation = "settings.load",
                            "could not load settings; using defaults"
                        );
                    }
                }
                main.apply_generation_defaults(window, cx);
                main.sync_prompt_feedback(window, cx);
                main.sync_settings_setup(cx);
                cx.notify();
            });
        }));
    }

    pub(crate) fn open_settings(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.open_settings_destination(SettingsDestination::Appearance, window, cx);
    }

    pub(crate) fn open_setup(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.open_settings_destination(SettingsDestination::Setup, window, cx);
    }

    fn open_settings_destination(
        &mut self,
        destination: SettingsDestination,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(handle) = self.settings_window
            && handle.is_active(cx).is_some()
        {
            if let Some(settings_view) = self.settings_view.as_ref() {
                settings_view.update(cx, |settings, cx| {
                    settings.set_destination(destination, cx);
                });
            }
            _ = handle.update(cx, |_, settings_window, _| {
                settings_window.activate_window();
            });
            return;
        }

        let setup = self.setup_readiness(cx);
        let result = if let Some(view) = &self.settings_view {
            view.update(cx, |settings, cx| {
                settings.set_destination(destination, cx);
                settings.set_setup(setup, cx);
            });
            SettingsWindow::show(view.clone(), cx)
        } else {
            SettingsWindow::open(
                Arc::clone(&self.settings_store),
                self.account_state.clone(),
                self.models.clone(),
                self.model_catalog_state.is_loaded(),
                setup,
                destination,
                cx,
            )
        };
        match result {
            Ok((handle, settings_view)) => {
                let subscription = cx.subscribe_in(
                    &settings_view,
                    window,
                    |main, _, event: &SettingsWindowEvent, window, cx| match event {
                        SettingsWindowEvent::Account(action) => {
                            main.run_account_action(*action, window, cx);
                        }
                        SettingsWindowEvent::TypographyChanged => {
                            for tab in main.open_tabs() {
                                tab.conversation
                                    .update(cx, ConversationView::refresh_math_typography);
                            }
                        }
                        SettingsWindowEvent::GenerationDefaultsChanged => {
                            main.apply_generation_defaults(window, cx);
                            main.sync_settings_setup(cx);
                        }
                        SettingsWindowEvent::ReloadModels => main.load_models(window, cx),
                        SettingsWindowEvent::ChooseWorkspace => {
                            main.choose_project(window, cx);
                        }
                        SettingsWindowEvent::ShowSetupOnNewChat => {
                            main.show_setup_on_new_chat(window, cx);
                        }
                    },
                );
                self.settings_window = Some(handle);
                self.settings_view = Some(settings_view);
                self.settings_subscription = Some(subscription);
            }
            Err(error) => tracing::error!(
                ?error,
                operation = "settings.open",
                "could not open settings"
            ),
        }
    }
}
