# Alpha limitations and privacy

`0.1.0-alpha.1` is an unreleased, experimental candidate for technical Linux
users. This document defines the intended support boundary. Release packages
and the remaining qualification work are tracked in [the roadmap](../ROADMAP.md).

## Supported environment

The Alpha targets **Ubuntu 24.04 on Wayland and X11**, with working graphics
drivers and an unlocked Secret Service keyring. Other Linux distributions may
build from source, but are outside the Alpha support target. Windows and macOS
have no Alpha release qualification.

The reviewed source toolchain is Rust **1.99.1**, selected by
[`rust-toolchain.toml`](../rust-toolchain.toml). Native build dependencies are
listed in the [development guide](development.md).

OpenAI through ChatGPT browser sign-in is the sole production provider. Sign-in
uses a loopback callback on port 1455. Finish in the newest browser tab
within five minutes. Available models depend on the live catalog and account
access. [Anthropic and Ollama](../README.md#choose-a-provider) are opt-in
chat previews outside the Alpha support target. Provider selection takes
effect at launch and does not sign you out of ChatGPT.

Magenta saves ChatGPT credentials in the OS keyring. If the service starts late or is
locked, start or unlock it and select **Retry keyring** from the account menu
or Settings. A failed disconnect clears the active account and models, but
the saved entry may remain. Unlock the keyring and **Retry disconnect** before
restarting to avoid restoring that entry. Disconnecting Magenta leaves your
browser session signed in.

Bubblewrap is optional for conversations and file tools. The desktop probes its
availability, but currently disables **built-in agent commands**, including when
Bubblewrap is installed, until commands can run against the reviewed AgentFS
overlay. Installing Bubblewrap alone does not enable commands in this candidate.

[Coding agents](coding-agents.md) are a separate, opt-in preview. An external
CLI starts only after a launch review. It can use its own accounts, network
connections, tools and project configuration with your desktop permissions.
It can write directly to disk outside AgentFS. Its authentication, logs and
history survive Magenta sign-out. Magenta stores the default agent profile,
custom arguments and resumable session IDs locally in plain text. Choosing
a default never grants permission to launch it.

In a terminal session, **Chat** and **Terminal** control the same running
program. **Send to terminal** submits the draft followed by Enter to
whatever is waiting for input. Check the current prompt before sending,
especially if the program is waiting for approval. Magenta cannot restore
a terminal process or an unsent agent draft after restart.

## Temporary and file-based messages

[Temporary chat](../README.md#temporary-chat) keeps a text session in
memory. Discarding it or closing the app cancels pending generation and
leaves no Magenta conversation to reopen. The selected provider receives
the question and applicable earlier turns. Provider logs, OS swap and
the clipboard can retain data outside the app. Signing out ends the
ability to send from that session.

A [side chat](../README.md#ask-on-the-side) starts with a preview
of the selected reply text or one diff hunk. Sending includes that
passage and your question. Check the preview for sensitive values.
**Add to draft** keeps the quoted answer in the original tab even
after the side chat is discarded. Sending the draft makes the quote
part of that conversation.

[Inserting a text file](../README.md#insert-a-text-file) into an ordinary
draft is separate from granting project access. The preview uses a
snapshot of the selected file. Review and redact it before sending.
Sent text is stored with the question, available to later turns, and
included in conversation exports.

[Activity history](activity-history.md) reports saved usage and tool labels,
which can include project names. Token coverage varies by provider.
Reading a selected coding log keeps it local. Check copied text and draft
quotes for secrets. **Quote in draft** can carry text from a different
project into the active chat. **Multi-chat drafts** can also place copies
in several projects. Verify each chat and its attached project before sending.

## Projects and recovery

**Attach project** and the sidebar project shortcuts select a folder for the
current conversation. Use **Detach project** (×) to remove file access. The
next saved turn records the selection. Switching or detaching folders keeps
earlier messages in context, including any project details they contain.
Choose **New chat** or **+** for a separate conversation tab. Each tab keeps
its project, open files and draft when you switch. Closing a tab releases
the file views and keeps any reply running. Use **Reopen closed tab** in
the arrow menu to recover an unsent draft during the same window session.
Deleting a conversation also removes its draft.

[Project search](../README.md#switch-projects-and-search-their-chats) uses the
folder recorded on the saved conversation. Display names and groups are
local navigation preferences. A project switch can show full paths and
private project names on screen. Use the row’s new-chat action to leave
the existing conversation untouched.

Tab search can match unsent text in the current window. The reading
pane can display a draft from another tab. Check both panes before
sharing your screen. **Quiet activity view** only changes what is
displayed. It leaves stored activity and exports intact.

[Quick Open](../README.md#quick-open-a-project-file) lists paths
locally. Opening a result reads the file into the workbench. Copying
a location writes the project-relative path, line and column to the
system clipboard. Reopening a closed file reads its current contents.
The recent-file list, file tab pins and navigation history are held in
memory and cleared on project change. Named bookmarks persist in the
local app database until removed or the project is forgotten. Hiding a
folder changes the sidebar and preserves its registration.

[Content search](../README.md#search-project-contents) reads local files
and shows matching text. [Commit history](../README.md#browse-commit-history)
can show author details and earlier versions of tracked files. Both views
run locally. Opening a result leaves the chat draft untouched.

Retry and Regenerate require the original response, saved conversation and
visible selection to agree on project access. Older project responses inherit
the conversation's saved folder during upgrade. Send a new message to use a
different folder.

File tools stay beneath the selected workspace root and reject parent traversal,
escaping symlinks and `.git` access. Protected reads require individual approval.
Protected writes are rejected. Run-wide edit approval expires with that run
and excludes commands and protected reads.

Approved edits are staged in AgentFS. A sidebar indicator leads back to any
pending review, including after a failed or stopped response. Use **Retry
review** if inspection failed. **Apply to project** checks host content and
directories before writing and preserves existing file permissions. If a
write fails, Magenta tries to undo its earlier writes. Avoid editing the same
files concurrently. Another process can change a file between the final check
and replacement, and rollback can be incomplete. Check the project after a
failed apply. **Discard changes** drops the pending edits even if the project
has moved. The code workbench is read-only. Git staging, unstaging and confirmed
commits are separate user actions in Changes. [Hunk actions](git-review.md)
write to the selected checkout’s Git index. A commit can include other
staged changes. Review the full index before committing. Review notes and
[plan annotations](file-previews.md) are temporary. Text added to a chat
draft can outlive the file view.

[Creating a worktree](../README.md#work-in-a-separate-checkout) writes
a branch and linked checkout directly through Git after confirmation.
It does not go through AgentFS or include local, uncommitted changes.
The checkout shares Git objects and refs with the original repository.
Treat both folders as trusted code and check the path and source commit.
Forgetting a worktree in Projects leaves Git metadata and files intact.

Normal window close waits for pending saves and reviews. Failed saves retain
visible output for retry. After an abrupt exit, interrupted responses reopen
as stopped and unsaved text may be lost. History context uses approximate
token counts and recent whole turns. It does not summarize old conversations
or automatically compact in-run tool continuations.

### Recovering project edits

On startup Magenta matches unfinished sessions to their original project,
conversation and response. Open a conversation with a shield in the sidebar.
Under **Recovered project edits**, select a path to preview the saved diff
in the workbench. New directories have no file contents to preview. Previous
workbench tabs stay closed. Recovery runs locally and never resumes a provider
request, grants tool permissions or automatically applies edits.

- **Apply to project** rechecks the saved approvals and the original files
  and directories. If another editor changed a file, inspect your project
  before trying again. **Discard changes** closes the review and preserves
  the project's current contents.
- If the original folder moved or the overlay is unavailable, restore access
  and choose **Retry review**, or discard the review. Older staged edits
  without saved approvals cannot be applied. If Magenta cannot read a
  project's session database, the affected conversations show **Retry**.
  Other projects and conversations remain available.
- If only saving the decision failed, **Retry save** records the outcome
  without repeating file operations. If Magenta closed during Apply, some
  files may already have changed. Inspect the project before discarding
  the unresolved review. Magenta blocks replay of an interrupted Apply.
  Discarding a review cannot undo writes that already reached disk.

Back up important project files before applying changes. Keep the local
history, project databases and AgentFS overlays together. Recovery depends
on the original project and database identities. A copy at the same path
can still fail verification.

## Local data

On Linux, platform-local data usually means `~/.local/share` and configuration
usually means `~/.config`. `XDG_DATA_HOME` and `XDG_CONFIG_HOME` override them.

| Data | Location beneath the platform directory |
| --- | --- |
| Conversations, projects, group names, pins, display names, colors, visibility, file bookmark labels and locations, assistant traces | Local data: `magenta/magenta.db` and database sidecars |
| History ownership lock | Local data: `magenta/magenta.db.lock` |
| History migration backups | Local data: `magenta/app-db-backup-*/` |
| Named prompt templates and writer lock | Local data: `magenta/prompts.json` and `magenta/prompts.json.lock` |
| Explicitly saved search queries and writer lock | `magenta/saved-searches.json` and `magenta/saved-searches.json.lock` in local data |
| Hosted room history and host keys, including addressed messages | Private local files under `magenta/rooms/` |
| Per-project room access tokens and host identity pins | Private local files under `magenta/room-access/` |
| Project briefs, agent contributions, decisions, build queues and writer lock | Local data in `magenta/project-tasks.json` and `magenta/project-tasks.json.lock` |
| Working notes, revisions and writer lock | Local data: `magenta/notes.json` and `magenta/notes.json.lock` |
| Managed image copies | Local data: `magenta/attachments/` |
| Project memory, code index, content cache, session records | Local data: `magenta/projects/<root-hash>/agent.db` and sidecars |
| Project instructions and writer lock | Local data: `magenta/projects/<root-hash>/instructions.txt` and `instructions.lock` |
| AgentFS overlays | Local data: `magenta/agentfs/` |
| Downloaded embedding models | Local data: `magenta/models/` |
| Daily rotating diagnostics, seven retained files | Local data: `magenta/logs/` |
| Appearance, provider, model presets and onboarding | Configuration: `magenta/settings.toml` |
| ChatGPT credentials | OS keyring service `dev.magenta.desktop`, account `openai-codex` |

History, backups, templates, notes, attachments, project context, overlays
and diagnostics are local and unencrypted. Traces and caches can contain
tool inputs, outputs and source code. The desktop uses Turso. It leaves an old
`conversations.sqlite3` untouched. Preserve it if upgrading from a legacy build.

The [prompt library](../README.md#prompt-library) stores template names
and original text separately from history. Include `prompts.json` in a backup
to keep templates. Filling in variables only changes the preview. Inserting
puts the expanded text into a draft. Sending it saves a normal message.
Removing a template leaves copies in chats intact. Deleting a chat also
leaves any templates you saved from it intact.

[Saved searches](../README.md#filter-and-save-searches) contain the exact
queries you choose to keep, in plain text. Removing a chat leaves those
queries in place. Remove a saved query from **Search chats → Saved**.

[Working notes](../README.md#working-notes) store the text of every saved
revision, including any copied code and a link to the original message.
The link can become unavailable after deletion. Notes and exported Markdown
remain independent of conversation deletion. Include `notes.json` in backups.
There is no individual note deletion control in this preview. To remove all
notes, quit Magenta and remove that file. Check backups and any external
Markdown copies as well.

Archiving hides a conversation from ordinary search and keeps its data.
A branch retains the copied text, managed images and source title even
after you delete the source. Comparisons send the reviewed question twice
with the model and effort chosen for each request. Magenta discards the
results when the comparison closes. Provider retention policies still apply.

Saved instructions are plain text in Magenta's data directory. Back them
up with the project databases. Clearing them or forgetting a project cannot
remove details quoted in previous messages. File excerpts and instructions
go to the provider for the submitted turn and stay out of the saved user
message. Automatic project context and tool results may also include files.

Deleting a conversation removes its live records and managed image copies.
Earlier backups may still contain the conversation. Original image files and
project files remain. Forgetting a project removes its sidebar registration.
Its database, instructions, memories, overlays and workspace remain on disk. Magenta
has no general local-data clearing workflow yet.

[Conversation export](../README.md#export-a-conversation) copies or saves
a saved conversation or selected messages as Markdown, JSON or offline HTML.
Excerpts use a generic title. Review the exact output before sharing it.
The title and message text may include private material. The export
omits image files, tool traces, project
metadata, draft state and account details. A saved export is unencrypted.
Deleting the conversation or signing out leaves these copies and any
clipboard history outside Magenta's control. Import is unavailable.

### Project task data

Project tasks are stored as plain JSON under the app data directory, keyed by
the local project root. The file includes the brief, completed plans and
reviews, model and effort choices used for each response, change requests and
approval decisions. An approved task can also contain a build queue, claimant
names, branch names, worktree locations, commit IDs and test results.
Removing a chat, signing out or detaching a folder leaves these records intact. Delete a task from its project board to remove its
revisions. Protect backups and any task summaries you copy to the clipboard.

Starting a planning round permits up to two text requests to the connected
provider. The second receives the completed plan after a successful local
save. Revision requests also include your feedback, and the planner sees the
last review. Project files, paths, tools, conversation history and composer
drafts are excluded unless you put their contents in the brief or feedback.
Opening the board never resumes a run automatically.

### Collaboration data

A [project room](workspace-collaboration.md#host-or-join-a-project-room)
runs on the host’s computer. Other members connect over loopback, optionally
through a private port forward. Membership is separate from provider sign-in.
Treat invitations, the host’s room data and each saved membership as secrets.
These files rely on OS permissions. The host has access to every message
and shared artifact. Closing the host window takes the room offline.

A copied handoff packet contains task text. Inspect the preview for private
details. People can keep their own copies of shared tasks, messages and
diffs after revocation or deletion of your local task. **Forget access**
removes the saved membership on this machine. An owner who forgets access
loses the ability to resume hosting with that membership.

## Network and diagnostics

Selected message context, attached images, retrieved project memory/code, and
agent tool results are sent to the connected provider to perform the request.
Even a general question with a project attached may include retrieved code
and memories. Magenta can index supported source files locally before the
response. A new empty project needs no embedding model for a normal prompt.
The first operation that needs embeddings loads the model in the background
and downloads it to the local cache if needed. Magenta can reuse the cache
offline. Retrieval uses text matching while the model loads or if the
download fails. Later scans can add semantic search to source files
indexed during the download. Each project turn can also add a missing
search vector to one active project memory. Building dependencies can
also download native inference runtime binaries.

Opening history keeps interrupted conversations local. When a chat still
needs a title, a successful saved reply can trigger one more naming attempt
with the model that answered. **Generate title** in the sidebar uses the
opening model. Both paths require the original provider. A title request
contains up to 4,000 characters of the first question. It excludes images,
other messages, project context and tools.

The active provider also handles model discovery and both requests in a
model comparison. Claude uses the Anthropic API key supplied in the launch
environment. Magenta does not write that key to settings, history or the
ChatGPT keyring. Treat it as a secret. Only start Magenta with the key when
using that preview.

The local chat preview uses the Ollama server on the same machine.
Use a trusted server. Magenta checks its reported cloud setting and
blocks redirects and proxy routing. It cannot enforce how another
process handles a prompt. If the local model fails, Magenta keeps the
failure local. Preview sessions can still inspect existing conversations
and resolve recovered project reviews, including an explicit Apply.

**Settings → About** previews an allowlisted diagnostic summary. Copying
it places that exact text on your clipboard. **Report a problem** opens
the GitHub issue chooser without sending your summary. Follow the
[security policy](../SECURITY.md) for sensitive reports.

There is no built-in telemetry or automatic diagnostic upload. Logs are local,
but technical error chains may include local details. Increasing `RUST_LOG`
verbosity can expose more diagnostic context. Review logs before sharing.
The [threat model](threat-model.md) covers what each component can access.

## Backups and release gates

One process owns the history database at a time. If another instance owns it,
close that instance and retry. The lock file remains on disk after exit. The
operating system releases the lock automatically. Leave the file in place.

Before a history upgrade or legacy index repair, Magenta verifies and retains
a copy of the database and journal files in `app-db-backup-*/`. It upgrades a
separate copy and checks integrity before publishing the changes in one
transaction. A failed upgrade leaves the original history available. A newer
schema requires a newer build. Keep the backup private. It excludes image
files, configuration, project databases and overlays.

For a complete backup, close Magenta and copy its local-data and configuration
directories, including database sidecars, attachments, project databases and
overlays. Protect room keys and membership files in backups. Restoring old
host state can restore revoked access or spent invitations. If membership
has changed or the backup may predate a revocation, start a fresh room.
Back up Git checkouts and worktrees separately. Use the OS backup process
for keyring credentials. Keep an untouched
copy before upgrading. To downgrade, restore a matching closed-app backup
with the old build.

A full security review, performance and accessibility
evidence, and installation and rollback rehearsals remain release work.
A known data-loss, authentication, sandbox-escape or crash-on-launch defect
blocks release regardless of other completed milestones.
