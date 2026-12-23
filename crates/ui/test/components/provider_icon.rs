use super::*;
use magenta_core::{EffortLevel, ModelId};

#[test]
fn saved_model_prefers_a_known_family_then_its_provider() {
    for (provider, model, expected) in [
        ("openai", "gpt-6.1-terra", Some("icons/openai.svg")),
        ("anthropic", "claude-sonnet", Some("icons/claude.svg")),
        ("ollama", "library/Qwen3:8b", Some("icons/qwen.svg")),
        ("ollama", "deepseek-r1:7b", Some("icons/deepseek.svg")),
        ("anthropic", "custom", Some("icons/anthropic.svg")),
        ("ollama", "unknown:latest", None),
    ] {
        let saved = GenerationConfig::new(
            ProviderId::new(provider),
            ModelId::new(model),
            EffortLevel::Medium,
        );
        assert_eq!(model_path(&saved), expected, "{provider} / {model}");
    }
}
