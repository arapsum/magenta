use std::{
    fs,
    path::{Path, PathBuf},
};

use magenta_core::{AgentMemoryStore, ConversationStore, StorageErrorKind};
use magenta_storage::{TursoAgentDatabase, TursoAppStore};
use rusqlite::Connection;

fn make_wal_fixture(path: &Path, sql: &str) {
    let writer_directory = tempfile::tempdir().unwrap();
    let writer_path = writer_directory.path().join("writer.db");
    let writer = Connection::open(&writer_path).unwrap();
    writer
        .execute_batch("PRAGMA journal_mode=WAL; PRAGMA wal_autocheckpoint=0;")
        .unwrap();
    writer.execute_batch(sql).unwrap();

    // Preserve committed frames as a process crash would leave them.
    fs::copy(&writer_path, path).unwrap();
    fs::copy(
        writer_directory.path().join("writer.db-wal"),
        path.with_file_name(format!(
            "{}-wal",
            path.file_name().unwrap().to_str().unwrap()
        )),
    )
    .unwrap();
}

fn database_files(path: &Path) -> Vec<Option<Vec<u8>>> {
    ["", "-wal", "-shm", "-journal"]
        .iter()
        .map(|suffix| {
            let mut name = path.file_name().unwrap().to_owned();
            name.push(suffix);
            let candidate = path.with_file_name(name);
            candidate.exists().then(|| fs::read(candidate).unwrap())
        })
        .collect()
}

fn backups(directory: &Path) -> Vec<PathBuf> {
    fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.is_dir()
                && path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("app-db-backup-")
        })
        .map(|path| path.join("magenta.db"))
        .collect()
}

fn read_version(path: &Path, component: &str) -> i64 {
    Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT version FROM _magenta_schema WHERE component=?1",
            [component],
            |row| row.get(0),
        )
        .unwrap()
}

fn index_exists(path: &Path, index: &str) -> bool {
    Connection::open(path)
        .unwrap()
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='index' AND name=?1)",
            [index],
            |row| row.get(0),
        )
        .unwrap()
}

#[test]
fn newer_app_schema_in_wal_leaves_database_and_sidecars_untouched() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    make_wal_fixture(
        &path,
        "CREATE TABLE _magenta_schema(component TEXT PRIMARY KEY, version INTEGER NOT NULL);
         INSERT INTO _magenta_schema VALUES ('app', 10);
         CREATE TABLE conversations(id INTEGER PRIMARY KEY, updated_at INTEGER NOT NULL);
         CREATE INDEX conversation_recency ON conversations(updated_at);",
    );
    let before = database_files(&path);

    let store = TursoAppStore::new(path.clone());
    let error = smol::block_on(store.initialize()).unwrap_err();

    assert_eq!(error.kind, StorageErrorKind::UnsupportedVersion);
    assert_eq!(database_files(&path), before);
    assert_eq!(backups(directory.path()), [] as [PathBuf; 0]);
    assert!(index_exists(&path, "conversation_recency"));
}

#[test]
fn newer_agent_schema_in_wal_leaves_database_and_sidecars_untouched() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().join("workspace");
    let store = TursoAgentDatabase::new(directory.path().join("projects"));
    let path = store.database_path(&root);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    make_wal_fixture(
        &path,
        "CREATE TABLE _magenta_schema(component TEXT PRIMARY KEY, version INTEGER NOT NULL);
         INSERT INTO _magenta_schema VALUES ('agent', 2);",
    );
    let before = database_files(&path);

    let error = smol::block_on(store.memory_candidates(root)).unwrap_err();

    assert_eq!(error.kind, StorageErrorKind::UnsupportedVersion);
    assert_eq!(database_files(&path), before);
    assert_eq!(read_version(&path, "agent"), 2);
}

const APP_V2_SCHEMA: &str = "
    CREATE TABLE _magenta_schema(component TEXT PRIMARY KEY, version INTEGER NOT NULL);
    INSERT INTO _magenta_schema VALUES ('app', 2);
    CREATE TABLE conversations(
        id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, generation TEXT NOT NULL,
        mode TEXT NOT NULL, workspace_root BLOB, pinned INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL, updated_at INTEGER NOT NULL
    );
    CREATE INDEX conversation_recency ON conversations(updated_at);
    CREATE TABLE messages(
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        conversation_id INTEGER NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
        sequence INTEGER NOT NULL, role TEXT NOT NULL, content TEXT NOT NULL, status TEXT NOT NULL,
        generation TEXT NOT NULL, outcome TEXT, failure TEXT,
        omitted_context_messages INTEGER NOT NULL DEFAULT 0, thinking_duration_ms INTEGER,
        created_at INTEGER NOT NULL, UNIQUE(conversation_id, sequence)
    );
    INSERT INTO conversations(id,title,generation,mode,created_at,updated_at)
        VALUES (1,'History','{}','chat',1,2);
    INSERT INTO messages(id,conversation_id,sequence,role,content,status,generation,created_at)
        VALUES (1,1,0,'assistant','Committed in the WAL','streaming','{}',2);
";

#[test]
fn migration_publishes_verified_schema_and_keeps_a_readable_wal_backup() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    make_wal_fixture(&path, APP_V2_SCHEMA);
    let before = database_files(&path);
    let store = TursoAppStore::new(path.clone());
    smol::block_on(store.initialize()).unwrap();

    let backups = backups(directory.path());
    assert_eq!(backups.len(), 1);
    let backup = &backups[0];
    assert_eq!(database_files(backup), before);
    assert_eq!(read_version(backup, "app"), 2);
    assert!(index_exists(backup, "conversation_recency"));
    assert_eq!(read_version(&path, "app"), 9);
    assert!(!index_exists(&path, "conversation_recency"));
    let read_message = |path: &Path| {
        Connection::open(path)
            .unwrap()
            .query_row("SELECT content, status FROM messages", (), |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .unwrap()
    };
    assert_eq!(
        read_message(&path),
        ("Committed in the WAL".into(), "stopped".into())
    );
    assert_eq!(
        read_message(backup),
        ("Committed in the WAL".into(), "streaming".into())
    );

    drop(store);
    smol::block_on(TursoAppStore::new(path).initialize()).unwrap();
    assert_eq!(self::backups(directory.path()).len(), 1);
}

#[test]
fn failed_migration_leaves_original_unchanged_and_keeps_the_backup() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    // Simulate a failed earlier upgrade that already added the new column.
    make_wal_fixture(
        &path,
        &format!("{APP_V2_SCHEMA} ALTER TABLE messages ADD COLUMN command_id TEXT;"),
    );
    let before = database_files(&path);

    assert!(smol::block_on(TursoAppStore::new(path.clone()).initialize()).is_err());

    assert_eq!(database_files(&path), before);
    let backups = backups(directory.path());
    assert_eq!(backups.len(), 1);
    assert_eq!(database_files(&backups[0]), before);
    assert_eq!(read_version(&path, "app"), 2);
    assert!(index_exists(&path, "conversation_recency"));
}

#[test]
fn version_four_archive_migration_leaves_original_on_failure_and_can_retry() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    let store = TursoAppStore::new(path.clone());
    smol::block_on(store.initialize()).unwrap();
    drop(store);

    let configure = |sql| Connection::open(&path).unwrap().execute_batch(sql).unwrap();
    configure(
        "DROP TABLE message_bookmarks;
         DROP TABLE conversation_archives;
         UPDATE _magenta_schema SET version=4 WHERE component='app';",
    );
    let before = database_files(&path);
    let store = TursoAppStore::new(path.clone());
    assert!(smol::block_on(store.initialize()).is_err());
    assert_eq!(database_files(&path), before);
    assert_eq!(read_version(&path, "app"), 4);
    let original_backups = backups(directory.path());
    assert_eq!(original_backups.len(), 1);
    assert_eq!(database_files(&original_backups[0]), before);

    configure("DROP TABLE conversation_branches;");
    smol::block_on(async {
        store.initialize().await.unwrap();
        assert_eq!(store.archived_summaries().await.unwrap(), []);
    });
    assert_eq!(read_version(&path, "app"), 9);
    assert_eq!(backups(directory.path()).len(), 2);
    assert_eq!(read_version(&original_backups[0], "app"), 4);
}

#[test]
fn version_five_bookmark_migration_retains_the_original_and_verified_backup_on_failure() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    let store = TursoAppStore::new(path.clone());
    smol::block_on(store.initialize()).unwrap();
    drop(store);

    let configure = |sql| Connection::open(&path).unwrap().execute_batch(sql).unwrap();
    configure("UPDATE _magenta_schema SET version=5 WHERE component='app';");
    let before = database_files(&path);
    let store = TursoAppStore::new(path.clone());
    assert!(smol::block_on(store.initialize()).is_err());
    assert_eq!(database_files(&path), before);
    let saved = backups(directory.path());
    assert_eq!(saved.len(), 1);
    assert_eq!(database_files(&saved[0]), before);
    assert_eq!(read_version(&path, "app"), 5);

    configure("DROP TABLE message_bookmarks;");
    smol::block_on(async {
        store.initialize().await.unwrap();
        assert_eq!(store.bookmarks(String::new(), 50).await.unwrap(), []);
    });
    assert_eq!(read_version(&path, "app"), 9);
    assert_eq!(read_version(&saved[0], "app"), 5);
    assert_eq!(backups(directory.path()).len(), 2);
}
