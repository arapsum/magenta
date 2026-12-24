use super::*;
use magenta_core::conversation_title::fallback_from_prompt;
use magenta_storage::TursoAppStore;

const TREES: &str = "when did the first trees start to appear on Earth?";
const JVM: &str = "how does the JVM work?";

fn store(path: &Path, turso: bool) -> Box<dyn ConversationStore> {
    if turso {
        Box::new(TursoAppStore::new(path.to_owned()))
    } else {
        Box::new(SqliteConversationStore::new(path.to_owned()))
    }
}

fn opening(prompt: &str) -> BeginTurn {
    BeginTurn {
        title: fallback_from_prompt(prompt, ""),
        title_pending: true,
        prompt: prompt.into(),
        ..input(None)
    }
}

async fn interrupted_history(store: &dyn ConversationStore) -> [ConversationId; 3] {
    store.initialize().await.unwrap();
    let failed = store.begin_turn(opening(TREES)).await.unwrap();
    let trees = failed.conversation.id;
    let mut answer = failed.assistant_message;
    let first = answer.id;
    answer.status = MessageStatus::Failed;
    store.finalize(answer).await.unwrap();
    let retry = store
        .begin_retry(trees, first, failed.conversation.generation, 0)
        .await
        .unwrap();
    let mut answer = retry.assistant_message;
    answer.content = "The first known trees…".into();
    answer.status = MessageStatus::Complete;
    store.finalize(answer).await.unwrap();
    let mut followup = store
        .begin_turn(input(Some(trees)))
        .await
        .unwrap()
        .assistant_message;
    followup.status = MessageStatus::Complete;
    store.finalize(followup).await.unwrap();

    let jvm = store
        .begin_turn(opening(JVM))
        .await
        .unwrap()
        .conversation
        .id;
    let named = store
        .begin_turn(opening("My other question"))
        .await
        .unwrap()
        .conversation
        .id;
    store.rename(named, "Keep this label".into()).await.unwrap();
    [trees, jvm, named] // Leave the latter two streams unfinished, as on a hard exit.
}

#[test]
fn upgrade_recognizes_interrupted_openings_even_after_a_successful_retry() {
    smol::block_on(async {
        for turso in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("history.db");
            let [trees, jvm, named] = interrupted_history(store(&path, turso).as_ref()).await;
            let db = rusqlite::Connection::open(&path).unwrap();
            db.execute_batch("ALTER TABLE conversations DROP COLUMN title_pending;")
                .unwrap();
            db.execute_batch(if turso {
                "UPDATE _magenta_schema SET version=8 WHERE component='app';"
            } else {
                "PRAGMA user_version=12;"
            })
            .unwrap();
            drop(db);

            let upgraded = store(&path, turso);
            upgraded.initialize().await.unwrap();
            assert_eq!(
                upgraded.load(jvm).await.unwrap().page.messages[1]
                    .message
                    .status,
                MessageStatus::Stopped
            );
            assert_eq!(
                upgraded
                    .pending_title(jvm)
                    .await
                    .unwrap()
                    .unwrap()
                    .opening_prompt,
                JVM
            );
            assert!(upgraded.pending_title(named).await.unwrap().is_none());
            let saved = upgraded.pending_title(trees).await.unwrap().unwrap();
            assert_eq!(saved.opening_prompt, TREES);
            assert_eq!(saved.current, "when did the first trees…");
            assert_eq!(
                upgraded
                    .summaries()
                    .await
                    .unwrap()
                    .iter()
                    .filter(|s| s.title_pending)
                    .count(),
                2
            );
            assert!(
                upgraded
                    .rename_if_current(trees, saved.current, "Origins of Early Trees".into())
                    .await
                    .unwrap()
            );
            drop(upgraded);

            let reopened = store(&path, turso);
            reopened.initialize().await.unwrap();
            assert!(reopened.pending_title(trees).await.unwrap().is_none());
            assert_eq!(
                reopened.load(trees).await.unwrap().conversation.title,
                "Origins of Early Trees"
            );
            assert_eq!(
                reopened.load(named).await.unwrap().conversation.title,
                "Keep this label"
            );
            assert!(reopened.pending_title(jvm).await.unwrap().is_some());
        }
    });
}

#[test]
fn pending_titles_are_bounded_and_a_settled_label_cannot_be_replaced_even_if_identical() {
    smol::block_on(async {
        for turso in [true, false] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("history.db");
            let db = store(&path, turso);
            db.initialize().await.unwrap();
            let turn = db.begin_turn(opening(&"木".repeat(4_001))).await.unwrap();
            let id = turn.conversation.id;
            let mut answer = turn.assistant_message;
            answer.status = MessageStatus::Complete;
            db.finalize(answer).await.unwrap();
            db.set_archived(id, true).await.unwrap();
            assert!(db.pending_title(id).await.unwrap().is_none());
            db.set_archived(id, false).await.unwrap();
            let saved = db.pending_title(id).await.unwrap().unwrap();
            assert_eq!(saved.opening_prompt, "木".repeat(4_000));
            assert_eq!(saved.generation, turn.conversation.generation);
            db.rename(id, saved.current.clone()).await.unwrap();
            assert!(
                !db.rename_if_current(id, saved.current, "Stale suggestion".into())
                    .await
                    .unwrap()
            );

            let other = db.begin_turn(opening(JVM)).await.unwrap().conversation.id;
            assert!(
                db.rename_if_current(other, JVM.into(), JVM.into())
                    .await
                    .unwrap()
            );
            assert!(
                !db.rename_if_current(other, JVM.into(), "Late suggestion".into())
                    .await
                    .unwrap()
            );
            assert!(
                db.summaries()
                    .await
                    .unwrap()
                    .iter()
                    .all(|s| !s.title_pending)
            );
        }
    });
}
