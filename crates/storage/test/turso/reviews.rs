use std::path::PathBuf;

use magenta_core::{
    AgentSession, AgentSessionState, AgentSessionStore, AssistantTrace, BeginTurn, ConversationId,
    ConversationMode, ConversationStore, MessageId, MessageStatus, PreparedTurn, StorageErrorKind,
    Timestamp,
};
use magenta_storage::{TursoAgentDatabase, TursoAppStore};

#[test]
fn workspace_review_sessions_reopen_in_recency_order() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let database_root = directory.path().join("databases");
        let project = directory.path().join("missing-project");
        let elsewhere = directory.path().join("other-project");
        let store = TursoAgentDatabase::new(database_root.clone());
        let session = |id: &str, state, created, updated| AgentSession {
            id: id.to_owned(),
            conversation_id: ConversationId(7),
            agentfs_path: directory.path().join(id),
            state,
            created_at: Timestamp(created),
            updated_at: Timestamp(updated),
        };
        let running = session("run-004", AgentSessionState::Running, 4, 4);
        let awaiting = session("run-003", AgentSessionState::AwaitingReview, 3, 5);
        for row in [
            running.clone(),
            awaiting.clone(),
            session("run-006", AgentSessionState::Applied, 6, 8),
            session("run-007", AgentSessionState::Discarded, 7, 9),
            session("run-008", AgentSessionState::Failed, 8, 10),
        ] {
            store.create_session(project.clone(), row).await.unwrap();
        }
        store
            .create_session(
                elsewhere,
                session("run-009", AgentSessionState::Running, 9, 9),
            )
            .await
            .unwrap();
        drop(store);

        let reopened = TursoAgentDatabase::new(database_root);
        assert_eq!(
            reopened.pending_sessions(project.clone()).await.unwrap(),
            vec![awaiting, running],
        );
        assert!(!project.exists());
    });
}

#[test]
fn workspace_review_session_discovery_reports_invalid_databases_without_initializing() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let database_root = directory.path().join("databases");
        let project = directory.path().join("project");
        let store = TursoAgentDatabase::new(database_root.clone());
        let path = store.database_path(&project);

        assert_eq!(store.pending_sessions(project.clone()).await.unwrap(), []);
        assert!(!database_root.exists());
        assert!(!project.exists());

        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"").unwrap();
        assert_eq!(
            store
                .pending_sessions(project.clone())
                .await
                .unwrap_err()
                .kind,
            StorageErrorKind::InvalidData,
        );
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        std::fs::write(&path, b"invalid database").unwrap();
        assert_eq!(
            store
                .pending_sessions(project.clone())
                .await
                .unwrap_err()
                .kind,
            StorageErrorKind::InvalidData,
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"invalid database");

        std::fs::remove_file(&path).unwrap();
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection.execute_batch(
            "CREATE TABLE _magenta_schema(component TEXT PRIMARY KEY, version INTEGER NOT NULL);
             INSERT INTO _magenta_schema VALUES ('agent', 2);"
        ).unwrap();
        drop(connection);
        assert_eq!(
            store.pending_sessions(project).await.unwrap_err().kind,
            StorageErrorKind::UnsupportedVersion,
        );
        assert_eq!(path.parent().unwrap().read_dir().unwrap().count(), 1);
    });
}

async fn turn(
    store: &TursoAppStore,
    conversation_id: Option<ConversationId>,
    project: Option<PathBuf>,
    status: MessageStatus,
) -> PreparedTurn {
    let turn = store
        .begin_turn(BeginTurn {
            conversation_id,
            title: "Workspace changes".into(),
            title_pending: false,
            prompt: "Review draft".into(),
            command_id: None,
            attachments: Vec::new(),
            generation: super::generation(),
            mode: if project.is_some() {
                ConversationMode::Agent
            } else {
                ConversationMode::Chat
            },
            workspace_root: project,
            request_overhead_tokens: 0,
        })
        .await
        .unwrap();
    if status != MessageStatus::Streaming {
        let mut assistant = turn.assistant_message.clone();
        assistant.status = status;
        assistant.content = "Draft reviewed".into();
        assistant.assistant_trace = AssistantTrace {
            thinking_duration_ms: Some(42),
            ..AssistantTrace::default()
        };
        store.finalize(assistant).await.unwrap();
    }
    turn
}

#[test]
fn workspace_review_target_retains_terminal_metadata_beyond_the_latest_page() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("app.db");
        let project = directory.path().join("project");
        let store = TursoAppStore::new(path.clone());
        store.initialize().await.unwrap();

        let completed = turn(&store, None, Some(project.clone()), MessageStatus::Complete).await;
        let id = completed.conversation.id;
        let failed = turn(
            &store,
            Some(id),
            Some(project.clone()),
            MessageStatus::Failed,
        )
        .await;
        for _ in 0..25 {
            turn(
                &store,
                Some(id),
                Some(project.clone()),
                MessageStatus::Complete,
            )
            .await;
        }
        let interrupted = turn(&store, Some(id), Some(project), MessageStatus::Streaming).await;
        assert!(
            store
                .workspace_review_target(id, interrupted.assistant_message.id)
                .await
                .unwrap()
                .is_none()
        );
        drop(store);

        let reopened = TursoAppStore::new(path);
        reopened.initialize().await.unwrap();
        let history = reopened.load(id).await.unwrap();
        assert!(history.page.older_cursor.unwrap() > failed.assistant_sequence);
        for (turn, status) in [
            (completed, MessageStatus::Complete),
            (failed, MessageStatus::Failed),
            (interrupted, MessageStatus::Stopped),
        ] {
            let (conversation, stored) = reopened
                .workspace_review_target(id, turn.assistant_message.id)
                .await
                .unwrap()
                .unwrap();
            let around = reopened
                .load_around(id, turn.assistant_sequence)
                .await
                .unwrap();
            let original = around
                .page
                .messages
                .iter()
                .find(|message| message.sequence == turn.assistant_sequence)
                .unwrap();
            assert_eq!(conversation, turn.conversation);
            assert_eq!(&stored, original);
            assert_eq!(stored.message.status, status);
        }
        assert_eq!(reopened.load(id).await.unwrap(), history);
    });
}

#[test]
fn workspace_review_target_excludes_missing_or_mismatched_records() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("app.db");
        let project = directory.path().join("project");
        let store = TursoAppStore::new(path.clone());
        store.initialize().await.unwrap();

        let original = turn(&store, None, Some(project), MessageStatus::Stopped).await;
        let id = original.conversation.id;
        let moved = turn(
            &store,
            Some(id),
            Some(directory.path().join("other-project")),
            MessageStatus::Complete,
        )
        .await;
        let chat = turn(&store, None, None, MessageStatus::Complete).await;
        let chat_id = chat.conversation.id;
        for (conversation, message) in [
            (id, original.assistant_message.id),
            (id, moved.user_message.id),
            (id, chat.assistant_message.id),
            (chat_id, chat.assistant_message.id),
            (chat_id, moved.assistant_message.id),
            (id, MessageId(u64::MAX)),
        ] {
            assert!(
                store
                    .workspace_review_target(conversation, message)
                    .await
                    .unwrap()
                    .is_none()
            );
        }

        let target = moved.assistant_message.id;
        drop(store);
        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute(
                "UPDATE agent_runs SET conversation_id=?1 WHERE assistant_message_id=?2",
                rusqlite::params![chat_id.0, target.0],
            )
            .unwrap();
        drop(connection);
        let reopened = TursoAppStore::new(path);
        reopened.initialize().await.unwrap();
        assert!(
            reopened
                .workspace_review_target(id, target)
                .await
                .unwrap()
                .is_none()
        );
    });
}
