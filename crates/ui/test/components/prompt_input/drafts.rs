use super::*;
use magenta_core::{Conversation, ConversationId, MessageId};

#[gpui_kit::test]
fn switching_threads_isolates_unsent_content_and_never_restores_a_retry(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    window
        .update(cx, |composer, window, cx| {
            composer.set_agent_capability(AgentCapability::Files, cx);
            composer.set_models(vec![model("example", EffortLevel::Medium)], cx);
            composer.command_catalog = Some(command_catalog());
            let conversation = Conversation {
                id: ConversationId(7),
                title: "An existing thread".into(),
                generation: GenerationConfig::new(
                    ProviderId::new("openai"),
                    magenta_core::ModelId::new("example"),
                    EffortLevel::Medium,
                ),
                mode: ConversationMode::Agent,
                workspace_root: Some("/project/saved".into()),
            };
            let id = Some(conversation.id);
            composer.prepare_continuation("First question", window, cx);
            let opening = composer.request(cx).unwrap();
            composer.switch_conversation(None, Some(&conversation), window, cx);
            assert!(!composer.has_draft(cx));
            assert_eq!(composer.workspace_root(), conversation.workspace_root);

            composer.set_workspace(Some("/project/selected".into()), cx);
            composer.select_effort(EffortLevel::High, cx);
            composer.prepare_continuation("Look at this file", window, cx);
            composer.selected_command = Some(CommandId::new("review"));
            composer
                .attachments
                .push(super::super::state::ReferenceImage::new(
                    "private.png".into(),
                ));
            let draft = composer.request(cx).unwrap();
            composer.prepare_model_retry(MessageId(17), window, cx);

            composer.switch_conversation(id, None, window, cx);
            assert_eq!(composer.request(cx).unwrap(), opening);
            composer.switch_conversation(None, Some(&conversation), window, cx);
            assert_eq!(composer.request(cx).unwrap(), draft);

            composer.set_workspace(None, cx);
            composer.switch_conversation(id, None, window, cx);
            composer.switch_conversation(None, Some(&conversation), window, cx);
            assert!(composer.workspace_root().is_none());
            assert!(composer.has_draft(cx));
            assert!(
                composer.request(cx).is_none(),
                "review needs the project reattached"
            );

            composer.switch_conversation(id, None, window, cx);
            composer.forget_draft(conversation.id);
            composer.switch_conversation(None, Some(&conversation), window, cx);
            assert!(!composer.has_draft(cx));
            assert_eq!(composer.workspace_root(), conversation.workspace_root);
        })
        .unwrap();
}
