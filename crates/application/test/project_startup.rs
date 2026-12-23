use std::sync::atomic::{AtomicUsize, Ordering};

use magenta_core::{
    AgentDataFuture, AgentMemoryStore, EmbeddingProvider, MemoryKind, MemoryState, NewAgentMemory,
};
use magenta_storage::TursoAgentDatabase;
use magenta_workspace::{AgentFsWorkspace, WorkspaceCodeIndexer};

use super::*;

#[derive(Default)]
struct Embeddings(AtomicUsize);

impl EmbeddingProvider for Embeddings {
    fn dimensions(&self) -> usize {
        2
    }

    fn embed(&self, texts: Vec<String>) -> AgentDataFuture<Vec<Vec<f32>>> {
        self.0.fetch_add(1, Ordering::SeqCst);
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
        assert_eq!(embeddings.0.load(Ordering::SeqCst), 0);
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
                    embedding: Some(vec![1.0, 0.0]),
                },
            )
            .await
            .unwrap();
        assert!(!data.has_memory_embeddings(root.clone()).await.unwrap());
        data.review_memory(root.clone(), memory.id, MemoryState::Active)
            .await
            .unwrap();
        let mut next = agent.execute(project_input(), root.clone()).await.unwrap();
        while let Some(event) = next.stream.next().await {
            event.unwrap();
        }
        assert_eq!(embeddings.0.load(Ordering::SeqCst), 1);
        assert_eq!(
            provider.0.lock().unwrap()[1].retrieved_context[0].content,
            "Use TypeScript"
        );
        next.controller.finish_workspace_review().await.unwrap();
        assert_eq!(std::fs::read_dir(root).unwrap().count(), 0);
    });
}
