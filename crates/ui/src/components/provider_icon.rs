use gpui_kit::component::{Icon, IconName};
use magenta_core::{GenerationConfig, ProviderId};

pub fn provider_icon(provider: Option<&ProviderId>) -> Icon {
    icon(provider.and_then(|id| brand_path(&id.0)))
}

pub fn model_icon(generation: &GenerationConfig) -> Icon {
    icon(model_path(generation))
}

fn model_path(generation: &GenerationConfig) -> Option<&'static str> {
    // A local or routed catalog may use names such as library/qwen3:8b.
    let id = &generation.model.0;
    let family = id.rsplit('/').next().unwrap_or(id);
    brand_path(family).or_else(|| brand_path(&generation.provider.0))
}

fn icon(path: Option<&'static str>) -> Icon {
    path.map_or_else(|| Icon::new(IconName::Bot), |path| Icon::empty().path(path))
}

fn brand_path(name: &str) -> Option<&'static str> {
    let name = name.to_ascii_lowercase();
    [
        ("openai", "icons/openai.svg"),
        ("gpt-", "icons/openai.svg"),
        ("anthropic", "icons/anthropic.svg"),
        ("claude", "icons/claude.svg"),
        ("qwen", "icons/qwen.svg"),
        ("antigravity", "icons/antigravity.svg"),
        ("kimi", "icons/kimi.svg"),
        ("deepseek", "icons/deepseek.svg"),
        ("opencode", "icons/opencode.svg"),
    ]
    .into_iter()
    .find_map(|(prefix, path)| name.starts_with(prefix).then_some(path))
}

#[cfg(test)]
#[path = "../../test/components/provider_icon.rs"]
mod tests;
