# Magenta Alpha threat model

Magenta runs as the signed-in desktop user. The Alpha trusts the operating
system, browser, keyring, installed build and selected provider to perform
their roles. Providers, model output, project contents and retrieved text can
supply misleading or malicious instructions. A hostile process running as
the same user can access files and services available to that user. Magenta’s
workspace and approval checks govern what Magenta does on the user’s behalf.
[Alpha support and privacy contract](alpha.md).

## User-launched coding agents

The [coding agent launcher](../crates/ui/src/app/coding_agents/launcher.rs)
is a separate trust boundary. Only the user can authorize a specific local
executable, argument list and working folder. Discovery and reading recovery
metadata do not start processes. The worker checks the resolved program and
checkout again, clears the inherited environment, restores selected runtime
variables, and passes literal arguments. This check cannot pin the interpreter,
package dependencies, project hooks or the contents of a directory.

The child has the desktop user's OS access and can read credentials, load
project instructions, contact providers, spawn processes and change files
directly. AgentFS reviews and built-in tool restrictions do not cover it.
A linked Git worktree separates edits but provides no OS isolation. The
host offers no ACP filesystem or terminal service. Native approvals apply
only to requests the agent actually makes. Terminal interactions belong to
the CLI. Verify diffs before trusting a report of completed work.

The local library contains custom arguments, executable and folder paths and
agent session IDs. Treat the profile as private. The CLI manages its own
history, logs, sign-in and retention, even after Magenta forgets a shortcut.
See [the process owner](../crates/agents/src/session.rs) and [profile storage](../crates/agents/src/library.rs).

## Sign-in and provider requests

- **ChatGPT sign-in.** The browser flow uses PKCE and a fresh state value.
  Magenta listens on IPv4 loopback for a bounded callback, checks the path and
  state, and exchanges the code with OpenAI. Tokens are stored in the OS
  keyring. Sign-out clears Magenta’s active credentials and attempts to
  delete the saved entry. If deletion fails, unlock the keyring and retry
  disconnect before restarting. The browser retains its own session.
  [Authentication adapter](../crates/providers/src/openai/auth/mod.rs).
- **Hosted providers.** The active provider can receive selected message
  history, images, project instructions, attached excerpts, retrieved content
  and tool results. It also handles title generation and confirmed comparison
  requests. Selecting **Detach project** removes project access for a new
  turn, while earlier messages may still contain project details. Provider
  retention applies independently of local deletion. Claude’s preview takes
  its key from the launch environment and has chat capabilities only.
  [Provider wiring](../crates/desktop/src/backends.rs),
  [agent requests](../crates/application/src/agent/run.rs),
  [Claude adapter](../crates/providers/src/anthropic/mod.rs).
- **Project tasks.** One planning round can send two requests. The reviewer
  reads a saved plan. For a revision the planner reads the previous plan,
  review and owner feedback. These contributions can contain misleading
  instructions. Both roles have text-only access. Treat the result as advice
  and inspect the editable draft before sending it to a project with tools.
  Closing a tab does not revoke a background request. Use **View task** and
  **Stop** to interrupt it. [Task input boundaries](../crates/application/src/project_tasks.rs).
- **Room agents.** A participant previews the exact text for one model
  request and decides separately whether to post the draft. The provider
  receives the brief, relevant quoted material and the participant’s
  instructions. Other members can put misleading instructions into shared
  material. Room agents have no tools. Incoming messages cannot start
  model requests. [Room agent requests](../crates/ui/src/app/rooms/agent.rs).
- **Ollama preview.** Requests go to `127.0.0.1:11434`. The adapter disables
  proxy routing and redirects, requires the server to report cloud features
  disabled, and filters installed local text models. A local failure ends that
  request. Use a trusted Ollama instance because the server controls what
  happens to data after it receives it.
  [Ollama adapter](../crates/providers/src/ollama/mod.rs),
  [preview transport](../crates/providers/src/preview.rs).

## Project scope and approvals

- **Files and retrieval.** The selected project limits the files available
  to workspace tools. Path checks reject traversal, escaping symlinks
  and direct `.git` access. Recognized protected files require individual
  approval for tool reads, and protected writes are rejected. Explicit
  excerpts have additional protected-path and size checks, and compare the
  file with the preview at submission. Automatic code and memory retrieval
  can disclose material without an explicit excerpt. Path filters cannot
  identify every secret embedded in otherwise readable source.
  [Path policy](../crates/workspace/src/path.rs),
  [explicit excerpts](../crates/application/src/projects/excerpts.rs),
  [local indexing](../crates/workspace/src/indexing.rs).
- **Model requests and edits.** Treat files, results and model output as data.
  Tool policy and approvals constrain operations independently of model text.
  Run-wide edit approval excludes protected reads and expires with the run.
  Approved edits stage in AgentFS. Applying them separately verifies the
  workspace and saved approvals and rechecks host files. Concurrent host
  changes can still race an apply, and rollback after a write failure can be
  incomplete. Recovered sessions reopen locally for review. Retry and
  Regenerate check the original project and current scope before using tools.
  [Tool approval](../crates/application/src/agent/tool/workspace.rs),
  [AgentFS apply](../crates/workspace/src/agentfs_apply.rs),
  [Replay and recovery](alpha.md#projects-and-recovery).
- **Git and tasks.** Agent Git access is limited to status and diff. The user
  can separately stage, unstage or confirm a commit in Changes. Desktop shell
  execution is disabled, including on systems with Bubblewrap. Manual tasks
  require confirmation for each run. Project-review tasks recheck their
  registered root and enforce a read-only tool policy. They can still
  retrieve and share project context and request protected reads. Scheduling
  and unattended approval are outside the Alpha scope.
  [Tool policy](../crates/application/src/agent/tool/definition.rs),
  [desktop wiring](../crates/desktop/src/main.rs),
  [repeatable tasks](repeatable-tasks.md).
- **Owner questions.** A reply to a waiting project run is model input.
  The request can consume one reply. It cannot substitute for a command
  or file approval. Stopping the run invalidates the waiting request.
- **Build queue.** Claims and test results are local records. A claimant
  name is a label. A passing result records a human report. Inspect the
  pinned commits and the diff before integrating. Approval applies a
  patch to the project working tree. Staging and committing are separate.
  [Integration checks](../crates/workspace/src/repository/worktrees/integration.rs).

## Project rooms

- **Access.** A single-use invitation includes the host key pin and a
  bearer secret. Send it privately. The host checks membership and role
  before serving an operation. A host can revoke future access. A member
  can retain previously received material. Polling clients can continue
  displaying their last view until the next access check.
  [Transport](../crates/application/src/rooms/transport.rs) and
  [membership checks](../crates/application/src/rooms/state.rs).
- **Trust.** The room host can read messages and controls the stored
  history. Participants choose their own names. Independently verify
  identities and review diffs before sharing. Other members can copy
  published task text and diffs. Activity sharing is opt-in and limited
  to shared diff selections and room agent steps.
- **Imports.** The revision fingerprint supports consistency checks.
  Verify the sender independently. Local approvals, claims and tools
  never travel with the packet. The text can still contain sensitive
  material. [Handoff format](../crates/core/src/handoff.rs).

## Local data and sharing

- **History and saved work.** Local conversations, image copies, project
  databases, logs, backups, templates, task boards and working notes are unencrypted.
  Traces and caches can hold tool arguments and results. Bookmarks link to a
  saved message; deleting that message removes its live bookmark. Branches
  keep their copied messages and managed images independently of the source
  and start without its bookmarks or tool grants. Templates and note
  revisions live separately from conversations. Reusing either opens or
  changes a draft; a confirmed task or a subsequent send can disclose its
  text. Exports and local backups can retain private material after deletion.
  [Data locations and backup](alpha.md#local-data),
  [bookmark storage](../crates/core/src/storage.rs),
  [transcript export](../crates/application/src/export.rs).
- **History readers.** The [activity panel](activity-history.md) reads local
  metadata. Tool labels can include sensitive paths. Opening a saved chat
  or [coding session](../crates/application/src/session_reader.rs) displays
  untrusted text. A session file grants no tools or project access. Copy
  exposes the selected text to the system clipboard. Quoting places text
  in an unsent draft. Sending the draft shares that quote with the provider
  and can preserve it independently of the original.
- **Temporary chat.** The [session](../crates/ui/src/app/temporary/mod.rs)
  sends text to the active provider, omits incomplete turns and never
  enters saved history or recovery. Embedded images in temporary replies
  use a local placeholder. Discard drops the stream. Account
  transitions prevent reuse across sign-ins. This provides no guarantee
  of memory erasure or provider-side deletion.
- **File insertion.** A [bounded reader](../crates/application/src/text_files.rs)
  rejects special files and common credential locations. On Unix it
  opens each component without following symlinks. Review still matters.
  Any secret in a regular document can be sent, saved and exported with
  the conversation. File insertion grants no project tools.
- **Diagnostics.** Settings → About previews the allowlisted summary it can
  copy. Local paths, credentials, account details, message text and raw logs
  stay out of that summary. The issue action opens the public GitHub forms
  without adding diagnostic data. Raw logs remain local and can contain
  private details, particularly when verbose logging is enabled. Review any
  excerpt before sharing it. Magenta has no built-in telemetry.
  [About and diagnostics](../crates/ui/src/app/settings_window/about.rs),
  [desktop logging](../crates/desktop/src/diagnostics.rs).

## Releases and remaining risk

The Alpha release workflow separates building and publication and produces
checksums, dependency audit reports and a CycloneDX package inventory.
Review those alongside native dependencies, runtime downloads, desktop
qualification and rollback evidence. A checksum verifies the downloaded
bytes against the published release. Trust in the publisher and repository
protections remains necessary. Block release for unresolved data-loss,
authentication, sandbox-escape and crash-on-launch defects.
[Release workflow](../.github/workflows/release.yml),
[release review](releasing.md), [Alpha exit criteria](../ROADMAP.md#alpha-exit-criteria).
