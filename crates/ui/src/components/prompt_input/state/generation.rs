use magenta_application::resolve_generation_defaults;

use super::*;

impl PromptComposer {
    pub(crate) fn catalog(&self) -> &[magenta_core::ModelDescriptor] {
        &self.models
    }

    pub(crate) const fn active_generation_is_automatic(&self) -> bool {
        matches!(self.selection, GenerationSelection::Default)
            && self.generation_settings.for_mode(self.mode()).is_none()
    }

    // A provider can advertise only a default, without an effort menu.
    // Use the same fallback as the comparison request validator.
    pub(in crate::components::prompt_input) const fn model_efforts(
        model: &ModelDescriptor,
    ) -> &[EffortLevel] {
        if model.supported_efforts.is_empty() {
            std::slice::from_ref(&model.default_effort)
        } else {
            model.supported_efforts.as_slice()
        }
    }

    pub(crate) const fn active_model_available(&self) -> bool {
        self.model_available
    }

    pub(crate) const fn active_effort_available(&self) -> bool {
        self.effort_available
    }

    pub(crate) fn active_persisted_generation(&self) -> Option<GenerationConfig> {
        match &self.selection {
            GenerationSelection::Persisted(config) => Some(config.clone()),
            _ => None,
        }
    }

    fn synthetic_model(configuration: &GenerationConfig) -> ModelDescriptor {
        ModelDescriptor {
            provider: configuration.provider.clone(),
            id: configuration.model.clone(),
            display_name: configuration.model.0.clone(),
            description: None,
            priority: 0,
            default_effort: configuration.effort.clone(),
            supported_efforts: vec![configuration.effort.clone()],
            limits: configuration.limits,
        }
    }

    // A project affects the default for a new conversation. Explicit choices
    // and saved conversation settings follow the draft across project changes.
    pub(super) fn refresh_generation(&mut self) {
        let config = match &self.selection {
            GenerationSelection::Default => {
                resolve_generation_defaults(self.mode(), &self.generation_settings, &self.models)
                    .config
            }
            GenerationSelection::Manual(config) | GenerationSelection::Persisted(config) => {
                Some(config.clone())
            }
        };
        let Some(config) = config else {
            self.model = None;
            self.effort = None;
            self.model_available = false;
            self.effort_available = false;
            return;
        };
        let live = self
            .models
            .iter()
            .find(|model| (&model.provider, &model.id) == (&config.provider, &config.model));
        self.model_available = live.is_some();
        self.effort_available =
            live.is_some_and(|model| Self::model_efforts(model).contains(&config.effort));
        self.model = Some(
            live.cloned()
                .unwrap_or_else(|| Self::synthetic_model(&config)),
        );
        self.effort = Some(config.effort);
    }

    pub(crate) fn set_models(&mut self, models: Vec<ModelDescriptor>, cx: &mut Context<'_, Self>) {
        self.models = models;
        self.model_catalog_state = ModelCatalogState::Loaded;
        if let Some(proposed) = &self.model_picker.pending
            && let Some(new) = self
                .models
                .iter()
                .find(|m| m.id == proposed.id && m.provider == proposed.provider)
        {
            self.model_picker.pending = Some(new.clone());
        }
        self.model_picker.reset_results();
        self.refresh_generation();
        cx.notify();
    }

    pub(crate) fn clear_models(&mut self, cx: &mut Context<'_, Self>) {
        self.models.clear();
        self.model_catalog_state = ModelCatalogState::NotLoaded;
        self.model_picker.reset_results();
        self.refresh_generation();
        cx.notify();
    }

    pub(crate) fn set_generation_settings(
        &mut self,
        settings: GenerationSettings,
        cx: &mut Context<'_, Self>,
    ) {
        self.generation_settings = settings;
        self.refresh_generation();
        cx.notify();
    }

    pub(crate) fn set_persisted_generation(
        &mut self,
        configuration: &GenerationConfig,
        cx: &mut Context<'_, Self>,
    ) {
        self.selection = GenerationSelection::Persisted(configuration.clone());
        self.refresh_generation();
        cx.notify();
    }

    pub(crate) fn select_automatic(&mut self, cx: &mut Context<'_, Self>) {
        self.selection = GenerationSelection::Default;
        self.refresh_generation();
        cx.notify();
    }

    pub(crate) fn select_model(&mut self, model: ModelDescriptor, cx: &mut Context<'_, Self>) {
        self.selection = GenerationSelection::Manual(
            GenerationConfig::new(model.provider, model.id, model.default_effort)
                .with_limits(model.limits),
        );
        self.refresh_generation();
        cx.notify();
    }

    pub(crate) fn select_effort(&mut self, effort: EffortLevel, cx: &mut Context<'_, Self>) {
        if let Some(model) = &self.model
            && Self::model_efforts(model).contains(&effort)
        {
            self.selection = GenerationSelection::Manual(
                GenerationConfig::new(model.provider.clone(), model.id.clone(), effort)
                    .with_limits(model.limits),
            );
            self.refresh_generation();
            cx.notify();
        }
    }
}
