use std::{
    io,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use futures_util::StreamExt as _;
use magenta_application::{
    ProjectCatalog, ProjectExcerptError, ProjectTurnContext, RegenerateMessageInput,
    RetryMessageError, RetryWorkspaceAgentInput, RunWorkspaceAgent, SendMessageError,
    SendMessageInput, SendTarget,
};
use magenta_core::{
    AgentProvider, AgentProviderEvent, AgentProviderStream, AgentRequest, AgentResumeRequest,
    BeginTurn, ConversationMode, ConversationStore, EffortLevel, FinishReason, GenerationConfig,
    GenerationOutcome, MessageStatus, ModelId, ProviderId, WorkspaceAccess, WorkspaceError,
    WorkspaceFuture, WorkspaceMutation, WorkspaceOperation, WorkspacePreview,
};
use magenta_storage::{SqliteConversationStore, TursoAppStore};

mod project_startup;

#[derive(Default)]
struct RecordingAgent(Mutex<Vec<AgentRequest>>);

impl AgentProvider for RecordingAgent {
    fn start(&self, request: AgentRequest) -> AgentProviderStream {
        self.0.lock().unwrap().push(request);
        Box::pin(futures_util::stream::iter([Ok(
            AgentProviderEvent::Completed(GenerationOutcome::new(FinishReason::Stop, None)),
        )]))
    }

    fn resume(&self, _: AgentResumeRequest) -> AgentProviderStream {
        Box::pin(futures_util::stream::empty())
    }
}

struct UnusedWorkspace;

impl WorkspaceAccess for UnusedWorkspace {
    fn prepare(
        &self,
        _: PathBuf,
        _: WorkspaceOperation,
        _: bool,
    ) -> WorkspaceFuture<WorkspacePreview> {
        Box::pin(async { Err(WorkspaceError::new(io::Error::other("unused"))) })
    }

    fn commit(&self, _: PathBuf, _: WorkspaceMutation) -> WorkspaceFuture<String> {
        Box::pin(async { Err(WorkspaceError::new(io::Error::other("unused"))) })
    }
}

#[test]
fn work_regeneration_uses_agent_tools_and_can_finalize() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("workspace");
        std::fs::create_dir(&root).unwrap();
        let store = Arc::new(SqliteConversationStore::new(
            directory.path().join("history.db"),
        ));
        store.initialize().await.unwrap();
        let pending = store
            .begin_turn(BeginTurn {
                conversation_id: None,
                title: "Work".into(),
                title_pending: false,
                prompt: "Create HelloExpress".into(),
                command_id: None,
                attachments: Vec::new(),
                generation: GenerationConfig::new(
                    ProviderId::new("test"),
                    ModelId::new("test-model"),
                    EffortLevel::Medium,
                ),
                mode: ConversationMode::Agent,
                workspace_root: Some(root),
                request_overhead_tokens: 0,
            })
            .await
            .unwrap();
        let conversation_id = pending.conversation.id;
        let mut first = pending.assistant_message;
        first.status = MessageStatus::Complete;
        first.content = "Original answer".into();
        store.finalize(first.clone()).await.unwrap();

        let provider = Arc::new(RecordingAgent::default());
        let agent = RunWorkspaceAgent::new(
            provider.clone(),
            store.clone(),
            Arc::new(UnusedWorkspace),
            None,
        );
        let mut replacement = agent
            .regenerate(RegenerateMessageInput {
                conversation_id,
                target_message_id: first.id,
            })
            .await
            .unwrap();
        assert_eq!(replacement.assistant_message.id, first.id);
        while replacement.stream.next().await.is_some() {}
        {
            let requests = provider.0.lock().unwrap();
            assert_eq!(requests.len(), 1);
            assert!(
                requests[0]
                    .tools
                    .iter()
                    .any(|tool| tool.name == "create_directory")
            );
            assert!(
                !requests[0]
                    .tools
                    .iter()
                    .any(|tool| tool.name == "run_command")
            );
            drop(requests);
        }

        replacement.assistant_message.status = MessageStatus::Complete;
        replacement.assistant_message.content = "Replacement answer".into();
        store.finalize(replacement.assistant_message).await.unwrap();
    });
}

#[test]
fn project_turns_accept_an_image_without_text_and_keep_the_managed_copy() {
    use magenta_core::AttachmentDraft;
    const PNG: &[u8] = &[
        0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1f,
        0x15, 0xc4, 0x89, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x44, 0x41, 0x54, 0x08, 0x99, 0x63, 0xf8,
        0xcf, 0xc0, 0xf0, 0x1f, 0x00, 0x05, 0x00, 0x01, 0xff, 0x89, 0x99, 0x3d, 0x1d, 0x00, 0x00,
        0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
    ];

    smol::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("diagram.png");
        std::fs::write(&source, PNG).unwrap();
        let store = Arc::new(TursoAppStore::new(dir.path().join("history.db")));
        store.initialize().await.unwrap();
        let provider = Arc::new(RecordingAgent::default());
        let agent = RunWorkspaceAgent::new(
            provider.clone(),
            store.clone(),
            Arc::new(UnusedWorkspace),
            None,
        );
        let mut turn = agent
            .execute(
                SendMessageInput {
                    target: SendTarget::New,
                    prompt: String::new(),
                    attachments: vec![AttachmentDraft {
                        name: "diagram.png".into(),
                        source_path: source.clone(),
                    }],
                    command_id: None,
                    generation: GenerationConfig::new(
                        ProviderId::new("test"),
                        ModelId::new("model"),
                        EffortLevel::Medium,
                    ),
                },
                dir.path().to_path_buf(),
            )
            .await
            .unwrap();
        std::fs::remove_file(source).unwrap();
        assert_eq!(turn.conversation.title, "Image: diagram.png");
        while let Some(event) = turn.stream.next().await {
            event.unwrap();
        }
        let stored = store.load(turn.conversation.id).await.unwrap();
        let images = &stored.page.messages[0].message.attachments;
        assert!(images[0].managed);
        assert_eq!(std::fs::read(&images[0].path).unwrap(), PNG);
        assert_eq!(
            &provider.0.lock().unwrap()[0].messages[0].attachments,
            images
        );
    });
}

struct UnexpectedIndex;

impl magenta_core::CodeIndexMaintainer for UnexpectedIndex {
    fn refresh(&self, _: PathBuf) -> magenta_core::AgentDataFuture<magenta_core::CodeIndexReport> {
        panic!("replaying an unrelated answer must not index the new project")
    }
}

#[test]
fn changed_or_out_of_scope_excerpts_block_submission_before_persistence() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let other_root = root.join("other-project");
        std::fs::create_dir(&other_root).unwrap();
        let store = Arc::new(SqliteConversationStore::new(root.join("history.db")));
        store.initialize().await.unwrap();
        let workspace = Arc::new(magenta_workspace::LocalWorkspace);
        let catalog = ProjectCatalog::new(store.clone(), workspace.clone());
        let provider = Arc::new(RecordingAgent::default());
        let agent = RunWorkspaceAgent::new(provider.clone(), store.clone(), workspace, None);
        let source = "keep local\r\nsend this line\r\nkeep local too\r\n";
        std::fs::write(root.join("notes.txt"), source).unwrap();
        let excerpt = catalog
            .preview_excerpt(root.clone(), "notes.txt".into(), Some(2..=2), source)
            .await
            .unwrap();
        assert_eq!(excerpt.content(), "send this line\r\n");
        assert_eq!(excerpt.label(), "notes.txt:2–2");
        let excerpts = [excerpt];
        let context = || ProjectTurnContext {
            excerpts: &excerpts,
            catalog: Some(&catalog),
            instructions: Some("Use short sentences."),
        };
        assert!(matches!(
            agent
                .execute_with_context(project_input(), other_root, context())
                .await,
            Err(SendMessageError::ProjectContext(
                ProjectExcerptError::WrongProject
            ))
        ));
        std::fs::write(root.join("notes.txt"), format!("{source}modified\n")).unwrap();
        assert!(matches!(
            agent
                .execute_with_context(project_input(), root.clone(), context())
                .await,
            Err(SendMessageError::ProjectContext(
                ProjectExcerptError::Changed
            ))
        ));
        assert_eq!(store.summaries().await.unwrap(), vec![]);
        assert!(provider.0.lock().unwrap().is_empty());

        std::fs::write(root.join("notes.txt"), source).unwrap();
        let mut pending = agent
            .execute_with_context(project_input(), root, context())
            .await
            .unwrap();
        while let Some(event) = pending.stream.next().await {
            event.unwrap();
        }
        let request = &provider.0.lock().unwrap()[0];
        assert!(request.instructions.contains("Use short sentences."));
        assert!(!request.instructions.contains("send this line"));
        assert!(
            request.messages[0]
                .content
                .contains("Attached project data for this turn")
        );
        assert!(request.messages[0].content.contains("send this line\\r\\n"));
        assert!(!request.messages[0].content.contains("keep local"));
        assert_eq!(pending.user_message.content, "Explain this excerpt");
    });
}

#[cfg(unix)]
#[test]
fn retry_rejects_a_project_replaced_by_a_link_to_a_different_folder() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap().join("original");
        let other_root = root.with_file_name("elsewhere");
        std::fs::create_dir(&root).unwrap();
        std::fs::create_dir(&other_root).unwrap();
        let store = Arc::new(SqliteConversationStore::new(
            directory.path().join("history.db"),
        ));
        store.initialize().await.unwrap();
        let provider = Arc::new(RecordingAgent::default());
        let agent = RunWorkspaceAgent::new(
            provider.clone(),
            store.clone(),
            Arc::new(UnusedWorkspace),
            None,
        );
        let pending = agent.execute(project_input(), root.clone()).await.unwrap();
        let conversation_id = pending.conversation.id;
        let mut assistant = pending.assistant_message;
        assistant.status = MessageStatus::Failed;
        let target_message_id = assistant.id;
        store.finalize(assistant).await.unwrap();
        std::fs::remove_dir(&root).unwrap();
        std::os::unix::fs::symlink(&other_root, root).unwrap();

        let agent = agent.with_code_indexer(Arc::new(UnexpectedIndex));
        assert!(matches!(
            agent
                .retry(RetryWorkspaceAgentInput {
                    conversation_id,
                    target_message_id,
                    generation: project_input().generation,
                })
                .await,
            Err(RetryMessageError::WorkspaceUnavailable)
        ));
        assert!(provider.0.lock().unwrap().is_empty());
    });
}

fn project_input() -> SendMessageInput {
    SendMessageInput {
        target: SendTarget::New,
        prompt: "Explain this excerpt".to_owned(),
        command_id: None,
        attachments: Vec::new(),
        generation: GenerationConfig::new(
            ProviderId::new("test"),
            ModelId::new("model"),
            EffortLevel::Medium,
        ),
    }
}

#[test]
fn replaying_an_earlier_question_cannot_gain_tools_when_a_project_is_attached() {
    use magenta_core::StorageErrorKind;

    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = Arc::new(magenta_storage::TursoAppStore::new(
            directory.path().join("history.db"),
        ));
        store.initialize().await.unwrap();
        let generation = GenerationConfig::new(
            ProviderId::new("test"),
            ModelId::new("model"),
            EffortLevel::Medium,
        );
        let input = BeginTurn {
            conversation_id: None,
            title: "Question".into(),
            title_pending: false,
            prompt: "Explain a function".into(),
            command_id: None,
            attachments: Vec::new(),
            generation: generation.clone(),
            mode: ConversationMode::Chat,
            workspace_root: None,
            request_overhead_tokens: 0,
        };
        let first = store.begin_turn(input.clone()).await.unwrap();
        let conversation_id = first.conversation.id;
        let target_message_id = first.assistant_message.id;
        let mut failed = first.assistant_message;
        failed.status = MessageStatus::Failed;
        store.finalize(failed).await.unwrap();

        let second = store
            .begin_turn(BeginTurn {
                conversation_id: Some(conversation_id),
                mode: ConversationMode::Agent,
                workspace_root: Some(directory.path().to_path_buf()),
                prompt: "Now inspect my code".into(),
                ..input
            })
            .await
            .unwrap();
        let mut completed = second.assistant_message;
        completed.status = MessageStatus::Complete;
        store.finalize(completed).await.unwrap();

        let before = store.load(conversation_id).await.unwrap();
        let provider = Arc::new(RecordingAgent::default());
        let agent = RunWorkspaceAgent::new(
            provider.clone(),
            store.clone(),
            Arc::new(UnusedWorkspace),
            None,
        )
        .with_code_indexer(Arc::new(UnexpectedIndex));
        let retry = agent
            .retry(RetryWorkspaceAgentInput {
                conversation_id,
                target_message_id,
                generation,
            })
            .await;
        let regenerate = agent
            .regenerate(RegenerateMessageInput {
                conversation_id,
                target_message_id,
            })
            .await;
        for result in [retry, regenerate] {
            assert!(
                matches!(result, Err(RetryMessageError::Storage(error)) if error.kind == StorageErrorKind::ProjectChanged)
            );
        }
        assert!(provider.0.lock().unwrap().is_empty());
        assert_eq!(store.load(conversation_id).await.unwrap(), before);
    });
}

#[derive(Default)]
struct RecordingChat(Mutex<Vec<magenta_core::GenerationRequest>>);

impl magenta_core::ChatProvider for RecordingChat {
    fn stream(&self, request: magenta_core::GenerationRequest) -> magenta_core::GenerationStream {
        self.0.lock().unwrap().push(request);
        Box::pin(futures_util::stream::iter([Ok(
            magenta_core::GenerationEvent::Completed(GenerationOutcome::new(
                FinishReason::Stop,
                None,
            )),
        )]))
    }
}

fn assert_prior_answer(actual: &magenta_core::Message, expected: &magenta_core::Message) {
    // Trace timing can change independently of the saved answer.
    assert_eq!(actual.id, expected.id);
    assert_eq!(actual.content, expected.content);
    assert_eq!(actual.role, magenta_core::MessageRole::Assistant);
    assert_eq!(actual.status, MessageStatus::Complete);
}

async fn reopen_after_trace_writes(path: PathBuf) -> TursoAppStore {
    use std::time::{Duration, Instant};

    // The asynchronous trace writers retain the lock through their final writes.
    let store = TursoAppStore::new(path);
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        match store.initialize().await {
            Ok(()) => return store,
            Err(error)
                if error.kind == magenta_core::StorageErrorKind::Conflict
                    && Instant::now() < deadline =>
            {
                smol::Timer::after(Duration::from_millis(5)).await;
            }
            Err(error) => panic!("Could not reopen history: {error}"),
        }
    }
}

#[test]
fn one_conversation_keeps_its_context_across_attach_detach_and_reopen() {
    use magenta_application::{SendMessage, SendMessageInput, SendTarget};

    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.db");
        let root = directory.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let store = Arc::new(TursoAppStore::new(path.clone()));
        store.initialize().await.unwrap();
        let chat_provider = Arc::new(RecordingChat::default());
        let agent_provider = Arc::new(RecordingAgent::default());
        let chat = SendMessage::new(chat_provider.clone(), store.clone());
        let agent = RunWorkspaceAgent::new(
            agent_provider.clone(),
            store.clone(),
            Arc::new(UnusedWorkspace),
            None,
        );
        let input = |target, prompt: &str| SendMessageInput {
            target,
            prompt: prompt.into(),
            attachments: Vec::new(),
            command_id: None,
            generation: GenerationConfig::new(
                ProviderId::new("test"),
                ModelId::new("model"),
                EffortLevel::Medium,
            ),
        };

        let mut first = chat
            .execute(input(SendTarget::New, "What is a trait?"))
            .await
            .unwrap();
        while let Some(event) = first.stream.next().await {
            event.unwrap();
        }
        let id = first.conversation.id;
        let original = first.conversation;
        let mut answer = first.assistant_message;
        answer.content = "A shared interface.".into();
        answer.status = MessageStatus::Complete;
        store.finalize(answer.clone()).await.unwrap();
        let mut second = agent
            .execute(
                input(SendTarget::Existing(id), "Find an example here."),
                root.clone(),
            )
            .await
            .unwrap();
        while let Some(event) = second.stream.next().await {
            event.unwrap();
        }
        assert_prior_answer(&agent_provider.0.lock().unwrap()[0].messages[1], &answer);
        assert_eq!(second.conversation.workspace_root, Some(root));
        let mut example = second.assistant_message;
        example.content = "See src/lib.rs.".into();
        example.status = MessageStatus::Complete;
        store.finalize(example.clone()).await.unwrap();

        let mut third = chat
            .execute(input(SendTarget::Existing(id), "Explain that example."))
            .await
            .unwrap();
        while let Some(event) = third.stream.next().await {
            event.unwrap();
        }
        assert_eq!(third.conversation, original);
        assert_prior_answer(&chat_provider.0.lock().unwrap()[1].messages[3], &example);
        let mut explanation = third.assistant_message;
        explanation.status = MessageStatus::Complete;
        explanation.content = "It defines shared behavior.".into();
        store.finalize(explanation).await.unwrap();
        drop((
            first.stream,
            second.stream,
            third.stream,
            agent,
            chat,
            store,
        ));

        let reopened = reopen_after_trace_writes(path).await;
        let saved = reopened.load(id).await.unwrap();
        assert_eq!(saved.conversation, original);
        assert_eq!(saved.page.messages.len(), 6);
        assert_prior_answer(&saved.page.messages[1].message, &answer);
        assert_prior_answer(&saved.page.messages[3].message, &example);
        assert_eq!(reopened.summaries().await.unwrap().len(), 1);
    });
}

fn review_commands(policy: magenta_core::AgentToolPolicy) -> Arc<dyn magenta_core::CommandCatalog> {
    let review = magenta_core::CommandDescriptor {
        id: magenta_core::CommandId::new("review"),
        label: "Review".into(),
        description: "Inspect changes".into(),
        supported_modes: vec![ConversationMode::Agent],
        prompt_requirement: magenta_core::CommandPromptRequirement::Required,
        response_instructions: "Inspect only".into(),
        agent_tool_policy: policy,
    };
    Arc::new(magenta_core::StaticCommandCatalog::new(
        [(ProviderId::new("test"), vec![review])].into(),
    ))
}

#[test]
fn project_tasks_check_registration_and_read_only_policy_before_every_run() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        let store = Arc::new(SqliteConversationStore::new(root.join("tasks.db")));
        store.initialize().await.unwrap();
        let workspace = Arc::new(magenta_workspace::LocalWorkspace);
        let projects = ProjectCatalog::new(store.clone(), workspace.clone());
        let provider = Arc::new(RecordingAgent::default());
        let agent = RunWorkspaceAgent::new(provider.clone(), store.clone(), workspace, None)
            .with_project_catalog(projects.clone())
            .with_command_catalog(review_commands(magenta_core::AgentToolPolicy::ReadOnly));
        let task = || SendMessageInput {
            target: SendTarget::Task("Check release".into()),
            command_id: Some(magenta_core::CommandId::new("review")),
            ..project_input()
        };

        assert!(agent.execute(task(), root.clone()).await.is_err());
        projects.add(root.clone()).await.unwrap();
        let unsafe_catalog = agent
            .clone()
            .with_command_catalog(review_commands(magenta_core::AgentToolPolicy::Standard));
        assert!(unsafe_catalog.execute(task(), root.clone()).await.is_err());
        assert_eq!(store.summaries().await.unwrap().len(), 0);
        let mut pending = agent.execute(task(), root.clone()).await.unwrap();
        while let Some(event) = pending.stream.next().await {
            event.unwrap();
        }
        let mut answer = pending.assistant_message;
        answer.status = MessageStatus::Complete;
        answer.content = "Reviewed".to_owned();
        store.finalize(answer.clone()).await.unwrap();
        projects.forget(root.clone()).await.unwrap();
        assert!(agent.execute(task(), root).await.is_err());
        assert!(matches!(
            agent
                .regenerate(RegenerateMessageInput {
                    conversation_id: pending.conversation.id,
                    target_message_id: answer.id,
                })
                .await,
            Err(RetryMessageError::WorkspaceUnavailable)
        ));
        let requests = provider.0.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(
            requests[0]
                .tools
                .iter()
                .any(|tool| tool.name == "read_file")
        );
        assert!(
            requests[0]
                .tools
                .iter()
                .all(|tool| !tool.mutating && tool.name != "run_command")
        );
        drop(requests);
    });
}
