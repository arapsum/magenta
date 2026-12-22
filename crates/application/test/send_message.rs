use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

use magenta_storage::SqliteConversationStore;

use super::*;

#[path = "send_message/temporary.rs"]
mod temporary;

#[test]
fn attachment_only_turn_uses_the_first_image_name_for_its_title() {
    let attachments = vec![AttachmentDraft {
        name: "diagram.png".to_owned(),
        source_path: PathBuf::from("diagram.png"),
    }];

    assert_eq!(title_from_prompt("   ", &attachments), "Image: diagram.png");
}

fn model(id: &str) -> ModelDescriptor {
    ModelDescriptor {
        provider: magenta_core::ProviderId::new("test"),
        id: magenta_core::ModelId::new(id),
        display_name: id.to_owned(),
        description: None,
        priority: 0,
        supported_efforts: vec![EffortLevel::Low, EffortLevel::Medium, EffortLevel::High],
        default_effort: EffortLevel::Medium,
        limits: magenta_core::GenerationLimits::default(),
    }
}

#[derive(Default)]
struct ComparisonProvider(Mutex<Vec<GenerationRequest>>);

impl ChatProvider for ComparisonProvider {
    fn stream(&self, request: GenerationRequest) -> GenerationStream {
        self.0.lock().unwrap().push(request);
        Box::pin(futures_util::stream::empty())
    }
}

fn comparison_sender(profile: &Path) -> (SendMessage, Arc<ComparisonProvider>) {
    let provider = Arc::new(ComparisonProvider::default());
    let store = Arc::new(SqliteConversationStore::new(
        profile.join("history.sqlite3"),
    ));
    (SendMessage::new(provider.clone(), store), provider)
}

#[test]
fn comparison_defaults_send_only_the_disclosed_question_for_both_models() {
    let profile = tempfile::tempdir().unwrap();
    let (send, provider) = comparison_sender(profile.path());
    let prompt = "/review\n  Compare this text.  ";
    let mut second = model("second");
    second.default_effort = EffortLevel::None;
    second.supported_efforts = vec![EffortLevel::None];
    let models = [model("first"), second];
    let both = models.each_ref();
    let budgets = SendMessage::comparison_budgets(prompt, both).unwrap();
    drop(send.compare_text(prompt, both).unwrap());
    let requests = provider.0.lock().unwrap();
    assert_eq!(requests.len(), 2);
    for (request, (model, expected)) in requests.iter().zip(models.into_iter().zip(budgets)) {
        assert_eq!(request.generation.model, model.id);
        assert_eq!(request.generation.effort, model.default_effort);
        let (_, report) = select_context(&request.messages, request.generation.limits, 0).unwrap();
        assert_eq!(expected, report);
        assert_eq!(request.messages.len(), 1);
        let question = &request.messages[0];
        assert_eq!(question.content, prompt);
        assert_eq!(question.role, MessageRole::User);
        assert!(question.command_id.is_none() && question.attachments.is_empty());
        assert!(request.instructions.is_none());
    }
}

#[test]
fn comparison_dispatches_each_effort_including_two_levels_of_one_model() {
    let profile = tempfile::tempdir().unwrap();
    let (send, provider) = comparison_sender(profile.path());
    let first = model("first");
    let second = model("second");
    let prompt = "hello";
    let efforts = [&EffortLevel::Low, &EffortLevel::High];
    for models in [[&first, &second], [&first, &first]] {
        assert!(SendMessage::comparison_budgets_with_efforts(prompt, models, efforts).is_ok());
        drop(
            send.compare_text_with_efforts(prompt, models, efforts)
                .unwrap(),
        );
        let requests = std::mem::take(&mut *provider.0.lock().unwrap());
        assert_eq!(requests.len(), 2);
        for (request, (model, effort)) in requests.iter().zip(models.into_iter().zip(efforts)) {
            assert_eq!(request.generation.model, model.id);
            assert_eq!(&request.generation.effort, effort);
        }
    }
}

#[test]
fn comparison_validates_both_choices_before_making_either_request() {
    let profile = tempfile::tempdir().unwrap();
    let (send, provider) = comparison_sender(profile.path());
    let first = model("first");
    let second = model("second");
    let mut foreign = model("foreign");
    foreign.provider = magenta_core::ProviderId::new("other");
    let same_wire = EffortLevel::Custom {
        value: "low".to_owned(),
        label: "Alternate label".to_owned(),
    };
    for (models, efforts) in [
        ([&first, &second], [&EffortLevel::Max, &EffortLevel::Low]),
        ([&first, &second], [&EffortLevel::Low, &EffortLevel::Max]),
        ([&first, &first], [&EffortLevel::Low, &same_wire]),
        ([&first, &foreign], [&EffortLevel::Low, &EffortLevel::High]),
    ] {
        assert!(SendMessage::comparison_budgets_with_efforts("hello", models, efforts).is_err());
        assert!(
            send.compare_text_with_efforts("hello", models, efforts)
                .is_err()
        );
    }
    assert!(provider.0.lock().unwrap().is_empty());
}

#[test]
fn comparison_default_budget_rejects_blank_overflow_and_duplicate_choices() {
    let first = model("first");
    let mut second = model("second");
    assert!(SendMessage::comparison_budgets(" ", [&first, &second]).is_err());
    assert!(SendMessage::comparison_budgets("hello", [&first, &first]).is_err());
    second.limits.context_window_tokens = 32;
    assert!(SendMessage::comparison_budgets("hello", [&first, &second]).is_err());
    assert!(SendMessage::comparison_budgets("hello", [&second, &first]).is_err());
}

#[test]
fn comparison_accepts_only_the_default_when_a_model_lists_no_efforts() {
    let first = model("first");
    let mut second = model("second");
    second.supported_efforts.clear();
    second.default_effort = EffortLevel::None;
    let models = [&first, &second];
    assert!(SendMessage::comparison_budgets("hello", models).is_ok());
    assert!(
        SendMessage::comparison_budgets_with_efforts(
            "hello",
            models,
            [&EffortLevel::Medium, &EffortLevel::High],
        )
        .is_err()
    );
}
