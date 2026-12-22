use super::*;
use magenta_core::MessageId;

#[gpui_kit::test]
fn closed_tabs_restore_unsent_content_without_a_retry_target(cx: &mut TestAppContext) {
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
            composer.prepare_continuation("First question", window, cx);
            let opening = composer.request(cx).unwrap();
            let first = composer.snapshot_draft(cx);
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

            composer.suspend(window, cx);
            let second = composer.snapshot_draft(cx);
            composer.restore_draft(first, window, cx);
            assert_eq!(composer.request(cx).unwrap(), opening);
            composer.restore_draft(second, window, cx);
            assert_eq!(composer.request(cx).unwrap(), draft);
            assert!(!composer.is_model_retry());

            composer.set_workspace(None, cx);
            let detached = composer.snapshot_draft(cx);
            composer.set_workspace(Some("/project/saved".into()), cx);
            composer.restore_draft(detached, window, cx);
            assert!(composer.workspace_root().is_none());
            assert!(composer.has_draft(cx));
            assert!(
                composer.request(cx).is_none(),
                "review needs the project reattached"
            );
        })
        .unwrap();
}
