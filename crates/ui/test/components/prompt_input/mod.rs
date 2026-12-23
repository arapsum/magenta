use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use gpui_kit::{TestAppContext, size};
use magenta_core::{
    AgentToolPolicy, CommandCatalog, CommandDescriptor, CommandId, CommandPromptRequirement,
    ConversationMode, EffortLevel, GenerationConfig, GenerationLimits, GenerationPreference,
    GenerationSettings, ModelDescriptor, ProviderId, StaticCommandCatalog,
};

use super::{
    AgentCapability, PromptComposer, PromptComposerEvent, SubmissionState, is_supported_image,
};

mod drafts;
mod instructions;
mod library;
mod model_picker;
mod quotes;
mod text_files;

fn model(id: &str, default_effort: EffortLevel) -> ModelDescriptor {
    ModelDescriptor {
        provider: magenta_core::ProviderId::new("openai"),
        id: magenta_core::ModelId::new(id),
        display_name: id.to_owned(),
        description: None,
        priority: 0,
        default_effort,
        supported_efforts: EffortLevel::ALL.to_vec(),
        limits: GenerationLimits::default(),
    }
}

fn preference(provider: &str, model: &str, effort: EffortLevel) -> GenerationPreference {
    GenerationPreference::new(
        magenta_core::ProviderId::new(provider),
        magenta_core::ModelId::new(model),
        effort,
    )
}

fn command_catalog() -> Arc<dyn CommandCatalog> {
    Arc::new(StaticCommandCatalog::new(HashMap::from([(
        ProviderId::new("openai"),
        vec![
            CommandDescriptor {
                id: CommandId::new("review"),
                label: "Review".to_owned(),
                description: "Review changes".to_owned(),
                supported_modes: vec![ConversationMode::Agent],
                prompt_requirement: CommandPromptRequirement::Optional {
                    fallback_prompt: "Review changes".into(),
                },
                response_instructions: String::new(),
                agent_tool_policy: AgentToolPolicy::ReadOnly,
            },
            CommandDescriptor {
                id: CommandId::new("plan"),
                label: "Plan".to_owned(),
                description: "Create an implementation plan".to_owned(),
                supported_modes: vec![ConversationMode::Agent],
                prompt_requirement: CommandPromptRequirement::Required,
                response_instructions: "Use plan sections".to_owned(),
                agent_tool_policy: AgentToolPolicy::ReadOnly,
            },
        ],
    )])))
}

#[gpui_kit::test]
fn cancel_is_emitted_only_while_a_response_is_generating(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    let cancellations = Rc::new(RefCell::new(0));
    let observed = Rc::clone(&cancellations);

    let subscription = window
        .update(cx, |composer, _, cx| {
            let subscription = cx.subscribe(&cx.entity(), move |_, _, event, _| {
                if matches!(event, PromptComposerEvent::Cancel) {
                    *observed.borrow_mut() += 1;
                }
            });
            composer.cancel(cx);
            composer.set_generating(true, cx);
            composer.cancel(cx);
            subscription
        })
        .expect("the composer test window should remain open");

    cx.run_until_parked();
    assert_eq!(*cancellations.borrow(), 1);
    drop(subscription);
}

#[gpui_kit::test]
fn pending_storage_blocks_submit_and_preserves_newer_draft(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(900.), gpui_kit::px(640.)),
        PromptComposer::new,
    );
    window
        .update(cx, |composer, window, cx| {
            composer.set_models(vec![model("model", EffortLevel::Medium)], cx);
            composer
                .input
                .update(cx, |input, cx| input.set_value("First draft", window, cx));
            let submitted = composer.request(cx).unwrap();
            composer.set_storage_ready(false, cx);
            assert!(composer.request(cx).is_none());
            composer
                .input
                .update(cx, |input, cx| input.set_value("Newer draft", window, cx));
            composer.clear_submitted(&submitted, window, cx);
            assert_eq!(composer.input.read(cx).value().as_ref(), "Newer draft");
            composer.set_storage_ready(true, cx);
            let submitted = composer.request(cx).unwrap();
            composer.clear_submitted(&submitted, window, cx);
            assert!(composer.input.read(cx).value().is_empty());
        })
        .unwrap();
}

#[test]
fn supported_image_extensions_are_case_insensitive() {
    assert!(is_supported_image(std::path::Path::new("reference.PNG")));
    assert!(is_supported_image(std::path::Path::new("reference.jpeg")));
    assert!(is_supported_image(std::path::Path::new("reference.WebP")));
    assert!(!is_supported_image(std::path::Path::new("reference.gif")));
    assert!(!is_supported_image(std::path::Path::new("reference")));
}

#[gpui_kit::test]
fn new_draft_uses_configured_defaults_for_the_attached_project(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    let chat = model("chat-model", EffortLevel::Medium);
    let work = model("work-model", EffortLevel::High);
    let settings = GenerationSettings {
        chat: Some(preference("openai", "chat-model", EffortLevel::Low)),
        work: Some(preference("openai", "work-model", EffortLevel::High)),
    };

    window
        .update(cx, |composer, _, cx| {
            composer.set_models(vec![chat.clone(), work.clone()], cx);
            composer.set_generation_settings(settings.clone(), cx);
            assert_eq!(
                composer.model.as_ref().map(|model| model.id.0.as_str()),
                Some("chat-model")
            );

            composer.set_agent_capability(AgentCapability::Commands, cx);
            composer.set_workspace(Some(std::env::temp_dir()), cx);
            assert_eq!(
                composer.model.as_ref().map(|model| model.id.0.as_str()),
                Some("work-model")
            );
            assert_eq!(composer.effort, Some(EffortLevel::High));

            composer.set_workspace(None, cx);
            assert_eq!(
                composer.model.as_ref().map(|model| model.id.0.as_str()),
                Some("chat-model")
            );
            assert_eq!(composer.effort, Some(EffortLevel::Low));
        })
        .expect("the composer test window should remain open");
}

#[gpui_kit::test]
fn manual_selection_survives_project_changes_until_a_new_chat(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    let chat = model("chat-model", EffortLevel::Medium);
    let work = model("work-model", EffortLevel::High);
    let settings = GenerationSettings {
        chat: Some(preference("openai", "chat-model", EffortLevel::Medium)),
        work: Some(preference("openai", "work-model", EffortLevel::High)),
    };

    window
        .update(cx, |composer, _, cx| {
            composer.set_models(vec![chat.clone(), work.clone()], cx);
            composer.set_generation_settings(settings, cx);
            composer.set_agent_capability(AgentCapability::Commands, cx);
            composer.select_model(chat.clone(), cx);
            composer.select_effort(EffortLevel::Low, cx);
            composer.set_workspace(Some(std::env::temp_dir()), cx);
            assert_eq!(composer.model.as_ref(), Some(&chat));
            assert_eq!(composer.effort, Some(EffortLevel::Low));
            composer.set_workspace(None, cx);

            assert_eq!(
                composer.model.as_ref().map(|model| model.id.0.as_str()),
                Some("chat-model")
            );
            assert_eq!(composer.effort, Some(EffortLevel::Low));

            composer.select_automatic(cx);
            assert_eq!(composer.effort, Some(EffortLevel::Medium));
        })
        .expect("the composer test window should remain open");
}

#[gpui_kit::test]
fn persisted_configuration_keeps_limits_and_shows_missing_models(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    let live = model("live-model", EffortLevel::Medium);
    let limits = GenerationLimits {
        context_window_tokens: 42_000,
        max_output_tokens: 2_000,
    };

    window
        .update(cx, |composer, window, cx| {
            composer.set_models(vec![live.clone()], cx);
            composer
                .input
                .update(cx, |input, cx| input.set_value("Stored", window, cx));
            composer.set_configuration(
                &GenerationConfig::new(live.provider.clone(), live.id.clone(), EffortLevel::High)
                    .with_limits(limits),
                cx,
            );
            let request = composer
                .request(cx)
                .expect("stored configuration should submit");
            assert_eq!(request.generation.limits, limits);

            composer.set_configuration(
                &GenerationConfig::new(
                    magenta_core::ProviderId::new("openai"),
                    magenta_core::ModelId::new("missing-model"),
                    EffortLevel::High,
                ),
                cx,
            );
            assert_eq!(
                composer.model.as_ref().map(|model| model.id.0.as_str()),
                Some("missing-model")
            );
            assert!(!composer.active_model_available());
            assert!(composer.request(cx).is_none());

            composer.set_models(Vec::new(), cx);
            assert_eq!(
                composer.model.as_ref().map(|model| model.id.0.as_str()),
                Some("missing-model")
            );

            composer.clear_models(cx);
            assert_eq!(
                composer.model.as_ref().map(|model| model.id.0.as_str()),
                Some("missing-model")
            );
        })
        .expect("the composer test window should remain open");
}

#[gpui_kit::test]
fn attaching_and_detaching_keeps_one_draft_with_images(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    window
        .update(cx, |composer, window, cx| {
            composer.set_agent_capability(AgentCapability::Files, cx);
            composer.set_models(vec![model("example", EffortLevel::High)], cx);
            composer
                .input
                .update(cx, |input, cx| input.set_value("Explain this", window, cx));
            composer
                .attachments
                .push(super::state::ReferenceImage::new("reference.png".into()));
            let original = composer.request(cx).unwrap();
            assert!(original.workspace_root.is_none());
            let root = std::env::temp_dir();
            composer.set_workspace(Some(root.clone()), cx);
            let attached = composer.request(cx).unwrap();
            assert_eq!(attached.workspace_root, Some(root));
            assert_eq!(attached.prompt, original.prompt);
            assert_eq!(attached.attachments, original.attachments);
            composer.set_agent_capability(AgentCapability::Unavailable, cx);
            assert!(composer.request(cx).is_none());
            composer.set_workspace(None, cx);
            assert_eq!(composer.request(cx).unwrap(), original);
        })
        .unwrap();
}

#[gpui_kit::test]
fn project_controls_allow_detaching_only_while_idle(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(460.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    let events = Rc::new(RefCell::new(0));
    let observed = events.clone();
    let _subscription = window
        .update(cx, |composer, _, cx| {
            composer.set_agent_capability(AgentCapability::Files, cx);
            composer.set_workspace(
                Some("/project/with-a-very-long-name-for-narrow-windows".into()),
                cx,
            );
            let subscription = cx.subscribe(&cx.entity(), move |_, _, event, _| {
                if matches!(event, PromptComposerEvent::WorkspaceChanged(None)) {
                    *observed.borrow_mut() += 1;
                }
            });
            composer.set_submission_state(SubmissionState::Blocked, cx);
            composer.detach_project(cx);
            composer.set_submission_state(SubmissionState::Ready, cx);
            subscription
        })
        .unwrap();
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    assert_eq!(*events.borrow(), 0);
    assert!(visual.debug_bounds("prompt-workspace").is_some());
    let surface = visual.debug_bounds("prompt-composer-surface").unwrap();
    let row = visual.debug_bounds("project-tool-row").unwrap();
    for id in [
        "prompt-detach-project",
        "prompt-open-files",
        "prompt-open-changes",
    ] {
        let control = visual.debug_bounds(id).unwrap();
        assert!(control.left() >= surface.left() && control.right() <= surface.right());
        assert!(control.top() >= row.top() && control.bottom() <= surface.bottom());
    }
    let button = visual.debug_bounds("prompt-detach-project").unwrap();
    visual.simulate_click(button.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
    assert_eq!(*events.borrow(), 1);
}

#[gpui_kit::test]
fn chat_add_menu_uses_the_full_composer_surface(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let trigger = visual
        .debug_bounds("prompt-add-menu-trigger")
        .expect("the add menu trigger should be visible");
    visual.simulate_click(trigger.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();

    let surface = visual
        .debug_bounds("prompt-add-menu-surface")
        .expect("the composer should open the rich add menu");
    assert!(surface.size.width >= gpui_kit::px(300.));
}

#[gpui_kit::test]
fn active_chat_thread_uses_the_reading_column_width(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(960.), gpui_kit::px(420.)),
        PromptComposer::new,
    );

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let new_chat_width = visual
        .debug_bounds("prompt-composer-surface")
        .expect("the new-chat composer should be visible")
        .size
        .width;

    window
        .update(cx, |composer, _, cx| composer.set_thread_active(true, cx))
        .expect("the composer test window should remain open");
    visual.run_until_parked();
    let thread_width = visual
        .debug_bounds("prompt-composer-surface")
        .expect("the thread composer should be visible")
        .size
        .width;

    assert_eq!(new_chat_width, gpui_kit::px(660.));
    assert_eq!(thread_width, gpui_kit::px(736.));
}

#[gpui_kit::test]
fn typing_keeps_the_model_picker_below_the_input_without_moving_it(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let empty = visual.debug_bounds("prompt-composer-surface").unwrap();
    let picker = visual.debug_bounds("prompt-model-selector").unwrap();
    let editor = visual.debug_bounds("prompt-input-content").unwrap();
    assert!(picker.top() >= editor.bottom());

    window
        .update(cx, |composer, window, cx| {
            composer.input.update(cx, |input, cx| {
                input.set_value(
                    "How does package management work in C programming language?",
                    window,
                    cx,
                );
            });
        })
        .expect("the composer test window should remain open");
    visual.run_until_parked();

    let expanded = visual
        .debug_bounds("prompt-composer-surface")
        .expect("the expanded composer should be visible");
    let input = visual
        .debug_bounds("prompt-input-content")
        .expect("the prompt input should be visible");
    let selector = visual
        .debug_bounds("prompt-model-selector")
        .expect("the model selector should be visible");

    assert_eq!(expanded, empty);
    assert_eq!(selector, picker);
    assert!(selector.top() >= input.bottom());

    window
        .update(cx, |composer, window, cx| {
            composer.input.update(cx, |input, cx| {
                input.set_value("Line one\nTwo\nThree\nFour\nFive", window, cx);
            });
        })
        .unwrap();
    visual.run_until_parked();
    let tall = visual.debug_bounds("prompt-composer-surface").unwrap();
    assert!(tall.size.height > empty.size.height);
    assert!(
        visual.debug_bounds("prompt-model-selector").unwrap().top()
            >= visual
                .debug_bounds("prompt-input-content")
                .unwrap()
                .bottom()
    );
}

#[gpui_kit::test]
fn composer_requires_content_model_and_effort(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );

    window
        .update(cx, |composer, window, cx| {
            assert!(!composer.is_ready(cx));
            composer
                .input
                .update(cx, |input, cx| input.set_value("   ", window, cx));
            let model = model("gpt-5.4", EffortLevel::Medium);
            composer.set_models(vec![model.clone()], cx);
            composer.select_model(model, cx);
            composer.select_effort(EffortLevel::Medium, cx);
            assert!(!composer.is_ready(cx));
            composer.input.update(cx, |input, cx| {
                input.set_value("A luminous glass sphere", window, cx);
            });
            assert!(composer.is_ready(cx));
        })
        .expect("the composer test window should remain open");
}

#[gpui_kit::test]
fn project_submission_recovers_when_storage_is_ready(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );

    window
        .update(cx, |composer, window, cx| {
            composer.set_agent_capability(AgentCapability::Commands, cx);
            composer.set_storage_ready(true, cx);
            composer.set_models(vec![model("gpt-5.4", EffortLevel::Medium)], cx);
            composer.set_workspace(Some(std::env::temp_dir()), cx);
            composer.input.update(cx, |input, cx| {
                input.set_value("Create a workspace", window, cx);
            });

            assert!(composer.is_ready(cx));

            composer.set_submission_state(SubmissionState::Blocked, cx);
            assert!(!composer.is_ready(cx));
            assert_ne!(
                composer.submission_blocker(cx),
                Some("Add a message before sending")
            );

            composer.set_submission_state(SubmissionState::Preparing, cx);
            assert_eq!(composer.submission_blocker(cx), Some("Preparing project…"));
            assert!(composer.request(cx).is_none());

            composer.set_submission_state(SubmissionState::Ready, cx);
            assert!(composer.is_ready(cx));
        })
        .expect("the project composer test window should remain open");
}

#[gpui_kit::test]
fn request_trims_prompt_and_preserves_configuration(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );

    window
        .update(cx, |composer, window, cx| {
            composer.input.update(cx, |input, cx| {
                input.set_value("  A quiet cyan horizon  ", window, cx);
            });
            let model = model("gpt-5.4", EffortLevel::High);
            composer.set_models(vec![model.clone()], cx);
            composer.select_model(model, cx);
            composer.select_effort(EffortLevel::High, cx);

            let request = composer.request(cx).expect("the request should be ready");
            assert_eq!(request.prompt.as_ref(), "A quiet cyan horizon");
            assert_eq!(
                request.generation.provider,
                magenta_core::ProviderId::new("openai")
            );
            assert_eq!(
                request.generation.model,
                magenta_core::ModelId::new("gpt-5.4")
            );
            assert_eq!(request.generation.effort, EffortLevel::High);
            assert_eq!(request.attachments, Vec::<std::path::PathBuf>::new());
        })
        .expect("the composer test window should remain open");
}

#[gpui_kit::test]
fn project_commands_keep_the_subject_until_a_project_is_attached(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );

    window
        .update(cx, |composer, window, cx| {
            composer.set_agent_capability(AgentCapability::Files, cx);
            composer.set_command_catalog(command_catalog(), cx);
            composer.set_models(vec![model("example", EffortLevel::High)], cx);
            composer.input.update(cx, |input, cx| {
                input.set_value("/plan refactor storage", window, cx);
            });
            composer.sync_command_input(window, cx);

            assert_eq!(composer.selected_command, Some(CommandId::new("plan")));
            assert_eq!(composer.input.read(cx).value().as_ref(), "refactor storage");
            assert!(composer.request(cx).is_none());
            composer.set_workspace(Some(std::env::temp_dir()), cx);
            assert!(composer.request(cx).is_some());
            composer.set_workspace(None, cx);
            assert!(composer.request(cx).is_none());
            composer.set_workspace(Some(std::env::temp_dir()), cx);
            assert_eq!(composer.selected_command, Some(CommandId::new("plan")));
            assert_eq!(composer.input.read(cx).value().as_ref(), "refactor storage");
            composer.remove_selected_command(window, cx);
            composer.select_command_by_id("plan", window, cx);
            assert_eq!(composer.input.read(cx).value().as_ref(), "refactor storage");
            composer.clear_after_submit(window, cx);
            composer.select_command_by_id("review", window, cx);
            assert_eq!(
                composer.request(cx).unwrap().command_id,
                Some(CommandId::new("review"))
            );
        })
        .expect("the command composer test window should remain open");
}

#[test]
fn model_options_round_trip_through_core_generation_configuration() {
    let model = model("gpt-5.4", EffortLevel::Medium);
    let configuration =
        GenerationConfig::new(model.provider.clone(), model.id, EffortLevel::Medium);

    assert_eq!(
        configuration.provider,
        magenta_core::ProviderId::new("openai")
    );
    assert_eq!(configuration.model, magenta_core::ModelId::new("gpt-5.4"));
    assert_eq!(configuration.effort, EffortLevel::Medium);
}

#[gpui_kit::test]
fn selecting_a_model_uses_only_its_advertised_efforts(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    let openai = ModelDescriptor {
        supported_efforts: vec![EffortLevel::Low, EffortLevel::Medium, EffortLevel::XHigh],
        default_effort: EffortLevel::XHigh,
        ..model("gpt-5.6-luna", EffortLevel::Medium)
    };
    let gemini_effort = EffortLevel::from_wire("thinking_budget").unwrap();
    let gemini = ModelDescriptor {
        provider: magenta_core::ProviderId::new("gemini"),
        id: magenta_core::ModelId::new("gemini-2.5-pro"),
        display_name: "Gemini Pro".to_owned(),
        description: None,
        priority: 0,
        default_effort: gemini_effort.clone(),
        supported_efforts: vec![gemini_effort.clone()],
        limits: GenerationLimits::default(),
    };

    window
        .update(cx, |composer, _, cx| {
            composer.set_models(vec![openai.clone(), gemini.clone()], cx);
            composer.select_model(openai, cx);
            composer.select_effort(EffortLevel::XHigh, cx);
            assert_eq!(composer.effort, Some(EffortLevel::XHigh));
            composer.select_model(gemini, cx);
            assert_eq!(composer.effort, Some(gemini_effort));
        })
        .expect("the composer test window should remain open");
}

#[gpui_kit::test]
fn model_and_effort_picker_opens_as_one_surface(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );

    window
        .update(cx, |composer, _, cx| {
            composer.set_models(
                vec![
                    model("gpt-5.5", EffortLevel::Medium),
                    model("gpt-5.6-luna", EffortLevel::High),
                ],
                cx,
            );
        })
        .expect("the composer test window should remain open");

    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let trigger = visual
        .debug_bounds("prompt-model-selector")
        .expect("the combined selector should be visible");
    visual.simulate_click(trigger.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();

    assert!(visual.debug_bounds("prompt-model-picker-surface").is_some());
}

#[gpui_kit::test]
fn core_configuration_restores_the_composer_selection(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );
    let configuration = GenerationConfig::new(
        magenta_core::ProviderId::new("openai"),
        magenta_core::ModelId::new("gpt-5.4"),
        EffortLevel::High,
    );

    window
        .update(cx, |composer, _, cx| {
            composer.set_models(vec![model("gpt-5.4", EffortLevel::Medium)], cx);
            composer.set_configuration(&configuration, cx);
            assert_eq!(
                composer.model.as_ref().map(|model| &model.id),
                Some(&configuration.model)
            );
            assert_eq!(composer.effort, Some(EffortLevel::High));
        })
        .expect("the composer test window should remain open");
}

#[gpui_kit::test]
fn shift_enter_pairs_a_fence_and_keeps_the_caret_in_the_code_body(cx: &mut TestAppContext) {
    cx.update(gpui_kit::init);
    let window = cx.open_window(
        size(gpui_kit::px(720.), gpui_kit::px(420.)),
        PromptComposer::new,
    );

    window
        .update(cx, |composer, window, cx| {
            let opening = "```rust\n";
            composer.input.update(cx, |input, cx| {
                input.set_value(opening, window, cx);
                input.set_selected_range(opening.len()..opening.len(), cx);
            });
            composer.handle_shift_enter(window, cx);
            let input = composer.input.read(cx);
            assert_eq!(input.value().as_ref(), "```rust\n\n```");
            assert_eq!(input.cursor(), opening.len());
        })
        .expect("the composer test window should remain open");
}
