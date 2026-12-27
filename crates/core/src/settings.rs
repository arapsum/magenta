use std::{future::Future, path::PathBuf, pin::Pin};

use serde::{Deserialize, Serialize};

use crate::{ConversationMode, EffortLevel, ModelId, ProviderId};

/// The persisted settings format supported by this version of Magenta.
pub const SETTINGS_VERSION: u32 = 3;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppearanceMode {
    System,
    Light,
    #[default]
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FontChoice {
    SystemUi,
    SystemMonospace,
    Family(String),
}

impl FontChoice {
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::SystemUi => "System UI".to_owned(),
            Self::SystemMonospace => "System monospace".to_owned(),
            Self::Family(name) => name.clone(),
        }
    }

    #[must_use]
    pub fn as_config_value(&self) -> String {
        match self {
            Self::SystemUi => "system-ui".to_owned(),
            Self::SystemMonospace => "system-monospace".to_owned(),
            Self::Family(name) => name.clone(),
        }
    }

    #[must_use]
    pub fn from_config_value(value: &str, default: Self) -> Self {
        match value.trim() {
            "system-ui" => Self::SystemUi,
            "system-monospace" => Self::SystemMonospace,
            "" => default,
            name => Self::Family(name.to_owned()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MathFontStyle {
    #[default]
    Default,
    Roman,
    SansSerif,
    Typewriter,
}

impl MathFontStyle {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Default => "KaTeX Default",
            Self::Roman => "KaTeX Roman",
            Self::SansSerif => "KaTeX Sans-serif",
            Self::Typewriter => "KaTeX Typewriter",
        }
    }

    #[must_use]
    pub const fn as_config_value(self) -> &'static str {
        match self {
            Self::Default => "default",
            Self::Roman => "roman",
            Self::SansSerif => "sans-serif",
            Self::Typewriter => "typewriter",
        }
    }

    #[must_use]
    pub fn from_config_value(value: &str) -> Self {
        match value {
            "roman" => Self::Roman,
            "sans-serif" => Self::SansSerif,
            "typewriter" => Self::Typewriter,
            _ => Self::Default,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypographySettings {
    #[serde(default = "default_message_font")]
    pub message_font: FontChoice,
    #[serde(default = "default_message_size")]
    pub message_size: u16,
    #[serde(default = "default_leading")]
    pub leading_percent: u16,
    #[serde(default)]
    pub accent: u8,
    pub ui_font: FontChoice,
    pub ui_size: u16,
    pub monospace_font: FontChoice,
    pub monospace_size: u16,
    pub math_font: MathFontStyle,
    pub inline_math_size: u16,
    pub display_math_size: u16,
}

const fn default_message_font() -> FontChoice {
    FontChoice::SystemUi
}
const fn default_message_size() -> u16 {
    18
}
const fn default_leading() -> u16 {
    150
}

impl Default for TypographySettings {
    fn default() -> Self {
        Self {
            message_font: default_message_font(),
            message_size: default_message_size(),
            leading_percent: default_leading(),
            accent: 0,
            ui_font: FontChoice::SystemUi,
            ui_size: 16,
            monospace_font: FontChoice::SystemMonospace,
            monospace_size: 18,
            math_font: MathFontStyle::Default,
            inline_math_size: 13,
            display_math_size: 16,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerationPreference {
    pub provider: ProviderId,
    pub model: ModelId,
    pub effort: EffortLevel,
}

impl GenerationPreference {
    #[must_use]
    pub const fn new(provider: ProviderId, model: ModelId, effort: EffortLevel) -> Self {
        Self {
            provider,
            model,
            effort,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerationSettings {
    pub chat: Option<GenerationPreference>,
    pub work: Option<GenerationPreference>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnboardingSettings {
    setup_acknowledged: bool,
}

impl OnboardingSettings {
    #[must_use]
    pub const fn new(setup_acknowledged: bool) -> Self {
        Self { setup_acknowledged }
    }

    #[must_use]
    pub const fn is_setup_acknowledged(&self) -> bool {
        self.setup_acknowledged
    }

    pub const fn set_setup_acknowledged(&mut self, acknowledged: bool) {
        self.setup_acknowledged = acknowledged;
    }
}

impl GenerationSettings {
    #[must_use]
    #[allow(clippy::needless_pass_by_value)]
    pub const fn for_mode(&self, mode: ConversationMode) -> Option<&GenerationPreference> {
        match mode {
            ConversationMode::Chat => self.chat.as_ref(),
            ConversationMode::Agent => self.work.as_ref(),
        }
    }
}

/// The explicit destination selected for the next desktop session.
/// Unknown settings disable inference so they cannot route data to a default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChatBackend {
    #[default]
    OpenAi,
    Anthropic,
    Ollama,
    Disabled,
}

impl ChatBackend {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
            Self::Ollama => "ollama",
            Self::Disabled => "disabled",
        }
    }

    #[must_use]
    pub fn matches(self, provider: &ProviderId) -> bool {
        self != Self::Disabled && provider.0 == self.as_str()
    }

    #[must_use]
    pub const fn accepts_images(self) -> bool {
        matches!(self, Self::OpenAi | Self::Anthropic)
    }

    #[must_use]
    pub const fn supports_projects(self) -> bool {
        matches!(self, Self::OpenAi)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(default)]
    pub chat_backend: ChatBackend,
    pub version: u32,
    pub appearance: AppearanceMode,
    #[serde(default)]
    pub reduce_motion: bool,
    pub typography: TypographySettings,
    pub generation: GenerationSettings,
    #[serde(default)]
    pub anthropic_chat: Option<GenerationPreference>,
    #[serde(default)]
    pub ollama_chat: Option<GenerationPreference>,
    pub onboarding: OnboardingSettings,
}

impl AppSettings {
    /// Resolve against the provider that owns this session, including while a
    /// different destination is selected for the next launch.
    #[must_use]
    pub fn generation_for(&self, active: ChatBackend) -> GenerationSettings {
        let chat = match active {
            ChatBackend::OpenAi => return self.generation.clone(),
            ChatBackend::Anthropic => self.anthropic_chat.clone(),
            ChatBackend::Ollama => self.ollama_chat.clone(),
            ChatBackend::Disabled => None,
        };
        GenerationSettings { chat, work: None }
    }

    pub fn update_generation_for(
        &mut self,
        active: ChatBackend,
        update: impl FnOnce(&mut GenerationSettings),
    ) {
        let mut choices = self.generation_for(active);
        update(&mut choices);
        match active {
            ChatBackend::OpenAi => self.generation = choices,
            ChatBackend::Anthropic => self.anthropic_chat = choices.chat,
            ChatBackend::Ollama => self.ollama_chat = choices.chat,
            ChatBackend::Disabled => {}
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            chat_backend: ChatBackend::default(),
            version: SETTINGS_VERSION,
            appearance: AppearanceMode::default(),
            reduce_motion: false,
            typography: TypographySettings::default(),
            generation: GenerationSettings::default(),
            anthropic_chat: None,
            ollama_chat: None,
            onboarding: OnboardingSettings::default(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
#[error("settings operation failed")]
pub struct SettingsError {
    #[source]
    pub source: Box<dyn std::error::Error + Send + Sync>,
}

impl SettingsError {
    #[must_use]
    pub fn new(source: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self {
            source: Box::new(source),
        }
    }
}

pub type SettingsFuture<T> =
    Pin<Box<dyn Future<Output = Result<T, SettingsError>> + Send + 'static>>;

pub trait SettingsStore: Send + Sync {
    fn load(&self) -> SettingsFuture<AppSettings>;

    fn save(&self, settings: AppSettings) -> SettingsFuture<()>;

    fn reset(&self) -> SettingsFuture<AppSettings>;

    fn path(&self) -> PathBuf;
}

#[cfg(test)]
#[path = "../test/settings.rs"]
mod tests;
