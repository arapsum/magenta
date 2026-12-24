use magenta_application::{
    RegenerateMessage, RegenerateMessageInput, SendMessage, SendMessageInput, SendTarget,
};
use magenta_core::{
    ChatProvider, ConversationStore, EffortLevel, FinishReason, GenerationConfig, GenerationEvent,
    GenerationLimits, GenerationOutcome, GenerationRequest, GenerationStream, MessageStatus,
    ModelId, ProviderId,
};
use magenta_storage::SqliteConversationStore;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct RecordingProvider(Mutex<Vec<GenerationRequest>>);

impl ChatProvider for RecordingProvider {
    fn stream(&self, request: GenerationRequest) -> GenerationStream {
        self.0.lock().unwrap().push(request);
        Box::pin(futures_util::stream::empty())
    }
}

struct TitleProvider;

impl ChatProvider for TitleProvider {
    fn stream(&self, _: GenerationRequest) -> GenerationStream {
        Box::pin(futures_util::stream::iter([
            Ok(GenerationEvent::Started),
            Ok(GenerationEvent::TextDelta(
                "\"Automatic Context Budgets.\"".to_owned(),
            )),
            Ok(GenerationEvent::Completed(GenerationOutcome::new(
                FinishReason::Stop,
                None,
            ))),
        ]))
    }
}

fn input(target: SendTarget) -> SendMessageInput {
    SendMessageInput {
        target,
        prompt: "  A durable conversation  ".into(),
        command_id: None,
        attachments: Vec::new(),
        generation: GenerationConfig::new(
            ProviderId::new("test"),
            ModelId::new("model"),
            EffortLevel::High,
        ),
    }
}

#[test]
fn storage_failure_and_empty_prompt_never_invoke_the_provider() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = Arc::new(SqliteConversationStore::new(
            directory.path().join("history.sqlite3"),
        ));
        let provider = Arc::new(RecordingProvider::default());
        let workflow = SendMessage::new(provider.clone(), store);
        assert!(workflow.execute(input(SendTarget::New)).await.is_err());
        let mut empty = input(SendTarget::New);
        empty.prompt = " \n ".into();
        assert!(workflow.execute(empty).await.is_err());
        assert!(provider.0.lock().unwrap().is_empty());
    });
}

#[test]
fn reopened_send_and_regeneration_use_committed_history() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.sqlite3");
        let store = Arc::new(SqliteConversationStore::new(path.clone()));
        store.initialize().await.unwrap();
        let provider = Arc::new(RecordingProvider::default());
        let workflow = SendMessage::new(provider.clone(), store.clone());
        let pending = workflow.execute(input(SendTarget::New)).await.unwrap();
        let id = pending.conversation.id;
        assert_eq!(pending.conversation.title, "A durable conversation");
        assert_eq!(store.load(id).await.unwrap().page.messages.len(), 2);
        let mut assistant = pending.assistant_message;
        assistant.status = MessageStatus::Complete;
        assistant.content = "Remember this answer".into();
        store.finalize(assistant.clone()).await.unwrap();
        drop(workflow);
        drop(store);

        let store = Arc::new(SqliteConversationStore::new(path));
        store.initialize().await.unwrap();
        let workflow = SendMessage::new(provider.clone(), store.clone());
        let next = workflow
            .execute(input(SendTarget::Existing(id)))
            .await
            .unwrap();
        assert_eq!(provider.0.lock().unwrap()[1].messages[1], assistant);
        let mut stopped = next.assistant_message;
        stopped.status = MessageStatus::Stopped;
        store.finalize(stopped.clone()).await.unwrap();
        let regeneration = RegenerateMessage::new(provider.clone(), store.clone());
        let replacement = regeneration
            .execute(RegenerateMessageInput {
                conversation_id: id,
                target_message_id: assistant.id,
            })
            .await
            .unwrap();
        assert_eq!(replacement.assistant_message.id, assistant.id);
        assert_eq!(provider.0.lock().unwrap()[2].messages.len(), 1);
        assert_eq!(
            store.load(id).await.unwrap().page.messages[3].message,
            stopped
        );
    });
}

#[test]
fn send_bounds_provider_context_and_rejects_oversized_messages_before_invocation() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = Arc::new(SqliteConversationStore::new(
            directory.path().join("history.sqlite3"),
        ));
        store.initialize().await.unwrap();
        let provider = Arc::new(RecordingProvider::default());
        let workflow = SendMessage::new(provider.clone(), store.clone());
        let limits = GenerationLimits {
            context_window_tokens: 350,
            max_output_tokens: 20,
        };
        let mut first = input(SendTarget::New);
        first.prompt = "a".repeat(120);
        first.generation = first.generation.with_limits(limits);
        let first = workflow.execute(first).await.unwrap();
        let id = first.conversation.id;
        let mut assistant = first.assistant_message;
        assistant.content = "b".repeat(120);
        assistant.status = MessageStatus::Complete;
        store.finalize(assistant).await.unwrap();

        let mut next = input(SendTarget::Existing(id));
        next.prompt = "latest".into();
        next.generation = next.generation.with_limits(limits);
        let next = workflow.execute(next).await.unwrap();
        assert_eq!(provider.0.lock().unwrap()[1].messages.len(), 1);
        let mut next_assistant = next.assistant_message;
        next_assistant.status = MessageStatus::Complete;
        store.finalize(next_assistant).await.unwrap();

        let mut oversized = input(SendTarget::Existing(id));
        oversized.prompt = "x".repeat(300);
        oversized.generation = oversized.generation.with_limits(limits);
        assert!(workflow.execute(oversized).await.is_err());
        assert_eq!(provider.0.lock().unwrap().len(), 2);
    });
}

#[test]
fn generated_title_is_persisted_without_overwriting_a_manual_rename() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = Arc::new(SqliteConversationStore::new(
            directory.path().join("history.sqlite3"),
        ));
        store.initialize().await.unwrap();
        let workflow = SendMessage::new(Arc::new(TitleProvider), store.clone());
        let pending = workflow.execute(input(SendTarget::New)).await.unwrap();
        let id = pending.conversation.id;
        let saved = store.pending_title(id).await.unwrap().unwrap();
        assert_eq!(saved.opening_prompt, "A durable conversation");
        let fallback = pending.conversation.title;
        let generation = pending.conversation.generation;

        let generated = workflow
            .generate_title(
                id,
                "Plan automatic context budgets",
                fallback,
                generation.clone(),
            )
            .await
            .unwrap();
        assert_eq!(generated.as_deref(), Some("Automatic Context Budgets"));
        assert!(store.pending_title(id).await.unwrap().is_none());
        assert_eq!(
            store.load(id).await.unwrap().conversation.title,
            generated.unwrap()
        );

        store.rename(id, "My chosen title".into()).await.unwrap();
        let unchanged = workflow
            .generate_title(
                id,
                "Try another title",
                "Automatic Context Budgets".into(),
                generation,
            )
            .await
            .unwrap();
        assert!(unchanged.is_none());
        assert_eq!(
            store.load(id).await.unwrap().conversation.title,
            "My chosen title"
        );
    });
}

#[test]
fn interrupted_tasks_reopen_as_stopped_without_replaying_and_each_run_is_independent() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("tasks.sqlite3");
        let provider = Arc::new(RecordingProvider::default());
        let task = || input(SendTarget::Task("Prepare brief".into()));
        let id = {
            let store = Arc::new(SqliteConversationStore::new(path.clone()));
            store.initialize().await.unwrap();
            let action = SendMessage::new(provider.clone(), store);
            let run = action.execute(task()).await.unwrap();
            assert_eq!(run.conversation.title, "Task · Prepare brief");
            run.conversation.id
        };

        let store = Arc::new(SqliteConversationStore::new(path));
        store.initialize().await.unwrap();
        let saved = store.load(id).await.unwrap();
        assert!(store.pending_title(id).await.unwrap().is_none());
        assert_eq!(
            saved.page.messages[1].message.status,
            MessageStatus::Stopped
        );
        assert_eq!(provider.0.lock().unwrap().len(), 1);
        let action = SendMessage::new(provider.clone(), store);
        let next = action.execute(task()).await.unwrap();
        assert_ne!(next.conversation.id, id);
        let calls = provider.0.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert!(calls.iter().all(|call| call.messages.len() == 1));
        drop(calls);
    });
}
