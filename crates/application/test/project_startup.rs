use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use magenta_core::{
    AgentDataFuture, AgentMemoryStore, CodeIndex, CodeIndexMaintainer, EmbeddingProvider,
    MemoryIndexState, MemoryKind, MemoryState, NewAgentMemory, StorageError, StorageErrorKind,
};
use magenta_storage::TursoAgentDatabase;
use magenta_workspace::{AgentFsWorkspace, WorkspaceCodeIndexer};

use super::*;

#[derive(Default)]
struct Embeddings {
    calls: AtomicUsize,
    loading: AtomicBool,
}

impl EmbeddingProvider for Embeddings {
    fn dimensions(&self) -> usize {
        2
    }

    fn embed(&self, texts: Vec<String>) -> AgentDataFuture<Vec<Vec<f32>>> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        if self.loading.load(Ordering::SeqCst) {
            return Box::pin(async {
                Err(StorageError::new(
                    StorageErrorKind::Unavailable,
                    io::Error::other("loading model"),
                ))
            });
        }
        Box::pin(async move { Ok(vec![vec![1.0, 0.0]; texts.len()]) })
    }
}

#[test]
fn empty_project_starts_without_a_model_download_but_keeps_active_memories() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let base = directory.path().canonicalize().unwrap();
        let root = base.join("empty");
        std::fs::create_dir(&root).unwrap();
        let history = Arc::new(TursoAppStore::new(base.join("history.db")));
        history.initialize().await.unwrap();
        let data = Arc::new(TursoAgentDatabase::new(base.join("projects")));
        let workspace = Arc::new(AgentFsWorkspace::new(base.join("sessions")).unwrap());
        let provider = Arc::new(RecordingAgent::default());
        let embeddings = Arc::new(Embeddings::default());
        let agent =
            RunWorkspaceAgent::new(provider.clone(), history.clone(), workspace.clone(), None)
                .with_workspace_sessions(workspace, data.clone())
                .with_agent_context(data.clone(), data.clone(), embeddings.clone(), data.clone())
                .with_code_indexer(Arc::new(WorkspaceCodeIndexer::new(
                    data.clone(),
                    embeddings.clone(),
                )));

        let mut input = project_input();
        input.prompt = "Create a Hono CRUD backend here".into();
        let start = std::time::Instant::now();
        let mut turn = agent.execute(input, root.clone()).await.unwrap();
        while let Some(event) = turn.stream.next().await {
            event.unwrap();
        }
        eprintln!(
            "Empty project through the local test provider in {:?}",
            start.elapsed()
        );
        assert_eq!(embeddings.calls.load(Ordering::SeqCst), 0);
        assert!(provider.0.lock().unwrap()[0].retrieved_context.is_empty());
        turn.controller.finish_workspace_review().await.unwrap();
        turn.assistant_message.status = MessageStatus::Complete;
        history.finalize(turn.assistant_message).await.unwrap();

        let memory = data
            .remember(
                root.clone(),
                NewAgentMemory {
                    kind: MemoryKind::Preference,
                    state: MemoryState::Candidate,
                    content: "Use TypeScript".into(),
                    source_conversation_id: None,
                    confidence: 1.0,
                    embedding: None,
                },
            )
            .await
            .unwrap();
        let index_state = || data.memory_index_state(root.clone());
        assert_eq!(index_state().await.unwrap(), MemoryIndexState::Empty);
        // A review decision may change while inference is running.
        data.fill_memory_embedding(root.clone(), memory.id, vec![0.0, 1.0])
            .await
            .unwrap();
        data.review_memory(root.clone(), memory.id, MemoryState::Active)
            .await
            .unwrap();
        assert_eq!(
            index_state().await.unwrap(),
            MemoryIndexState::MissingEmbedding {
                id: memory.id,
                content: memory.content
            }
        );
        let mut next = agent.execute(project_input(), root.clone()).await.unwrap();
        while let Some(event) = next.stream.next().await {
            event.unwrap();
        }
        assert_eq!(embeddings.calls.load(Ordering::SeqCst), 1);
        assert_eq!(index_state().await.unwrap(), MemoryIndexState::Ready);
        let ranked = data
            .recall(root.clone(), "unrelated".into(), Some(vec![1., 0.]), 1)
            .await
            .unwrap();
        assert!(ranked[0].score > 0.5);
        assert_eq!(
            provider.0.lock().unwrap()[1].retrieved_context[0].content,
            "Use TypeScript"
        );
        next.controller.finish_workspace_review().await.unwrap();
        assert_eq!(std::fs::read_dir(root).unwrap().count(), 0);
    });
}

#[test]
fn files_are_searchable_during_model_startup_and_gain_vectors_without_an_edit() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("project");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("empty.ts"), "").unwrap();
        let data = Arc::new(TursoAgentDatabase::new(directory.path().join("data")));
        let embeddings = Arc::new(Embeddings::default());
        embeddings.loading.store(true, Ordering::SeqCst);
        let indexer = WorkspaceCodeIndexer::new(data.clone(), embeddings.clone());
        indexer.refresh(root.clone()).await.unwrap();
        assert_eq!(embeddings.calls.load(Ordering::SeqCst), 0);
        std::fs::write(root.join("api.ts"), "export const app = new Hono();").unwrap();
        let refresh = || indexer.refresh(root.clone());
        assert_eq!(refresh().await.unwrap().indexed_files, 1);
        assert!(!data.has_code_embeddings(root.clone(), None).await.unwrap());
        let matches = data
            .search_code(root.clone(), "Hono".into(), None, None, 8)
            .await
            .unwrap();
        assert_eq!(matches[0].chunk.path, "api.ts");
        assert_eq!(refresh().await.unwrap().unchanged_files, 2);
        embeddings.loading.store(false, Ordering::SeqCst);
        assert_eq!(refresh().await.unwrap().indexed_files, 1);
        assert!(data.has_code_embeddings(root.clone(), None).await.unwrap());
        assert_eq!(refresh().await.unwrap().unchanged_files, 2);
        let matches = data
            .search_code(
                root.clone(),
                "unrelated".into(),
                Some(vec![1., 0.]),
                None,
                8,
            )
            .await
            .unwrap();
        assert_eq!(matches[0].chunk.path, "api.ts");
        assert_eq!(matches[0].chunk.embedding, Some(vec![1., 0.]));
    });
}
