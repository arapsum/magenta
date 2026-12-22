use gpui_kit::Context;
use gpui_kit::Window;
use gpui_kit::component::{
    WindowExt as _,
    notification::{Notification, NotificationType},
};
use magenta_application::{GenerationFallbackReason, resolve_generation_defaults};
use magenta_core::{ConversationMode, ModelDescriptor};

use crate::components::prompt_input::PromptComposer;

use super::ModelCatalogState;
use super::{MainView, SettingsWindow};

struct GenerationFallbackNotification;

impl MainView {
    /// A reviewed send must keep the active provider, model and effort.
    pub(super) fn available_generation(
        &self,
        cx: &gpui_kit::App,
    ) -> Option<magenta_core::GenerationConfig> {
        let composer = self.tab.composer.read(cx);
        let generation = composer.selected_generation()?;
        let account = self.account_state.connected()?;
        (account.provider == generation.provider
            && self.model_catalog_state.is_loaded()
            && crate::settings::active_backend(cx).matches(&generation.provider)
            && composer.active_model_available()
            && composer.active_effort_available())
        .then_some(generation)
    }

    pub(crate) fn set_model_catalog(
        &mut self,
        models: Vec<ModelDescriptor>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.models.clone_from(&models);
        self.model_catalog_state = ModelCatalogState::Loaded;
        self.tab.composer.update(cx, |composer, cx| {
            composer.set_models(models.clone(), cx);
        });
        if let Some(settings_view) = self.settings_view.as_ref() {
            settings_view.update(cx, |settings, cx| settings.set_models(models, cx));
        }
        self.apply_generation_defaults(window, cx);
        self.refresh_comparison_models(window, cx);
        self.refresh_composer_blocking_error(cx);
        self.sync_settings_setup(cx);
        cx.notify();
    }

    pub(crate) fn clear_model_catalog(&mut self, cx: &mut Context<'_, Self>) {
        self.models.clear();
        self.model_catalog_state = ModelCatalogState::NotLoaded;
        self.chat_fallback_key = None;
        self.work_fallback_key = None;
        self.tab.composer.update(cx, PromptComposer::clear_models);
        if let Some(settings_view) = self.settings_view.as_ref() {
            settings_view.update(cx, SettingsWindow::clear_models);
        }
        self.refresh_composer_blocking_error(cx);
        self.sync_settings_setup(cx);
        cx.notify();
    }

    pub(crate) fn apply_generation_defaults(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let generation = crate::settings::generation(cx);
        self.tab.composer.update(cx, |composer, cx| {
            composer.set_generation_settings(generation.clone(), cx);
        });

        if !self.model_catalog_state.is_loaded() {
            self.chat_fallback_key = None;
            self.work_fallback_key = None;
            return;
        }

        for mode in [&ConversationMode::Chat, &ConversationMode::Agent] {
            if mode == &ConversationMode::Agent
                && !crate::settings::active_backend(cx).supports_projects()
            {
                continue;
            }
            let resolution = resolve_generation_defaults(mode.clone(), &generation, &self.models);
            self.update_fallback_notice(mode, resolution.fallback.as_ref(), window, cx);
        }
    }

    fn update_fallback_notice(
        &mut self,
        mode: &ConversationMode,
        reason: Option<&GenerationFallbackReason>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let key = reason.map(|reason| fallback_key(mode, reason));
        let stored_key = match mode {
            ConversationMode::Chat => &mut self.chat_fallback_key,
            ConversationMode::Agent => &mut self.work_fallback_key,
        };

        if stored_key.as_ref() == key.as_ref() {
            return;
        }

        if let Some(reason) = reason {
            window.push_notification(
                Notification::new()
                    .id1::<GenerationFallbackNotification>(
                        key.clone()
                            .unwrap_or_else(|| "generation-fallback".to_owned()),
                    )
                    .title("Generation default adjusted")
                    .message(fallback_message(mode, reason))
                    .with_type(NotificationType::Warning)
                    .autohide(true),
                cx,
            );
        }

        *stored_key = key;
    }
}

fn fallback_key(mode: &ConversationMode, reason: &GenerationFallbackReason) -> String {
    let mode = match mode {
        ConversationMode::Chat => "chat",
        ConversationMode::Agent => "work",
    };
    match reason {
        GenerationFallbackReason::ModelUnavailable {
            requested_provider,
            requested_model,
            effective_provider,
            effective_model,
        }
        | GenerationFallbackReason::ProviderUnavailable {
            requested_provider,
            requested_model,
            effective_provider,
            effective_model,
        } => format!(
            "{mode}:model:{}:{}:{}:{}",
            requested_provider.0, requested_model.0, effective_provider.0, effective_model.0
        ),
        GenerationFallbackReason::EffortUnavailable {
            provider,
            model,
            requested,
            effective,
        } => format!(
            "{mode}:effort:{}:{}:{}:{}",
            provider.0,
            model.0,
            requested.wire_value(),
            effective.wire_value()
        ),
    }
}

fn fallback_message(mode: &ConversationMode, reason: &GenerationFallbackReason) -> String {
    let mode = match mode {
        ConversationMode::Chat => "Without a project, the",
        ConversationMode::Agent => "With a project, the",
    };
    match reason {
        GenerationFallbackReason::ModelUnavailable {
            requested_model,
            effective_model,
            ..
        } => format!(
            "{mode} default model `{}` is unavailable. Using `{}` for new conversations.",
            requested_model.0, effective_model.0
        ),
        GenerationFallbackReason::ProviderUnavailable {
            requested_provider,
            effective_provider,
            effective_model,
            ..
        } => format!(
            "{mode} default provider `{}` is unavailable. Using `{}` / `{}` for new conversations.",
            requested_provider.0, effective_provider.0, effective_model.0
        ),
        GenerationFallbackReason::EffortUnavailable {
            model,
            requested,
            effective,
            ..
        } => format!(
            "{mode} default effort `{}` is unavailable for `{}`. Using `{}`.",
            requested.label(),
            model.0,
            effective.label()
        ),
    }
}
