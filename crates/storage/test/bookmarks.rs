use std::path::Path;

use magenta_core::{
    ConversationSearchResult, ConversationStore, MessageId, MessageStatus, PreparedTurn,
    StorageErrorKind,
};
use magenta_storage::{SqliteConversationStore, TursoAppStore};

use super::input;

fn open(path: &Path, turso: bool) -> Box<dyn ConversationStore> {
    if turso {
        Box::new(TursoAppStore::new(path.to_owned()))
    } else {
        Box::new(SqliteConversationStore::new(path.to_owned()))
    }
}

async fn completed(store: &dyn ConversationStore, turn: &PreparedTurn, answer: &str) {
    let mut message = turn.assistant_message.clone();
    message.status = MessageStatus::Complete;
    message.content = answer.into();
    store.finalize(message).await.unwrap();
}

fn messages(hits: &[ConversationSearchResult]) -> Vec<MessageId> {
    hits.iter().map(|hit| hit.message_id.unwrap()).collect()
}

#[test]
fn bookmarks_reopen_the_exact_saved_messages_across_pages() {
    smol::block_on(async {
        for turso in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("history.db");
            let store = open(&path, turso);
            store.initialize().await.unwrap();
            let mut first = input(None);
            first.title = "İlk workbook".into();
            first.prompt = "Check the original attachment".into();
            let first = store.begin_turn(first).await.unwrap();
            let id = first.conversation.id;
            let question = first.user_message.id;
            let answer = first.assistant_message.id;

            assert_eq!(
                store
                    .set_bookmarked(id, answer, true)
                    .await
                    .unwrap_err()
                    .kind,
                StorageErrorKind::Conflict
            );
            store.set_bookmarked(id, question, true).await.unwrap();
            completed(
                store.as_ref(),
                &first,
                &format!("{} Lantern %100", "é".repeat(350)),
            )
            .await;
            store.set_bookmarked(id, answer, true).await.unwrap();
            // An idempotent save leaves the older bookmark in its original position.
            store.set_bookmarked(id, question, true).await.unwrap();

            for _ in 0..26 {
                let turn = store.begin_turn(input(Some(id))).await.unwrap();
                completed(store.as_ref(), &turn, "Later reply").await;
            }
            assert!(store.load(id).await.unwrap().page.has_older);
            drop(store);

            let store = open(&path, turso);
            store.initialize().await.unwrap();
            let all = store.bookmarks("  ".into(), 10).await.unwrap();
            assert_eq!(messages(&all), [answer, question]);
            assert_eq!(
                store.bookmarked_messages(id).await.unwrap(),
                [question, answer]
            );
            assert_eq!(all[0].message_sequence, Some(first.assistant_sequence));
            let page = store
                .load_around(id, first.assistant_sequence)
                .await
                .unwrap()
                .page;
            assert!(
                page.messages
                    .iter()
                    .any(|message| message.message.id == answer)
            );
            assert!(page.has_newer);

            let title = store.bookmarks("i\u{307}LK".into(), 2).await.unwrap();
            assert_eq!(messages(&title), [answer, question]);
            assert_eq!(&title[0].title[title[0].title_highlights[0].clone()], "İlk");
            let body = store.bookmarks(" LANTERN %100  ".into(), 1).await.unwrap();
            assert_eq!(messages(&body), [answer]);
            assert_eq!(
                &body[0].snippet[body[0].snippet_highlights[0].clone()],
                "Lantern %100"
            );
            let older_match = store
                .bookmarks("original attachment".into(), 1)
                .await
                .unwrap();
            assert_eq!(messages(&older_match), [question]);
            assert_eq!(
                messages(&store.bookmarks(String::new(), 1).await.unwrap()),
                [answer]
            );
            assert_eq!(store.bookmarks(String::new(), 0).await.unwrap(), []);
        }
    });
}

#[test]
fn archives_hide_bookmarks_and_branches_have_their_own() {
    smol::block_on(async {
        for turso in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("history.db");
            let store = open(&path, turso);
            store.initialize().await.unwrap();
            let source = store.begin_turn(input(None)).await.unwrap();
            let id = source.conversation.id;
            let answer = source.assistant_message.id;
            completed(store.as_ref(), &source, "Bookmark this answer").await;
            let branch = store.branch(id, answer).await.unwrap();
            let branch_id = branch.conversation.id;

            assert_eq!(
                store
                    .set_bookmarked(branch_id, answer, true)
                    .await
                    .unwrap_err()
                    .kind,
                StorageErrorKind::NotFound
            );
            store.set_bookmarked(id, answer, true).await.unwrap();
            store.set_archived(id, true).await.unwrap();
            assert_eq!(store.bookmarks("bookmark".into(), 10).await.unwrap(), []);
            assert_eq!(store.bookmarked_messages(id).await.unwrap(), [answer]);
            store.set_archived(id, false).await.unwrap();
            assert_eq!(
                messages(&store.bookmarks("bookmark".into(), 10).await.unwrap()),
                [answer]
            );

            let later_branch = store.branch(id, answer).await.unwrap();
            assert_eq!(
                store
                    .bookmarked_messages(later_branch.conversation.id)
                    .await
                    .unwrap(),
                []
            );
            let branch_answer = branch.page.messages.last().unwrap().message.id;
            store
                .set_bookmarked(branch_id, branch_answer, true)
                .await
                .unwrap();
            store.set_bookmarked(id, answer, false).await.unwrap();
            store.set_bookmarked(id, answer, false).await.unwrap();
            assert_eq!(store.bookmarked_messages(id).await.unwrap(), []);
            store.set_bookmarked(id, answer, true).await.unwrap();
            store.delete(id).await.unwrap();
            let replacement = store.begin_turn(input(None)).await.unwrap();
            assert_ne!(replacement.conversation.id, id);
            assert_ne!(replacement.assistant_message.id, answer);
            assert_eq!(
                messages(&store.bookmarks(String::new(), 10).await.unwrap()),
                [branch_answer]
            );
            drop(store);

            let store = open(&path, turso);
            store.initialize().await.unwrap();
            assert_eq!(
                store
                    .bookmarked_messages(replacement.conversation.id)
                    .await
                    .unwrap(),
                []
            );
            assert_eq!(
                store.bookmarked_messages(branch_id).await.unwrap(),
                [branch_answer]
            );
            store.delete(branch_id).await.unwrap();
            assert_eq!(store.bookmarks(String::new(), 10).await.unwrap(), []);
            drop(store);
            let database = rusqlite::Connection::open(path).unwrap();
            let retained: u64 = database
                .query_row("SELECT COUNT(*) FROM message_bookmarks", [], |row| {
                    row.get(0)
                })
                .unwrap();
            assert_eq!(retained, 0);
        }
    });
}

#[test]
fn reopening_a_pre_bookmark_backup_cannot_keep_links_to_reused_ids() {
    smol::block_on(async {
        for turso in [false, true] {
            let directory = tempfile::tempdir().unwrap();
            let path = directory.path().join("history.db");
            let backup = directory.path().join("pre-bookmark.db");
            let store = open(&path, turso);
            store.initialize().await.unwrap();
            drop(store);

            // Reconstruct a matching closed backup from the preceding schema.
            rusqlite::Connection::open(&path)
                .unwrap()
                .backup(rusqlite::MAIN_DB, &backup, rusqlite::backup::NO_PROGRESS)
                .unwrap();
            let snapshot = rusqlite::Connection::open(&backup).unwrap();
            snapshot
                .execute_batch("DROP TABLE message_bookmarks;")
                .unwrap();
            snapshot
                .execute_batch(if turso {
                    "UPDATE _magenta_schema SET version=5 WHERE component='app';"
                } else {
                    "PRAGMA user_version=11;"
                })
                .unwrap();
            drop(snapshot);

            let store = open(&path, turso);
            store.initialize().await.unwrap();
            let later = store.begin_turn(input(None)).await.unwrap();
            store
                .set_bookmarked(later.conversation.id, later.user_message.id, true)
                .await
                .unwrap();
            drop(store);

            let mut restored = rusqlite::Connection::open(&path).unwrap();
            restored
                .restore(rusqlite::MAIN_DB, backup, rusqlite::backup::NO_PROGRESS)
                .unwrap();
            drop(restored);
            let store = open(&path, turso);
            store.initialize().await.unwrap();
            let replacement = store.begin_turn(input(None)).await.unwrap();
            assert_eq!(replacement.conversation.id, later.conversation.id);
            assert_eq!(replacement.user_message.id, later.user_message.id);
            assert_eq!(store.bookmarks(String::new(), 10).await.unwrap(), []);
            assert_eq!(
                store
                    .bookmarked_messages(replacement.conversation.id)
                    .await
                    .unwrap(),
                []
            );
        }
    });
}
