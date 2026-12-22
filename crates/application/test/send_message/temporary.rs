use std::sync::{
    Mutex,
    atomic::{AtomicUsize, Ordering},
};

use futures_util::FutureExt as _;
use magenta_core::{EffortLevel, GenerationLimits, ModelId, ProviderError, ProviderId};
use magenta_storage::SqliteConversationStore;

use super::*;

#[derive(Default)]
struct TemporaryProvider {
    requests: Mutex<Vec<GenerationRequest>>,
    dropped: Arc<AtomicUsize>,
    fail: bool,
}

struct StreamLifetime(Arc<AtomicUsize>);

impl Drop for StreamLifetime {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

impl ChatProvider for TemporaryProvider {
    fn stream(&self, request: GenerationRequest) -> GenerationStream {
        let failure = self.fail.then(|| {
            ProviderError::new(
                request.generation.provider.clone(),
                std::io::Error::other("synthetic provider failure"),
            )
        });
        self.requests.lock().unwrap().push(request);
        let lifetime = StreamLifetime(self.dropped.clone());
        Box::pin(async_stream::stream! {
            let _lifetime = lifetime;
            if let Some(error) = failure {
                yield Err(error);
            } else {
                yield Ok(GenerationEvent::Started);
                std::future::pending::<()>().await;
            }
        })
    }
}

fn generation() -> GenerationConfig {
    GenerationConfig::new(
        ProviderId::new("test"),
        ModelId::new("temporary-model"),
        EffortLevel::Medium,
    )
}

#[test]
fn temporary_chat_sends_plain_history_without_creating_a_store_and_cancels_on_drop() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.sqlite3");
        // The store is deliberately unopened. A normal send would fail.
        let store = Arc::new(SqliteConversationStore::new(path.clone()));
        let provider = Arc::new(TemporaryProvider::default());
        let send = SendMessage::new(provider.clone(), store.clone());
        let config = generation();
        let completed = [
            ("First question".into(), "First answer".into()),
            ("Missing answer".into(), " \n ".into()),
            ("Second question".into(), "Second answer".into()),
        ];
        let prompt = "  /review Explain this text.\n";
        let mut stream = send.temporary_chat(&config, &completed, prompt).unwrap();
        assert!(matches!(
            stream.next().await.unwrap().unwrap(),
            GenerationEvent::Started
        ));
        assert!(stream.next().now_or_never().is_none());
        assert_eq!(provider.dropped.load(Ordering::SeqCst), 0);
        drop(stream);
        assert_eq!(provider.dropped.load(Ordering::SeqCst), 1);
        assert!(!path.exists());
        assert_eq!(directory.path().read_dir().unwrap().count(), 0);

        let request = {
            let mut requests = provider.requests.lock().unwrap();
            assert_eq!(requests.len(), 1);
            requests.pop().unwrap()
        };
        assert_eq!(request.generation, config);
        assert_eq!(request.instructions, None);
        assert_eq!(
            request
                .messages
                .iter()
                .map(|message| (message.role, message.content.as_str()))
                .collect::<Vec<_>>(),
            [
                (MessageRole::User, "First question"),
                (MessageRole::Assistant, "First answer"),
                (MessageRole::User, "Second question"),
                (MessageRole::Assistant, "Second answer"),
                (MessageRole::User, prompt),
            ]
        );
        assert!(request.messages.iter().all(|message| {
            message.status == MessageStatus::Complete
                && message.conversation_id == ConversationId(0)
                && message.command_id.is_none()
                && message.attachments.is_empty()
                && message.assistant_trace == AssistantTrace::default()
        }));
        store.initialize().await.unwrap();
        assert_eq!(store.summaries().await.unwrap(), []);
    });
}

#[test]
fn temporary_budget_and_provider_request_use_the_same_bounded_whole_turns() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(SqliteConversationStore::new(
        directory.path().join("history.sqlite3"),
    ));
    let provider = Arc::new(TemporaryProvider::default());
    let send = SendMessage::new(provider.clone(), store);
    let config = generation().with_limits(GenerationLimits {
        context_window_tokens: 400,
        max_output_tokens: 20,
    });
    let completed = [
        ("Older question".into(), "x".repeat(360)),
        ("Last question".into(), "Last answer".into()),
    ];
    let prompt = "Follow-up";
    let report = SendMessage::temporary_budget(&config, &completed, prompt).unwrap();
    assert_eq!(report.omitted_messages, 2);
    drop(send.temporary_chat(&config, &completed, prompt).unwrap());
    let request = provider.requests.lock().unwrap().pop().unwrap();
    assert_eq!(
        request
            .messages
            .iter()
            .map(|message| message.content.as_str())
            .collect::<Vec<_>>(),
        ["Last question", "Last answer", prompt]
    );
    let (_, actual) = select_context(&request.messages, config.limits, 0).unwrap();
    assert_eq!(actual.estimated_input_tokens, report.estimated_input_tokens);
    assert_eq!(actual.input_budget_tokens, report.input_budget_tokens);
}

#[test]
fn temporary_chat_rejects_blank_and_over_budget_messages_before_calling_provider() {
    let directory = tempfile::tempdir().unwrap();
    let store = Arc::new(SqliteConversationStore::new(
        directory.path().join("history.sqlite3"),
    ));
    let provider = Arc::new(TemporaryProvider::default());
    let send = SendMessage::new(provider.clone(), store);
    let config = generation().with_limits(GenerationLimits {
        context_window_tokens: 350,
        max_output_tokens: 20,
    });
    for prompt in [" \n  ", &"x".repeat(360)] {
        let expected = SendMessage::temporary_budget(&config, &[], prompt).unwrap_err();
        assert_eq!(
            send.temporary_chat(&config, &[], prompt).err(),
            Some(expected)
        );
    }
    assert_eq!(*provider.requests.lock().unwrap(), []);
}

#[test]
fn temporary_chat_delivers_a_provider_failure_without_retrying() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = Arc::new(SqliteConversationStore::new(
            directory.path().join("history.sqlite3"),
        ));
        let provider = Arc::new(TemporaryProvider {
            fail: true,
            ..TemporaryProvider::default()
        });
        let send = SendMessage::new(provider.clone(), store);
        let mut stream = send.temporary_chat(&generation(), &[], "Question").unwrap();
        assert!(stream.next().await.unwrap().is_err());
        assert!(stream.next().await.is_none());
        assert_eq!(provider.requests.lock().unwrap().len(), 1);
    });
}
