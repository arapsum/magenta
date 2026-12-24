use std::path::{Path, PathBuf};

use magenta_core::{
    AssistantTrace, BeginTurn, CommandId, ConversationId, ConversationMode, ConversationStore,
    EffortLevel, GenerationConfig, MessageId, MessageStatus, ModelId, PreparedTurn, ProviderId,
    StorageErrorKind,
};
use magenta_storage::{SqliteConversationStore, TursoAppStore};
use rusqlite::Connection;

#[derive(Clone, Copy)]
enum Backend {
    Sqlite,
    Turso,
}

impl Backend {
    fn store(self, path: &Path) -> Box<dyn ConversationStore> {
        match self {
            Self::Sqlite => Box::new(SqliteConversationStore::new(path.to_owned())),
            Self::Turso => Box::new(TursoAppStore::new(path.to_owned())),
        }
    }

    fn prepare_pre_root_schema(self, connection: &Connection) {
        // Neither legacy schema had archives, branches or bookmarks.
        connection
            .execute_batch(
                "DROP TABLE message_bookmarks;
                 DROP TABLE conversation_branches;
                 DROP TABLE conversation_archives;",
            )
            .unwrap();
        connection
            .execute_batch(match self {
                Self::Sqlite => "PRAGMA user_version=9;",
                Self::Turso => "UPDATE _magenta_schema SET version=3 WHERE component='app';",
            })
            .unwrap();
    }
}

fn generation() -> GenerationConfig {
    GenerationConfig::new(
        ProviderId::new("openai"),
        ModelId::new("test-model"),
        EffortLevel::Medium,
    )
}

async fn failed_turn(
    store: &dyn ConversationStore,
    conversation_id: Option<ConversationId>,
    root: Option<PathBuf>,
) -> PreparedTurn {
    let turn = store
        .begin_turn(BeginTurn {
            conversation_id,
            title: "Project replays".into(),
            title_pending: false,
            prompt: "Review this change".into(),
            command_id: Some(CommandId::new("review")),
            attachments: vec![],
            generation: generation(),
            mode: if root.is_some() {
                ConversationMode::Agent
            } else {
                ConversationMode::Chat
            },
            workspace_root: root,
            request_overhead_tokens: 0,
        })
        .await
        .unwrap();
    let mut assistant = turn.assistant_message.clone();
    assistant.status = MessageStatus::Failed;
    assistant.content = "Saved partial answer".into();
    store.finalize(assistant).await.unwrap();
    store
        .upsert_assistant_trace(
            turn.assistant_message.id,
            AssistantTrace {
                thinking_duration_ms: Some(42),
                ..AssistantTrace::default()
            },
        )
        .await
        .unwrap();
    turn
}

async fn assert_replay_refused(
    store: &dyn ConversationStore,
    conversation_id: ConversationId,
    target: MessageId,
) {
    let history = store.load(conversation_id).await.unwrap();
    let summaries = store.summaries().await.unwrap();
    let preflight = store.command_for_response(conversation_id, target).await;
    let regeneration = store.begin_regeneration(conversation_id, target, 0).await;
    let retry = store
        .begin_retry(conversation_id, target, generation(), 0)
        .await;
    assert_eq!(
        preflight.unwrap_err().kind,
        StorageErrorKind::ProjectChanged
    );
    assert_eq!(
        regeneration.err().unwrap().kind,
        StorageErrorKind::ProjectChanged
    );
    assert_eq!(retry.err().unwrap().kind, StorageErrorKind::ProjectChanged);
    assert_eq!(store.load(conversation_id).await.unwrap(), history);
    assert_eq!(store.summaries().await.unwrap(), summaries);
}

fn run_uses_saved_project(path: &Path, target: MessageId) -> bool {
    Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT agent.workspace_root IS NOT NULL AND agent.workspace_root IS conversation.workspace_root
             FROM agent_runs agent JOIN conversations conversation ON conversation.id=agent.conversation_id
             WHERE agent.assistant_message_id=?1",
            [target.0],
            |row| row.get(0),
        )
        .unwrap()
}

#[test]
fn mixed_conversations_reject_replays_from_other_projects_and_chat() {
    smol::block_on(async {
        for backend in [Backend::Sqlite, Backend::Turso] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("history.db");
            let project_a = directory.path().join("project-a");
            let project_b = directory.path().join("project-b");
            let store = backend.store(&path);
            store.initialize().await.unwrap();

            let chat = failed_turn(&*store, None, None).await;
            let id = chat.conversation.id;
            let first_project = failed_turn(&*store, Some(id), Some(project_a.clone())).await;
            assert_replay_refused(&*store, id, chat.assistant_message.id).await;

            let second_project = failed_turn(&*store, Some(id), Some(project_b)).await;
            assert_replay_refused(&*store, id, first_project.assistant_message.id).await;

            failed_turn(&*store, Some(id), None).await;
            assert_replay_refused(&*store, id, second_project.assistant_message.id).await;

            failed_turn(&*store, Some(id), Some(project_a.clone())).await;
            drop(store);
            let store = backend.store(&path);
            store.initialize().await.unwrap();
            let target = first_project.assistant_message.id;
            assert_eq!(
                store.command_for_response(id, target).await.unwrap(),
                Some(CommandId::new("review"))
            );

            let retry = store
                .begin_retry(id, target, generation(), 0)
                .await
                .unwrap();
            assert!(retry.agent_run_id.is_some());
            assert_ne!(retry.assistant_message.id, target);
            assert_eq!(retry.user_message.id, first_project.user_message.id);
            assert_eq!(retry.conversation.workspace_root, Some(project_a));
            assert!(run_uses_saved_project(&path, retry.assistant_message.id));
            let mut retried = retry.assistant_message;
            retried.status = MessageStatus::Failed;
            let retried_id = retried.id;
            store.finalize(retried).await.unwrap();

            let regenerated = store.begin_regeneration(id, target, 0).await.unwrap();
            assert_eq!(regenerated.assistant_message.id, target);
            let mut regenerated = regenerated.assistant_message;
            regenerated.status = MessageStatus::Complete;
            store.finalize(regenerated).await.unwrap();

            failed_turn(&*store, Some(id), None).await;
            assert_replay_refused(&*store, id, retried_id).await;
        }
    });
}

#[test]
fn legacy_upgrade_backfills_runs_and_accepts_a_column_already_created() {
    smol::block_on(async {
        for backend in [Backend::Sqlite, Backend::Turso] {
            for existing_column in [false, true] {
                let directory = tempfile::tempdir().unwrap();
                let path = directory.path().join("history.db");
                let project_root = directory.path().join("project");
                let store = backend.store(&path);
                store.initialize().await.unwrap();
                let legacy = failed_turn(&*store, None, Some(project_root.clone())).await;
                drop(store);

                let connection = Connection::open(&path).unwrap();
                connection
                    .execute_batch(if existing_column {
                        "UPDATE agent_runs SET workspace_root=NULL;"
                    } else {
                        "ALTER TABLE agent_runs DROP COLUMN workspace_root;"
                    })
                    .unwrap();
                backend.prepare_pre_root_schema(&connection);
                drop(connection);

                let reopened = backend.store(&path);
                reopened.initialize().await.unwrap();
                let target = legacy.assistant_message.id;
                assert!(run_uses_saved_project(&path, target));
                let regenerated = reopened
                    .begin_regeneration(legacy.conversation.id, target, 0)
                    .await
                    .unwrap();
                assert_eq!(regenerated.assistant_message.id, target);
                assert_eq!(regenerated.conversation.workspace_root, Some(project_root));
            }
        }
    });
}
