use super::*;

#[test]
fn version_four_migration_backfills_full_text_indexes() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.sqlite3");
        let store = SqliteConversationStore::new(path.clone());
        store.initialize().await.unwrap();
        let pending = store.begin_turn(input(None)).await.unwrap();
        drop(store);

        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch(
                r"
                    DROP TRIGGER conversation_fts_insert;
                    DROP TRIGGER conversation_fts_delete;
                    DROP TRIGGER conversation_fts_update;
                    DROP TRIGGER message_fts_insert;
                    DROP TRIGGER message_fts_delete;
                    DROP TRIGGER message_fts_update;
                    DROP TABLE conversation_fts;
                    DROP TABLE message_fts;
                    DROP TABLE conversation_archives;
                    DROP TABLE conversation_branches;
                    DROP TABLE message_bookmarks;
                    DROP INDEX assistant_trace_order;
                    DROP TABLE assistant_traces;
                    CREATE TABLE agent_activities (
                        id INTEGER PRIMARY KEY AUTOINCREMENT,
                        run_id INTEGER NOT NULL REFERENCES agent_runs(id) ON DELETE CASCADE,
                        sequence INTEGER NOT NULL,
                        kind TEXT NOT NULL,
                        call_id TEXT NOT NULL,
                        tool_name TEXT NOT NULL,
                        status TEXT NOT NULL,
                        summary TEXT NOT NULL,
                        detail TEXT NOT NULL,
                        created_at INTEGER NOT NULL,
                        UNIQUE (run_id, sequence)
                    );
                    CREATE INDEX agent_activity_order ON agent_activities(run_id, sequence);
                    ALTER TABLE messages DROP COLUMN omitted_context_messages;
                    ALTER TABLE messages DROP COLUMN failure;
                    ALTER TABLE messages DROP COLUMN thinking_duration_ms;
                    ALTER TABLE messages DROP COLUMN command_id;
                    PRAGMA user_version = 4;
                ",
            )
            .unwrap();
        drop(connection);

        let migrated = SqliteConversationStore::new(path);
        migrated.initialize().await.unwrap();
        let matches = migrated.search("main".into(), 10).await.unwrap();
        assert_eq!(matches[0].conversation_id, pending.conversation.id);
        assert_eq!(matches[0].message_id, Some(pending.user_message.id));
    });
}

#[test]
fn version_eight_migration_adds_nullable_command_ids() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.sqlite3");
        let store = SqliteConversationStore::new(path.clone());
        store.initialize().await.unwrap();
        let pending = store.begin_turn(input(None)).await.unwrap();
        drop(store);

        let connection = rusqlite::Connection::open(&path).unwrap();
        connection
            .execute_batch(
                "ALTER TABLE messages DROP COLUMN command_id;
                 DROP TABLE conversation_archives;
                 DROP TABLE conversation_branches;
                 DROP TABLE message_bookmarks;
                 PRAGMA user_version = 8;",
            )
            .unwrap();
        drop(connection);

        let migrated = SqliteConversationStore::new(path.clone());
        migrated.initialize().await.unwrap();
        assert_eq!(
            migrated
                .load(pending.conversation.id)
                .await
                .unwrap()
                .page
                .messages[0]
                .message
                .command_id,
            None
        );
        let connection = rusqlite::Connection::open(path).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 12);
    });
}

#[test]
fn archive_migration_from_version_ten_is_atomic_and_retries_after_failure() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.sqlite3");
        let store = SqliteConversationStore::new(path.clone());
        store.initialize().await.unwrap();
        let turn = store.begin_turn(input(None)).await.unwrap();
        drop(store);

        let configure = |sql| {
            rusqlite::Connection::open(&path)
                .unwrap()
                .execute_batch(sql)
                .unwrap();
        };
        configure(
            "DROP TABLE message_bookmarks; DROP TABLE conversation_archives; PRAGMA user_version = 10;",
        );
        let store = SqliteConversationStore::new(path.clone());
        assert!(store.initialize().await.is_err());

        let connection = rusqlite::Connection::open(&path).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        let archives_exists: bool = connection
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='conversation_archives')",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let status: String = connection
            .query_row(
                "SELECT status FROM messages WHERE id=?1",
                [turn.assistant_message.id.0],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(version, 10);
        assert!(!archives_exists);
        assert_eq!(status, "streaming");
        drop(connection);

        configure("DROP TABLE conversation_branches;");
        store.initialize().await.unwrap();
        assert_eq!(store.archived_summaries().await.unwrap(), []);
        assert_eq!(store.summaries().await.unwrap()[0].id, turn.conversation.id);
        store
            .set_archived(turn.conversation.id, true)
            .await
            .unwrap();
        assert_eq!(
            store.archived_summaries().await.unwrap()[0].id,
            turn.conversation.id
        );
    });
}

#[test]
fn bookmark_migration_from_version_eleven_rolls_back_and_preserves_messages() {
    smol::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("history.sqlite3");
        let store = SqliteConversationStore::new(path.clone());
        store.initialize().await.unwrap();
        let turn = store.begin_turn(input(None)).await.unwrap();
        drop(store);

        let connection = rusqlite::Connection::open(&path).unwrap();
        connection.pragma_update(None, "user_version", 11).unwrap();
        drop(connection);
        let store = SqliteConversationStore::new(path.clone());
        // The new table name is occupied, as if a previous manual upgrade failed.
        assert!(store.initialize().await.is_err());

        let connection = rusqlite::Connection::open(&path).unwrap();
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        let status: String = connection
            .query_row(
                "SELECT status FROM messages WHERE id=?1",
                [turn.assistant_message.id.0],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(version, 11);
        assert_eq!(status, "streaming");
        connection
            .execute_batch("DROP TABLE message_bookmarks;")
            .unwrap();
        drop(connection);

        store.initialize().await.unwrap();
        assert_eq!(store.bookmarks(String::new(), 50).await.unwrap(), []);
        let id = turn.conversation.id;
        let answer = turn.assistant_message.id;
        store.set_bookmarked(id, answer, true).await.unwrap();
        assert_eq!(store.bookmarked_messages(id).await.unwrap(), [answer]);
    });
}
