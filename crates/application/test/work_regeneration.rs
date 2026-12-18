use std::{
    io,
    path::PathBuf,
    sync::{Arc, Mutex},
};

use futures_util::StreamExt as _;
use magenta_application::{RegenerateMessageInput, RunWorkspaceAgent};
use magenta_core::{
    AgentProvider, AgentProviderEvent, AgentProviderStream, AgentRequest, AgentResumeRequest,
    BeginTurn, ConversationMode, ConversationStore, EffortLevel, FinishReason, GenerationConfig,
    GenerationOutcome, MessageStatus, ModelId, ProviderId, WorkspaceAccess, WorkspaceError,
    WorkspaceFuture, WorkspaceMutation, WorkspaceOperation, WorkspacePreview,
};
use magenta_storage::SqliteConversationStore;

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
    use magenta_application::{AgentSendTarget, RunWorkspaceAgentInput};
    use magenta_core::AttachmentDraft;
    use magenta_storage::TursoAppStore;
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
            .execute(RunWorkspaceAgentInput {
                target: AgentSendTarget::New,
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
                workspace_root: dir.path().to_path_buf(),
            })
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
fn replaying_an_earlier_question_cannot_gain_tools_when_a_project_is_attached() {
    use magenta_application::{RetryMessageError, RetryWorkspaceAgentInput};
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
