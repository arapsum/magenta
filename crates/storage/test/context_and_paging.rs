use magenta_core::{
    BeginTurn, ConversationId, ConversationMode, ConversationStore, EffortLevel, GenerationConfig,
    GenerationLimits, MessageStatus, ModelId, ProviderId, StorageErrorKind,
};
use magenta_storage::SqliteConversationStore;

#[path = "bookmarks.rs"]
mod bookmarks;

fn input(id: Option<ConversationId>) -> BeginTurn {
    BeginTurn {
        conversation_id: id,
        title: "Context and paging".into(),
        title_pending: false,
        prompt: "latest message".into(),
        command_id: None,
        attachments: Vec::new(),
        generation: GenerationConfig::new(
            ProviderId::new("openai"),
            ModelId::new("test-model"),
            EffortLevel::Medium,
        ),
        mode: ConversationMode::Chat,
        workspace_root: None,
        request_overhead_tokens: 0,
    }
}

#[test]
fn oversized_newest_turn_rolls_back_the_entire_transaction() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = SqliteConversationStore::new(directory.path().join("history.sqlite3"));
        store.initialize().await.unwrap();
        let mut oversized = input(None);
        oversized.prompt = "x".repeat(300);
        oversized.generation = oversized.generation.with_limits(GenerationLimits {
            context_window_tokens: 300,
            max_output_tokens: 20,
        });

        let error = store.begin_turn(oversized).await.err().unwrap();
        assert_eq!(error.kind, StorageErrorKind::ContextTooLarge);
        assert_eq!(
            store.summaries().await.unwrap(),
            Vec::<magenta_core::ConversationSummary>::new()
        );
    });
}

#[test]
fn context_omission_count_is_persisted_on_the_assistant() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = SqliteConversationStore::new(directory.path().join("history.sqlite3"));
        store.initialize().await.unwrap();
        let limits = GenerationLimits {
            context_window_tokens: 350,
            max_output_tokens: 20,
        };
        let mut first = input(None);
        first.prompt = "a".repeat(120);
        first.generation = first.generation.with_limits(limits);
        let first = store.begin_turn(first).await.unwrap();
        let id = first.conversation.id;
        let mut response = first.assistant_message;
        response.content = "b".repeat(120);
        response.status = MessageStatus::Complete;
        store.finalize(response).await.unwrap();

        let mut second = input(Some(id));
        second.prompt = "latest".into();
        second.generation = second.generation.with_limits(limits);
        let second = store.begin_turn(second).await.unwrap();
        assert_eq!(second.context, vec![second.user_message.clone()]);
        assert_eq!(second.context_report.omitted_messages, 2);
        let loaded = store.load(id).await.unwrap();
        assert_eq!(
            loaded
                .page
                .messages
                .last()
                .unwrap()
                .omitted_context_messages,
            2
        );
    });
}

#[test]
fn message_pages_move_in_both_directions() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = SqliteConversationStore::new(directory.path().join("history.sqlite3"));
        store.initialize().await.unwrap();
        let mut id = None;
        for index in 0..55 {
            let pending = store.begin_turn(input(id)).await.unwrap();
            id = Some(pending.conversation.id);
            let mut assistant = pending.assistant_message;
            assistant.content = format!("response {index}");
            assistant.status = MessageStatus::Complete;
            store.finalize(assistant).await.unwrap();
        }
        let id = id.unwrap();
        let latest = store.load(id).await.unwrap().page;
        assert_eq!(latest.messages.len(), 50);
        assert!(latest.has_older);
        assert!(!latest.has_newer);
        let older = store
            .earlier(id, latest.older_cursor.unwrap())
            .await
            .unwrap();
        assert_eq!(older.messages.len(), 50);
        assert!(older.has_older);
        assert!(older.has_newer);
        let oldest = store
            .earlier(id, older.older_cursor.unwrap())
            .await
            .unwrap();
        assert_eq!(oldest.messages.len(), 10);
        assert!(!oldest.has_older);
        assert!(oldest.has_newer);
        let newer = store.later(id, oldest.newer_cursor.unwrap()).await.unwrap();
        assert_ne!(newer.messages, Vec::<magenta_core::StoredMessage>::new());
        assert!(newer.has_older);
        assert!(newer.has_newer);
        let newest = store.later(id, newer.newer_cursor.unwrap()).await.unwrap();
        assert!(newest.has_older);
        assert!(!newest.has_newer);
    });
}

#[test]
fn transcript_crosses_render_and_storage_pages_on_both_adapters() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let sqlite = SqliteConversationStore::new(directory.path().join("legacy.db"));
        let turso = magenta_storage::TursoAppStore::new(directory.path().join("magenta.db"));
        for store in [&sqlite as &dyn ConversationStore, &turso] {
            store.initialize().await.unwrap();
            let mut id = None;
            for number in 1..=76 {
                let mut turn = input(id);
                turn.prompt = format!("Question {number}");
                let pending = store.begin_turn(turn).await.unwrap();
                id = Some(pending.conversation.id);
                let mut response = pending.assistant_message;
                response.content = format!("Answer {number}");
                response.status = if number == 76 {
                    MessageStatus::Stopped
                } else {
                    MessageStatus::Complete
                };
                store.finalize(response).await.unwrap();
            }
            let id = id.unwrap();
            let another = store.begin_turn(input(None)).await.unwrap();
            assert_eq!(
                store
                    .transcript(another.conversation.id)
                    .await
                    .unwrap()
                    .messages[1]
                    .status,
                MessageStatus::Streaming
            );
            let transcript = store.transcript(id).await.unwrap();
            assert_eq!(transcript.title, "Context and paging");
            assert_eq!(transcript.messages.len(), 152);
            let hits = store.find_in_conversation(id, "E".into()).await.unwrap();
            assert_eq!(hits.len(), 152);
            for (sequence, entry) in (0..).zip(&hits) {
                assert_eq!(entry.message_sequence.0, sequence);
                let highlight = entry.snippet_highlights[0].clone();
                assert_eq!(&entry.snippet[highlight], "e");
            }
            let oldest_match = &hits[0];
            let page = store
                .load_around(id, oldest_match.message_sequence)
                .await
                .unwrap();
            assert_eq!(page.page.messages[0].message.id, oldest_match.message_id);
            assert!(page.page.has_newer);
            let (turns, remainder) = transcript.messages.as_chunks::<2>();
            assert_eq!(remainder, []);
            for (number, [question, answer]) in (1..=76).zip(turns) {
                assert_eq!(question.content, format!("Question {number}"));
                assert_eq!(question.role, magenta_core::MessageRole::User);
                assert_eq!(answer.content, format!("Answer {number}"));
                assert_eq!(answer.role, magenta_core::MessageRole::Assistant);
                assert_eq!(answer.image_count, 0);
            }
            assert_eq!(transcript.messages[151].status, MessageStatus::Stopped);
            store.delete(id).await.unwrap();
            assert_eq!(
                store.transcript(id).await.unwrap_err().kind,
                StorageErrorKind::NotFound
            );
        }
    });
}

#[test]
fn find_returns_literal_matches_and_utf8_highlights_in_the_matching_excerpt() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let store = SqliteConversationStore::new(directory.path().join("history.sqlite3"));
        store.initialize().await.unwrap();
        let mut turn = input(None);
        turn.prompt = format!("{} İ% & İ% {}", "é".repeat(300), "é".repeat(300));
        let started = store.begin_turn(turn).await.unwrap();
        let id = started.conversation.id;
        let found = store.find_in_conversation(id, "İ%".into()).await.unwrap();
        assert_eq!(found.len(), 1);
        let found = &found[0];
        assert!(found.snippet.starts_with('…'));
        assert!(found.snippet.ends_with('…'));
        assert_eq!(
            found
                .snippet_highlights
                .iter()
                .map(|range| &found.snippet[range.clone()])
                .collect::<Vec<_>>(),
            ["İ%", "İ%"]
        );
        assert_eq!(
            store.find_in_conversation(id, "  ".into()).await.unwrap(),
            []
        );
    });
}
