use super::*;
use magenta_core::{GenerationLimits, GenerationSettings, ModelId, ProviderId};

#[test]
fn default_only_catalog_lists_the_default_and_identifies_a_stale_preference() {
    let model = ModelDescriptor {
        id: ModelId::new("terra"),
        display_name: "Terra".into(),
        provider: ProviderId::new("openai"),
        priority: 0,
        description: None,
        limits: GenerationLimits::default(),
        default_effort: EffortLevel::Low,
        supported_efforts: Vec::new(),
    };
    let options = |level| {
        let settings = GenerationSettings {
            chat: Some(GenerationPreference::new(
                model.provider.clone(),
                model.id.clone(),
                level,
            )),
            work: None,
        };
        effort_options(
            std::slice::from_ref(&model),
            &settings,
            &ConversationMode::Chat,
        )
    };
    assert_eq!(
        options(EffortLevel::Low),
        vec![("low".into(), "Low".into())]
    );
    assert_eq!(
        options(EffortLevel::High),
        vec![
            ("high".into(), "High (unavailable)".into()),
            ("low".into(), "Low (effective)".into()),
        ]
    );
}
