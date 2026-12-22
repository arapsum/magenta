use std::path::PathBuf;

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
        supported_efforts: vec![magenta_core::EffortLevel::Medium],
        default_effort: magenta_core::EffortLevel::Medium,
        limits: magenta_core::GenerationLimits::default(),
    }
}

#[test]
fn comparison_uses_only_the_disclosed_question_for_both_models() {
    let prompt = "/review\n  Compare this text.  ";
    let models = [model("first"), model("second")];
    let both = models.each_ref();
    let budgets = SendMessage::comparison_budgets(prompt, both).unwrap();
    let requests = comparison_requests(prompt, both).unwrap();
    for ((request, report), (model, expected)) in
        requests.into_iter().zip(models.into_iter().zip(budgets))
    {
        assert_eq!(request.generation.model, model.id);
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
fn comparison_validates_both_models_before_making_either_request() {
    let first = model("first");
    let mut second = model("second");
    assert!(comparison_requests(" ", [&first, &second]).is_err());
    assert!(comparison_requests("hello", [&first, &first]).is_err());
    second.limits.context_window_tokens = 32;
    assert!(comparison_requests("hello", [&first, &second]).is_err());
    assert!(comparison_requests("hello", [&second, &first]).is_err());
}
