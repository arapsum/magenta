use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

use futures_util::{FutureExt as _, StreamExt as _};
use magenta_application::{
    RecoveredWorkspaceReview, RunWorkspaceAgent, SendMessageInput, SendTarget,
};
use magenta_core::{
    AgentApprovalDecision, AgentContinuation, AgentProvider, AgentProviderEvent,
    AgentProviderStream, AgentRequest, AgentResumeRequest, AgentRunEvent, AgentSessionState,
    AgentSessionStore, AgentToolCall, ConversationId, ConversationStore, EffortLevel, FinishReason,
    GenerationConfig, GenerationOutcome, MessageId, MessageStatus, ModelId, ProviderId,
    WorkspaceChangeState,
};
use magenta_storage::{TursoAgentDatabase, TursoAppStore};
use magenta_workspace::AgentFsWorkspace;
use tempfile::TempDir;

const CHILD_DIRECTORY: &str = "MAGENTA_RECOVERY_TEST_DIRECTORY";
const CHILD_CHECKPOINT: &str = "MAGENTA_RECOVERY_TEST_CHECKPOINT";
const CRASH_EXIT: i32 = 83;
const ORIGINAL: &str = "original\n";
const EDITED: &str = "edited by the agent\n";
const CREATED: &str = "created by the agent\n";
const RESPONSE: &str = "The changes are ready for review.";
const OWNER_QUESTION: &str = "Should I update the integration notes as well?";

#[test]
fn interrupted_run_recovers_on_the_original_assistant_and_applies_once() {
    let fixture = CrashFixture::new(Checkpoint::Running);
    smol::block_on(async {
        let host = TestHost::open(fixture.directory.path(), NoReplay).await;
        let review = fixture.recover(&host, MessageStatus::Stopped).await;
        assert!(
            review
                .controller
                .is_workspace_review_for(fixture.assistant_id)
        );
        assert!(
            !review
                .controller
                .decide("create", AgentApprovalDecision::Approve)
        );
        assert_eq!(
            review.controller.recovered_workspace_paths().as_deref(),
            Some(["existing.txt".to_owned(), "new.txt".to_owned()].as_slice()),
        );
        assert_host_files(&fixture.root(), ORIGINAL, None);

        assert_eq!(
            review.controller.apply_workspace_changes().await.unwrap(),
            ["existing.txt", "new.txt"],
        );
        assert!(!review.controller.has_pending_workspace_review());
        assert!(review.controller.apply_workspace_changes().await.is_err());
        assert_host_files(&fixture.root(), EDITED, Some(CREATED));
        drop(review);
        drop(host);

        fixture.assert_resolved(AgentSessionState::Applied).await;
        assert_host_files(&fixture.root(), EDITED, Some(CREATED));
    });
}

#[test]
fn owner_question_restart_recovers_the_staged_edits_without_resuming_the_run() {
    let fixture = CrashFixture::new(Checkpoint::OwnerQuestion);
    smol::block_on(async {
        let host = TestHost::open(fixture.directory.path(), NoReplay).await;
        let review = fixture.recover(&host, MessageStatus::Stopped).await;
        assert!(review.controller.is_recovered_review());
        assert!(
            !review
                .controller
                .reply_to_owner_question(2, "Update the notes.")
        );
        assert_eq!(
            review.controller.recovered_workspace_paths().as_deref(),
            Some(["existing.txt".to_owned(), "new.txt".to_owned()].as_slice()),
        );
        assert_host_files(&fixture.root(), ORIGINAL, None);
        review.controller.discard_workspace_changes().await.unwrap();
        drop(review);
        drop(host);
        fixture.assert_resolved(AgentSessionState::Discarded).await;
        assert_host_files(&fixture.root(), ORIGINAL, None);
    });
}

#[test]
fn completed_review_preserves_post_crash_external_edit_and_can_be_discarded() {
    let fixture = CrashFixture::new(Checkpoint::AwaitingReview);
    let external = "changed outside the agent\n";
    fs::write(fixture.root().join("existing.txt"), external).unwrap();

    smol::block_on(async {
        let host = TestHost::open(fixture.directory.path(), NoReplay).await;
        let review = fixture.recover(&host, MessageStatus::Complete).await;
        assert_eq!(review.assistant.message.content, RESPONSE);
        assert!(review.controller.has_pending_workspace_review());
        assert_host_files(&fixture.root(), external, None);

        let conflict = review
            .controller
            .apply_workspace_changes()
            .await
            .unwrap_err();
        assert!(
            conflict
                .source
                .to_string()
                .contains("existing.txt changed after approval")
        );
        assert!(review.controller.has_pending_workspace_review());
        assert_host_files(&fixture.root(), external, None);

        review.controller.discard_workspace_changes().await.unwrap();
        assert!(!review.controller.has_pending_workspace_review());
        drop(review);
        drop(host);

        fixture.assert_resolved(AgentSessionState::Discarded).await;
        assert_host_files(&fixture.root(), external, None);
    });
}

#[test]
fn completed_review_for_missing_root_can_be_discarded() {
    let fixture = CrashFixture::new(Checkpoint::AwaitingReview);
    let moved_root = fixture.directory.path().join("moved-project");
    fs::rename(fixture.root(), &moved_root).unwrap();

    smol::block_on(async {
        let host = TestHost::open(fixture.directory.path(), NoReplay).await;
        let review = fixture.recover(&host, MessageStatus::Complete).await;
        assert!(!review.controller.has_pending_workspace_review());
        assert!(!fixture.root().exists());
        assert!(review.controller.apply_workspace_changes().await.is_err());
        review.controller.discard_workspace_changes().await.unwrap();
        drop(review);
        drop(host);

        fixture.assert_resolved(AgentSessionState::Discarded).await;
        assert!(!fixture.root().exists());
        assert_host_files(&moved_root, ORIGINAL, None);
    });
}

#[test]
fn missing_overlay_blocks_another_project_turn_until_the_review_is_resolved() {
    let fixture = CrashFixture::new(Checkpoint::AwaitingReview);
    let directory = fixture.directory.path();
    let overlays = directory.join("agentfs");
    let unavailable = directory.join("unavailable");
    fs::rename(&overlays, &unavailable).unwrap();
    smol::block_on(async {
        let host = TestHost::open(directory, NoReplay).await;
        let review = fixture.recover(&host, MessageStatus::Complete).await;
        assert!(!review.controller.has_pending_workspace_review());
        assert!(review.controller.apply_workspace_changes().await.is_err());
        let send = host
            .agent
            .execute(
                SendMessageInput {
                    target: SendTarget::New,
                    prompt: "Use this project in another thread".to_owned(),
                    command_id: None,
                    attachments: Vec::new(),
                    generation: review.conversation.generation.clone(),
                },
                fixture.root(),
            )
            .await;
        assert!(matches!(
            send,
            Err(magenta_application::SendMessageError::WorkspaceSession(_))
        ));
        assert_eq!(host.store.summaries().await.unwrap().len(), 1);
        assert!(!overlays.exists());

        fs::rename(&unavailable, &overlays).unwrap();
        review.controller.finish_workspace_review().await.unwrap();
        assert!(review.controller.has_pending_workspace_review());
        let change = review
            .controller
            .preview_workspace_change("existing.txt".to_owned())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(change.content, EDITED);
        assert!(
            review
                .controller
                .preview_workspace_change("../outside.txt".to_owned())
                .await
                .is_err()
        );
        review.controller.discard_workspace_changes().await.unwrap();
        assert_host_files(&fixture.root(), ORIGINAL, None);
        drop(review);
        drop(host);
        fixture.assert_resolved(AgentSessionState::Discarded).await;
    });
}

#[test]
#[ignore = "invoked in a subprocess by the restart tests"]
fn stage_workspace_review_in_child() {
    let Some(directory) = std::env::var_os(CHILD_DIRECTORY).map(PathBuf::from) else {
        return;
    };
    let checkpoint = match std::env::var(CHILD_CHECKPOINT).unwrap().as_str() {
        "running" => Checkpoint::Running,
        "owner-question" => Checkpoint::OwnerQuestion,
        "awaiting-review" => Checkpoint::AwaitingReview,
        value => panic!("unknown checkpoint {value}"),
    };
    smol::block_on(smol::future::race(
        stage_and_exit(&directory, checkpoint),
        async {
            smol::Timer::after(Duration::from_secs(30)).await;
            panic!("timed out staging the child workspace review");
        },
    ));
}

async fn stage_and_exit(directory: &Path, checkpoint: Checkpoint) {
    let root = directory.join("project");
    let host = TestHost::open(
        directory,
        StagingProvider {
            ask_owner: checkpoint == Checkpoint::OwnerQuestion,
        },
    )
    .await;
    let mut pending = host
        .agent
        .execute(
            SendMessageInput {
                target: SendTarget::New,
                prompt: "Edit the existing file and create a second file".into(),
                command_id: None,
                attachments: Vec::new(),
                generation: GenerationConfig::new(
                    ProviderId::new("test"),
                    ModelId::new("model"),
                    EffortLevel::High,
                ),
            },
            root.clone(),
        )
        .await
        .unwrap();

    let mut staged = Vec::new();
    let mut content = String::new();
    loop {
        match pending
            .stream
            .next()
            .await
            .expect("provider event")
            .unwrap()
        {
            AgentRunEvent::ApprovalRequired(request) => assert!(
                pending
                    .controller
                    .decide(request.request_id, AgentApprovalDecision::Approve)
            ),
            AgentRunEvent::WorkspaceChange(change)
                if change.state == WorkspaceChangeState::Staged =>
            {
                staged.push(change.path);
                if staged.len() == 2 && checkpoint == Checkpoint::Running {
                    break;
                }
            }
            AgentRunEvent::TextDelta(delta) => content.push_str(&delta),
            AgentRunEvent::OwnerQuestion(question) => {
                assert_eq!(checkpoint, Checkpoint::OwnerQuestion);
                assert_eq!(question.id, 2);
                assert_eq!(question.prompt, OWNER_QUESTION);
                assert!(pending.stream.next().now_or_never().is_none());
                break;
            }
            AgentRunEvent::Completed(outcome) => {
                assert_eq!(checkpoint, Checkpoint::AwaitingReview);
                let mut assistant = host
                    .store
                    .load(pending.conversation.id)
                    .await
                    .unwrap()
                    .page
                    .messages
                    .pop()
                    .unwrap()
                    .message;
                assert_eq!(assistant.id, pending.assistant_message.id);
                assistant.content = content;
                assistant.status = MessageStatus::Complete;
                assistant.generation_outcome = Some(outcome);
                host.store.finalize(assistant).await.unwrap();
                break;
            }
            _ => {}
        }
    }

    assert_eq!(staged, ["new.txt", "existing.txt"]);
    assert_host_files(&root, ORIGINAL, None);
    let sessions = host.sessions.pending_sessions(root).await.unwrap();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].conversation_id, pending.conversation.id);
    assert_eq!(
        sessions[0].state,
        match checkpoint {
            Checkpoint::Running | Checkpoint::OwnerQuestion => AgentSessionState::Running,
            Checkpoint::AwaitingReview => AgentSessionState::AwaitingReview,
        },
    );
    fs::write(
        directory.join("checkpoint"),
        format!(
            "{}\n{}\n{}\n",
            pending.conversation.id.0, pending.assistant_message.id.0, sessions[0].id,
        ),
    )
    .unwrap();

    // Terminate while the workflow, provider stream and database owner are live.
    std::process::exit(CRASH_EXIT);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Checkpoint {
    Running,
    OwnerQuestion,
    AwaitingReview,
}

struct CrashFixture {
    directory: TempDir,
    conversation_id: ConversationId,
    assistant_id: MessageId,
    session_id: String,
}

impl CrashFixture {
    fn new(checkpoint: Checkpoint) -> Self {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("project");
        fs::create_dir(&root).unwrap();
        fs::write(root.join("existing.txt"), ORIGINAL).unwrap();

        let output = Command::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "stage_workspace_review_in_child",
                "--nocapture",
            ])
            .env(CHILD_DIRECTORY, directory.path())
            .env(
                CHILD_CHECKPOINT,
                match checkpoint {
                    Checkpoint::Running => "running",
                    Checkpoint::OwnerQuestion => "owner-question",
                    Checkpoint::AwaitingReview => "awaiting-review",
                },
            )
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(CRASH_EXIT),
            "child did not reach the requested checkpoint\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
        let saved = fs::read_to_string(directory.path().join("checkpoint")).unwrap();
        let mut fields = saved.lines();
        let conversation_id = ConversationId(fields.next().unwrap().parse().unwrap());
        let assistant_id = MessageId(fields.next().unwrap().parse().unwrap());
        let session_id = fields.next().unwrap().to_owned();
        Self {
            directory,
            conversation_id,
            assistant_id,
            session_id,
        }
    }

    fn root(&self) -> PathBuf {
        self.directory.path().join("project")
    }

    async fn recover(&self, host: &TestHost, status: MessageStatus) -> RecoveredWorkspaceReview {
        let summaries = host.store.summaries().await.unwrap();
        let mut recovered = host.agent.recover_workspace_reviews(&summaries).await;
        assert_eq!(recovered.unavailable_projects, Vec::<PathBuf>::new());
        assert_eq!(recovered.reviews.len(), 1);
        let review = recovered.reviews.pop().unwrap();
        assert_eq!(review.conversation.id, self.conversation_id);
        assert_eq!(
            review.conversation.workspace_root.as_deref(),
            Some(self.root().as_path())
        );
        assert_eq!(
            review.assistant.message.conversation_id,
            self.conversation_id
        );
        assert_eq!(review.assistant.message.id, self.assistant_id);
        assert_eq!(review.assistant.message.status, status);
        review
    }

    async fn assert_resolved(&self, state: AgentSessionState) {
        let host = TestHost::open(self.directory.path(), NoReplay).await;
        let summaries = host.store.summaries().await.unwrap();
        let recovered = host.agent.recover_workspace_reviews(&summaries).await;
        assert_eq!(recovered.unavailable_projects, Vec::<PathBuf>::new());
        assert!(recovered.reviews.is_empty());
        let session = host
            .sessions
            .session(self.root(), self.session_id.clone())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(session.state, state);
    }
}

fn assert_host_files(root: &Path, existing: &str, created: Option<&str>) {
    assert_eq!(
        fs::read_to_string(root.join("existing.txt")).unwrap(),
        existing
    );
    let new_file = root.join("new.txt");
    if let Some(created) = created {
        assert_eq!(fs::read_to_string(new_file).unwrap(), created);
    } else {
        assert!(!new_file.exists());
    }
}

struct TestHost {
    store: Arc<TursoAppStore>,
    sessions: Arc<TursoAgentDatabase>,
    agent: RunWorkspaceAgent,
}

impl TestHost {
    async fn open(directory: &Path, provider: impl AgentProvider + 'static) -> Self {
        let store = Arc::new(TursoAppStore::new(directory.join("history.db")));
        store.initialize().await.unwrap();
        let sessions = Arc::new(TursoAgentDatabase::new(directory.join("projects")));
        let workspace = Arc::new(AgentFsWorkspace::new(directory.join("agentfs")).unwrap());
        let agent =
            RunWorkspaceAgent::new(Arc::new(provider), store.clone(), workspace.clone(), None)
                .with_workspace_sessions(workspace, sessions.clone());
        Self {
            store,
            sessions,
            agent,
        }
    }
}

struct StagingProvider {
    ask_owner: bool,
}

impl AgentProvider for StagingProvider {
    fn start(&self, request: AgentRequest) -> AgentProviderStream {
        let continuation = AgentContinuation {
            provider: request.generation.provider,
            model: request.generation.model,
            effort: request.generation.effort,
            payload: Vec::new(),
        };
        Box::pin(futures_util::stream::iter([
            Ok(AgentProviderEvent::Started),
            Ok(AgentProviderEvent::ToolCall {
                call: AgentToolCall {
                    id: "create".into(),
                    name: "create_file".into(),
                    arguments: serde_json::json!({"path": "new.txt", "content": CREATED})
                        .to_string(),
                },
                continuation: continuation.clone(),
            }),
            Ok(AgentProviderEvent::ToolCall {
                call: AgentToolCall {
                    id: "edit".into(),
                    name: "apply_patch".into(),
                    arguments: serde_json::json!({
                        "path": "existing.txt",
                        "unified_diff": format!("@@ -1,1 +1,1 @@\n-{ORIGINAL}+{EDITED}"),
                    })
                    .to_string(),
                },
                continuation,
            }),
        ]))
    }

    fn resume(&self, request: AgentResumeRequest) -> AgentProviderStream {
        assert_eq!(request.outputs.len(), 2);
        assert!(request.outputs.iter().all(|output| !output.is_error));
        if self.ask_owner {
            return Box::pin(futures_util::stream::iter([Ok(
                AgentProviderEvent::ToolCall {
                    call: AgentToolCall {
                        id: "question".into(),
                        name: "ask_owner".into(),
                        arguments: serde_json::json!({"question": OWNER_QUESTION}).to_string(),
                    },
                    continuation: request.continuation,
                },
            )]));
        }
        Box::pin(futures_util::stream::iter([
            Ok(AgentProviderEvent::TextDelta(RESPONSE.into())),
            Ok(AgentProviderEvent::Completed(GenerationOutcome::new(
                FinishReason::Stop,
                None,
            ))),
        ]))
    }
}

struct NoReplay;

impl AgentProvider for NoReplay {
    fn start(&self, _: AgentRequest) -> AgentProviderStream {
        panic!("review recovery started a provider request");
    }

    fn resume(&self, _: AgentResumeRequest) -> AgentProviderStream {
        panic!("review recovery resumed a provider request");
    }
}
