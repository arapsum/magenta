# magenta-storage

Local persistence adapters for Magenta: Turso application and agent databases,
managed image attachments, notes, saved searches, prompts, local embeddings and TOML
settings. Core traits remain the public boundary.
[Workspace overview](../../README.md).

## Transcript snapshots

Both conversation adapters implement `ConversationStore::transcript` with
the same ordered query. Each read returns the saved title, message roles,
text, statuses and image counts in one snapshot across all pages. The
query leaves image data, paths, traces, provider settings and diagnostics
out of the result. A streaming row is visible to the caller so it can
decline an incomplete export.

## Activity history

The two conversation adapters use [shared projections](src/activity.rs) over
existing tables. `reply_activity` uses the run’s workspace root, excludes
streaming replies and branch copies, and returns up to 20,000 results.
`tool_activity` returns up to 100 matching tool events, newest first. Both
return a flag when additional rows match. The query reads event metadata
without fetching tool arguments or output. [Persistence tests](test/persistence/activity.rs)
exercise both adapters. These views add no database files or migrations.

## Public API and initialization

- `TursoAppStore::new(path)` is the primary `ConversationStore` and
  `ProjectStore` and `ProjectOrganizationStore`. Desktop opens it as `magenta.db`.
- `TursoAgentDatabase::new(projects_directory)` implements project-scoped
  memory, code-index, content-cache, and AgentFS-session ports. Root bytes are
  SHA-256 keyed so data is isolated by project.
- `LocalEmbeddingProvider` loads and caches `AllMiniLML6V2` on a worker.
  Concurrent requests share one load. Retrieval uses lexical ranking while
  the model loads. After a failure, a request can retry after one minute.
- `SqliteConversationStore` remains temporarily available for regression tests
  and comparison. The desktop does not import the old `conversations.sqlite3`.
- `TomlSettingsStore::new(path)` implements `SettingsStore`. It needs no separate
  initialization; loading a missing file returns `AppSettings::default()`.
- [`JsonSavedSearchStore::new(path)`](src/saved_searches.rs) stores an
  explicit list of queries in `saved-searches.json`. Additions and removals
  use the [same writer lock and atomic replacement](src/library.rs) as
  notes and prompts. The library contains no search results.
- [`JsonNoteStore::new(path)`](src/notes.rs) stores Markdown revisions
  and source identities in a versioned JSON file. The separate writer
  lock survives atomic replacement. A save with an outdated revision count
  fails without dropping the intervening edit. See [note tests](test/notes.rs).
- [`JsonPromptStore::new(path)`](src/prompts.rs) implements `PromptStore`.
  Reading a missing file returns an empty library. Version 1 stores a
  `templates` array with a `name` and an unexpanded `body` for each entry.
  Writers take the sibling `.lock`, compare the caller's snapshot to the
  saved templates and atomically replace the file via a private temporary
  file. Invalid data, unsupported versions and stale snapshots block writes.
  See the [persistence and concurrency checks](test/prompts.rs).

Constructors accept paths rather than choosing user directories. The desktop
crate supplies the production locations listed in the
[project README](../../README.md#local-data-and-settings).

## Turso and agent data

[turso_app](src/turso_app/mod.rs) implements primary conversation/project
persistence with local Turso and `_magenta_schema` version **9**. Immediate
transactions retain the existing atomic turn lifecycle. Search uses portable
`LIKE` queries. [Project history](test/attachments.rs) binds the saved root
as bytes before applying the result limit. Both conversation adapters use
the same filter for active and archived searches.

Version 7 adds [project preferences and groups](src/turso_app/organization.rs).
The folder registration owns its display name, pin and group membership.
Groups store their own collapsed state. Forgetting a registration drops its
preferences and keeps its conversations. Removing a group leaves its folders
registered. See the [restart and migration tests](test/turso/organization.rs).

Version 8 adds optional colors and visibility to those preferences. The
upgrade explicitly fills in the visible default for older registrations.
[File bookmarks](src/turso_app/landmarks.rs) use the registration’s
binary root, a relative UTF-8 path and a zero-based line as the key. They
retain a name and column, without file contents. Saving or removing a
bookmark returns the new list in the same transaction. Forgetting the
project cascades to its [bookmarks](test/turso/landmarks.rs).

Version 9 records whether an automatic title is pending in the same transaction
as the opening turn. The [upgrade](src/migrations/titles.rs) marks older chats
only when a failed or stopped opening still has its exact prompt-based title.
Branches and named tasks keep their labels. A manual rename or a successful
conditional title write clears the flag even when the text is unchanged.
[Tests](test/persistence/titles.rs) cover both adapters.

The desktop store takes an exclusive OS lock on a sibling `magenta.db.lock`
before migration or interrupted-response recovery. Its clones and in-flight
writes keep ownership until they finish. A second owner gets `Conflict`.
The file remains on disk after exit so all opens use the same lock. Never
delete it to bypass a live owner.

Both Turso adapters check the schema version before the first write. A database
created by a newer Magenta returns `UnsupportedVersion`. Before a history
upgrade or legacy index repair, Magenta verifies and retains a copy of the
database and its pending journal files in a sibling `app-db-backup-*`
directory. Magenta upgrades a separate copy and installs it in a single
database transaction after verifying its integrity. A failed upgrade leaves
the original history and backup available.

Each agent run records the project root supplied when its assistant response is
created. Retry and regeneration require that the response belongs to the
conversation's current mode and project. Older runs inherit the conversation's
saved project when their database is upgraded.

[agent_database](src/agent_database/mod.rs) creates `agent.db` beneath
`projects/<root-hash>/`. It stores reviewed/candidate memories, hybrid lexical
and cosine retrieval data, incremental code chunks, bounded content-cache
versions, and AgentFS session state. Cache retention is three versions per path
and 256 MiB per project database.

Workspace review recovery lists running and awaiting-review sessions in
existing agent databases, ordered by most recent update. The application
store looks up the exact terminal assistant response and checks its saved agent
run against the conversation's current project. Discovery does not create
agent databases or change stored session or message records.

## Legacy SQLite turn lifecycle

[src/lib.rs](src/lib.rs) implements the ports. Connections enable foreign keys,
a five-second busy timeout, and WAL journaling during initialization. Immediate
transactions protect turn preparation, and a partial unique index permits only
one streaming assistant per conversation.

[turns.rs](src/turns.rs) handles these distinct operations:

- `begin_turn`: import user input, select budgeted context, and commit a user
  message plus assistant placeholder before provider execution.
- `begin_regeneration`: reset the addressed assistant for replacement output.
- `begin_retry`: retain the failed assistant and append a new assistant attempt
  using context strictly before the failed response.
- `finalize` in `lib.rs`: save terminal text, outcome, failure metadata and agent
  run status for the addressed streaming response.

[records.rs](src/records.rs) maps rows to domain values and reads up to
50-message pages, including pages around a search match. Provider context
queries completed messages independently of the visible page, then uses core's
whole-turn budget selector. Failed/stopped partial output is excluded. Context
queries currently materialize eligible history before selection; the rendered
page limit is not a bound on that temporary worker allocation.

SQLite FTS5 indexes titles and message content. [search.rs](src/search.rs) builds
search results with snippets and highlights; triggers keep indexes in sync
with normal writes. Renaming preserves pin/recency state. Conditional rename
prevents a generated title from replacing a concurrent manual rename.

[Thread history](src/history/mod.rs) shares SQL and literal match semantics
between stores. The [archive and branch tables](src/history/schema.sql)
keep archived chats out of ordinary summaries and searches and retain
source identities even after deletion. Branches copy the saved prefix,
including independently owned managed files. Older unmanaged references
retain their paths. Commands, traces, project access and review records
stay with the source. SQLite rolls back schema changes in one transaction.
Turso stages and checks the upgrade before replacing the original.

[Filtered search](src/search/filtered.rs) restricts the archive scope,
message role, attachment type and timestamp range in the database. It
checks fenced code and literal Unicode text on each candidate in recency
order before applying the result cap. Title-only matches are eligible
when the archive is the only filter. The default search path stays
unchanged. The [shared adapter tests](test/filtered_search.rs) run against
both database implementations.

For a question edit, `edit_branch` copies only earlier turns and returns
the question as a text draft. Editing the first question creates no rows.
The selected question and its attachments remain on the source. Later
branches link back to the selected question through the same source table.

[Project instructions](src/agent_database/instructions.rs) use a private
`instructions.txt` beside each project database. Check the expected text
under a writer lock before atomic replacement. Reject stale, oversized or
invalid writes without replacing the previous file.

## Message bookmarks

The [bookmark table](src/bookmarks/schema.sql) stores one message reference
and timestamp per saved marker. SQLite 12 and Turso app 6 both remove the
marker when its message is deleted. The finder reads the current title and
text, filters before limiting the result count and excludes archived chats.
Markers are independent of sidebar pins, notes and copied branch histories.
See the [persistence and restore tests](test/bookmarks.rs).

## Schema and attachments

[schema.sql](src/schema.sql) defines legacy SQLite schema version **13**.
[migrations](src/migrations/mod.rs) upgrade versions 1–12 transactionally.
They add managed-attachment metadata (v2), agent runs/activity (v3), projects (v4), FTS
search (v5), omitted-context counts (v6), structured response failures (v7),
unified assistant traces and thinking duration (v8), typed commands (v9),
project roots on agent runs (v10), archives and branches (v11), message
bookmarks (v12) and pending titles (v13).
Unknown schema versions are rejected. Update both fresh schema and migrations
when changing persisted fields.

Initialization marks unfinished messages and agent runs stopped. Text deltas
are not persisted continuously, so a crash can lose text since turn creation.

[attachments](src/attachments/mod.rs) validates PNG, JPEG, WebP, and non-animated
GIF images, with limits of four images per turn and 10 MiB per image. Imported
files get opaque names in the database's sibling `attachments/` directory.
Failed imports/turns clean up their managed copies; reconciliation handles
orphaned files. Deletion removes managed copies without deleting original
sources. Path encoding and managed-file checks also live in
[records.rs](src/records.rs) and [managed attachments](src/attachments/managed.rs).

## Settings behavior

[settings.rs](src/settings.rs) preserves TOML comments and unknown keys.
The desktop reads `chat_backend` before creating any clients. New and older
profiles without a selection default to OpenAI. An unknown provider or
unreadable file disables generation. Each chat provider retains a separate
model preset. Reset preserves the provider selection and clears the presets.
Malformed TOML returns an error. Saves are serialized within a shared store, written to a
temporary sibling, flushed, and renamed. Reset first backs up an existing file,
then saves defaults through the same parser/writer; malformed TOML must be
repaired before reset can finish. Provider credentials never enter this adapter.

## Verify

From the repository root:

```bash
cargo test --locked -p magenta-storage
cargo doc --locked -p magenta-storage --no-deps
```

[Persistence tests](test/persistence/mod.rs) cover schema/history behavior and retry;
[context and paging tests](test/context_and_paging.rs) cover bounds and
context selection; [attachment tests](test/attachments.rs) cover ownership and
cleanup. Settings have unit tests alongside their implementation. Use temporary
directories in tests, not the user's database. See
[error handling](../../docs/error-handling.md) for save and migration failures.
