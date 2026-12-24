# magenta-application

Headless workflows connecting Magenta's domain ports. The only internal runtime
dependency is `magenta-core`; persistence tests additionally use
`magenta-storage`. No GPUI entities, SQLite connections, or provider wire types
belong here. [Workspace overview](../../README.md).

## Public entry points

Exports are collected in [src/lib.rs](src/lib.rs).

| Workflow | Responsibility | Source |
| --- | --- | --- |
| `SendMessage` | Validate input, persist a turn, return its generation stream; generate a title without overwriting a later manual rename | [send_message.rs](src/send_message.rs) |
| `RegenerateMessage::execute` | Prepare replacement output for an addressed assistant message | [regenerate_message.rs](src/regenerate_message.rs) |
| `RegenerateMessage::retry` | Append an assistant attempt while retaining failed output; optionally use a different generation configuration | [regenerate_message.rs](src/regenerate_message.rs) |
| `ConversationHistory` | Initialize, page, search history, query activity, branch, archive, restore, finalize, rename, pin and delete through the store port | [history.rs](src/history.rs) |
| `session_reader::read_session` | Read supported Claude Code and Codex messages from a selected JSONL file on a blocking worker | [session_reader.rs](src/session_reader.rs) |
| `ConversationHistory::transcript` and `TranscriptFormat` | Render a complete transcript or excerpt in Markdown, versioned JSON or HTML and publish new files without overwriting a destination | [export.rs](src/export.rs) |
| `note_source`, `verify_note_source`, `save_note_as` | Load a saved reply, expose Markdown block ranges, verify source identity and export the saved text to a new file | [notes.rs](src/notes.rs) |
| `search_prompts`, `validate_prompt`, `PromptPattern` | Rank templates, check names and bodies, preview and expand variables | [prompts.rs](src/prompts.rs) |
| `ProjectCatalog` | Register and verify project folders, organize shortcuts, update recency, forget registrations and browse files | [projects/mod.rs](src/projects/mod.rs) |
| `RunWorkspaceAgent` | Prepare a persisted agent turn or retry, then orchestrate provider steps, tools, and approvals | [agent/mod.rs](src/agent/mod.rs) |

Construct workflows with `Arc<dyn ...>` implementations of core ports. Await
`execute`/`retry` before consuming the returned `PendingGeneration`,
`PendingRegeneration`, `PendingRetry`, or `PendingAgentGeneration` stream.
The pending value includes the persisted message identity and context report.
The caller owns stream consumption, cancellation, and terminal-message saving.

Use `SendMessage::execute(input)` for a question without a project and
`RunWorkspaceAgent::execute(input, root)` when a project is attached. Both
take `SendMessageInput`, with the same draft, attachments, command, generation
settings and `SendTarget`. Reuse `SendTarget::Existing(id)` across project
changes. A saved turn updates the conversation's project and keeps its history.

Preparation must finish before provider invocation. If validation, attachment
import, or context selection fails, no provider request should start. Retry
selects context before the failed assistant and retains the original record.
Regeneration replaces the selected response. Both reject a change in project
access before invoking the provider. Project replays check the saved root
before indexing and again when preparing a turn in storage.

## Comparisons and explicit context

`SendMessage::comparison_budgets_with_efforts` and `compare_text_with_efforts`
validate the model, effort and context limit for each request. The
configurations must differ in model or effort and share a provider.
The shorter APIs use each model's default effort. Both requests must
validate before the first stream starts. Dropping a stream cancels only
that side. Neither request participates in title generation, tools or
history writes.

`SendMessage::temporary_budget` and `temporary_chat` accept completed
question and answer pairs from the caller. They select recent whole
turns and append the current message exactly once. The caller owns
the stream, cancellation and session lifetime. See the
[temporary chat tests](test/send_message/temporary.rs).

[`ProjectCatalog::touch`](src/projects/mod.rs) checks a sidebar registration
and its original timestamp before attaching it. `open_registered` requires
a registered canonical path. `add_canonical` accepts a selected worktree
only if its path still resolves to that folder. Display names, pins, groups,
colors and visibility are local preferences. File access always uses the
registered root. [File bookmarks](src/projects/landmarks.rs) use a separate
optional store. Labels are trimmed before validation and saving.

[`ProjectCatalog::file_paths`](src/projects/mod.rs) asks the workspace
adapter for relative names. Callers keep the listing local and indicate
when it is incomplete. `search_project` passes a literal query, file filters
and cancellation handle to the local browser. Use `document` to read a
selected path before moving to a search result or stored bookmark.

[`read_text_file`](src/text_files.rs) reads a bounded UTF-8 snapshot.
`protected_text_path` also screens the file name when a workbench
action offers a single diff hunk as side-chat context.
`TextFile::insertion` wraps the file name and text in a fence long enough
to contain nested code blocks. The composer inserts the previewed bytes.
The eventual message has the same persistence rules as typed input.

[`ProjectCatalog::preview_excerpt`](src/projects/excerpts.rs) checks a
whole file against the displayed text, keeps the selected lines and
records a digest. `RunWorkspaceAgent::execute_with_context` rechecks the
project and file before persistence. Explicit data is JSON in the provider
question. Instructions, tool definitions and extra input count toward the
budget. Saved user text and retries omit the extra data.

## Prompt templates

Search requires every term to occur in the name or body. More name matches
rank first, with ties ordered by name. Validate a new or edited template
against the loaded library, excluding the edited entry from name checks.

Parse the original template once with `PromptPattern::parse`. Collect one
value per distinct variable in first-appearance order. `preview` keeps
unfilled placeholders visible. Use `try_expand` for insertion so missing
values or oversized results block the edit. Expansion substitutes plain text
once, without evaluating new placeholders inside the values. See the
[user guide](../../README.md#prompt-library) and [tests](test/prompts.rs).

The [portable JSON format](src/prompts/portable.rs) uses
`format: "magenta.prompt-library"`, `version: 1` and a `templates` array
of name and body pairs. Reads and new-file exports enforce 4 MiB and
1,000 templates. Review incoming entries against the current snapshot
with `prompt_import_statuses` before adding new names.

`SendTarget::Task` starts a titled conversation. A task permits text alone
or a registered project's read-only `/review`. Bind the project catalog to
the agent for the launch and replay checks. See [task isolation](../../docs/repeatable-tasks.md).

## Reading external sessions

The [reader](src/session_reader.rs) shares the path checks used for text
attachments. It accepts a single local file, with a separate 32 MiB cap.
For each role in a Codex log, conversational events take precedence over
model input and output records to avoid duplicate messages. Claude Code
records contribute main-thread user and assistant text blocks. Results
are plain text. No store or provider is involved. See the
[format tests](test/session_reader.rs) and [limits](../../docs/activity-history.md).

## Transcript format

Read `ConversationHistory::transcript` and call `TranscriptFormat::render`
or `save` on a background worker. All formats reject pending messages.
Use `render_excerpt` with the selected message references in chronological
order to replace the original title with “Conversation excerpt”.
The UI keeps the reviewed string for the clipboard and file writer.
Standalone HTML escapes title and message text and includes a local
stylesheet. It embeds no image files or external scripts.
The worker holds the transcript and rendered output in memory. Saving stages
a private temporary file in the destination directory and publishes it only
if the destination is new. Copying uses the same renderer.

Markdown uses the title and speaker headings. It labels incomplete replies,
counts omitted images and closes unfinished top-level code fences. Treat the
content as untrusted Markdown when rendering it elsewhere.

JSON preserves the title and message text exactly. The top-level object has
`format` set to `magenta.transcript`, `version` set to `1`, a string `title`
and a `messages` array in saved order. Each entry has four fields.

| Field | Values |
| --- | --- |
| `role` | `user` or `assistant` |
| `status` | `complete`, `stopped` or `failed` |
| `content` | Message text, which can be empty |
| `image_count` | Number of omitted image attachments |

See the [format and file tests](test/export.rs) and
[storage snapshot](../storage/README.md#transcript-snapshots).

## Agent loop and approvals

[agent/stream.rs](src/agent/stream.rs) consumes a provider step, gathers tool
calls, checks the loop guard, executes the batch, and resumes the provider with
tool outputs. Calls within a batch execute sequentially. The current guard
allows 64 tool rounds and 256 tool calls, and rejects a third consecutive
identical batch. Fingerprints compare names and canonicalized JSON arguments,
not provider-generated call IDs. Limit and repetition failures have typed
provider error categories.

[agent/tool](src/agent/tool) defines the workspace tools plus semantic
`search_code` and `save_memory_candidate`. `/remember …` immediately stores an
active project memory. Before a run, incremental indexing and hybrid
memory/code retrieval add ranked project context under a 1,500-token
approximation.

The [query checks](src/agent/mod.rs) skip query embeddings when the project
has neither active memories nor indexed code vectors. A query can include
one active memory saved while the model was loading in the same local
inference batch. The code tool checks only code visible to its session.
The [startup tests](test/project_startup.rs) cover empty projects, active
memories and code indexed during model startup.

File operations prepare a preview before staging. The stream emits proposed
changes and approval requests; `AgentApprovalController::decide` answers the
matching request ID. `ApproveWorkspaceEditsForRun` covers eligible, unprotected
creates and patches for that stream only. Protected reads and commands retain
individual approval. Permission state expires at the end of the run. Empty
AgentFS sessions close automatically. If edits remain after completion, failure
or cancellation, the controller keeps them available for Apply or Discard.
A failed review check can be retried in the conversation.

After history initialization, `RunWorkspaceAgent::recover_workspace_reviews`
matches unfinished sessions to saved assistant runs. The recovered controller
has no tool approval channel. It only previews verified paths and resolves
the review. Verification failures allow a retry or a decision to discard.
After a successful file operation, a failed decision write can only retry
persistence. Project turns check for unresolved reviews before creating
another response.

Tool calls, approval requests, and results are recorded through the store, while
change and command-output events drive the UI. Expected tool failures become
tool results the provider can respond to. Orchestration/provider failures end
the stream. File and sandbox enforcement live in `magenta-workspace`; the UI
is responsible for presenting previews and collecting user decisions.

Provider `resume` is an in-run protocol continuation. A user's **Prepare
continuation** action is a separate UI workflow that creates a draft after
partial work; it is not a persisted tool replay or automatic loop resumption.

## Verify

From the repository root:

```bash
cargo test --locked -p magenta-application
cargo test --locked -p magenta-application --test persisted_workflows --test work_regeneration
cargo doc --locked -p magenta-application --no-deps
```

[Persistence tests](test/persisted_workflows.rs) and
[project tests](test/work_regeneration.rs) exercise SQLite and Turso with
fake providers. Agent unit tests cover approvals, command/tool
behavior, batch accounting, and repeated-call detection. Changes to workflow
failure categories should also update [error handling](../../docs/error-handling.md).
