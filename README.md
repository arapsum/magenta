# Magenta

Magenta is an experimental native AI chat and workspace client written in Rust
with GPUI through [GPUI Kit](https://github.com/longbridge/gpui-kit). The workspace
currently pins `gpui-kit` to `0.9.0`.

The first Alpha candidate is **`0.1.0-alpha.1`** and is not yet released. Its
support target is Ubuntu 24.04 on Wayland and X11. Read
[Alpha limitations and privacy](docs/alpha.md), [release notes](CHANGELOG.md),
and [contribution guidance](CONTRIBUTING.md) alongside the [Alpha roadmap](ROADMAP.md)
and the [desktop feature milestones](docs/feature-milestones.md).

![Magenta conversation with structured Markdown, code, and the compact composer](assets/magenta-conversation.png)

It combines streaming conversations, local history, a Git-aware Changes panel,
and an approval-controlled workspace agent in a native desktop window. Linux is
the platform exercised by this repository. The production provider is OpenAI
through ChatGPT browser sign-in. Additional provider icons are visual assets.

## Start here

Use Rust **1.99.1**, selected by [rust-toolchain.toml](rust-toolchain.toml) and
used by [CI](.github/workflows/ci.yml), and install
the native Linux dependencies in the [development guide](docs/development.md).
Then run from the repository root:

```bash
cargo run --locked
```

Use the setup panel in your first conversation to connect your ChatGPT account
and confirm a usable model. You can also check **Settings → Setup & readiness**.
Finish sign-in in the newest browser tab within five minutes. If your keyring
is unavailable, unlock it and choose **Retry keyring**. If **Disconnect**
fails, choose **Retry disconnect** after unlocking it. The saved account
may otherwise return when you restart.

Start with a question or an image. When you need files, choose **Attach project**
below the prompt or select a project in the sidebar. **Files** opens the explorer
and **Changes** shows Git changes. Use the folder name to switch projects or
**Detach project** (×) to continue without file tools. Your prompt, images,
selected command, and explicit model and effort choices stay in place.

Magenta saves the conversation's project when you send the next message.
Attaching a folder can include relevant project context even in a general
question. Detaching it stops further access to the folder. Earlier messages,
including any project details they contain, stay in context. Choose **New chat**
to start with separate history.

The start screen offers suggestions that fill an empty draft for you to review.
In narrow panes, the controls move below the input.

### Conversation tabs

Use **+** or **New chat** to open an independent draft. Pick a saved chat in
the sidebar or search to focus its tab. If it needs a new tab, Magenta uses
the current one when it is still empty. The arrow beside **+** lists
open conversations and actions for the selected chat.

| Action | Linux | macOS |
| --- | --- | --- |
| New tab | Ctrl+T | Cmd+T |
| Next or previous tab | Ctrl+Tab or Ctrl+Shift+Tab | Ctrl+Tab or Ctrl+Shift+Tab |
| Close tab | Ctrl+W | Cmd+W |
| Reopen closed tab | Ctrl+Shift+T | Cmd+Shift+T |
| Find in conversation | Ctrl+F | Cmd+F |
| Open prompt library | Ctrl+Shift+P | Cmd+Shift+P |
| Export saved conversation | Ctrl+Shift+S | Cmd+Shift+S |

When the workbench has focus, next, previous and close act on file tabs.
You can also close a conversation with its **×** or a middle click. Closing
keeps the chat in history and lets a running reply finish. Closing the last
tab leaves an empty chat. Reopen a closed draft from the arrow menu or
with the shortcut before you close the window.

### Find and archive

With a saved conversation focused, press **Ctrl+F** (**Cmd+F** on macOS).
Find searches the whole thread, ignoring case and counting each matching
message once. Use **Enter** or **Shift+Enter** to move forward or back.
The bar shows a matching snippet and the conversation marks the message.
Press **Escape** to close Find. Choose **Return to latest** to continue
writing if you're viewing an older page. Your draft and file views stay open.

Choose **Archive** in the sidebar **…** or tab menu to hide a conversation
from recents and global search. Select **Archived** in the sidebar to browse
it and **Restore** to resume sending. Archiving keeps messages, images and
open tabs. Finish pending replies, saves and reviews before archiving.
A recovered review in an archived chat also appears under **Needs attention**.

### Branch and compare

- **Continue from an earlier answer.** Choose the branch icon under a
  completed reply. The new tab has its own history through that reply and
  its own copies of managed images. It starts with the project detached.
  Branching runs no commands or tools. **View source** returns to the
  original turn while it exists. Deleting either chat leaves the other intact.
- **Try two models.** Choose **+ → Compare models** in the composer or the
  two-column icon under one of your questions. Edit the question, choose
  two different models and review each input estimate. **Send to both**
  starts two requests that can each consume quota or incur charges.
  Each model receives only the displayed question. Chat history, images,
  commands, instructions and project access stay out of both requests.
  Stop or copy either answer independently. Closing the comparison cancels
  outstanding requests and discards both temporary answers.

### Project context

1. With a project attached, open **Files**, open a file and optionally
   select text. Choose **Attach context** to include the selected lines
   or the entire file when nothing is selected. Review the source, text
   and estimated input cost in the composer. Click the source to toggle
   its preview or **×** to remove it.
2. Attach up to four excerpts to a turn. Each must fit in 8 KiB including
   the encoded source label and text. Use regular, unprotected UTF-8 files
   up to 1 MiB. If a file changes, reopen it and attach the new version.
   Switching or detaching the project clears the excerpts.
3. Choose **Instructions** beside the project controls. **Save for project**
   stores up to 8 KiB of plain text locally for future messages in that
   folder. Save an empty value to clear it. **Use once** and **Skip this turn**
   change only the next message. **Use saved** cancels an override.

The agent receives attached excerpts as data alongside your question.
Automatic project retrieval can still supply additional context. Excerpts
and project instructions apply to new messages only. Retry and Regenerate
check the original project and omit these additions. Earlier answers may
still quote the text. Avoid including secrets.

### Reuse a prompt

Choose **Reuse prompt in new tab** beside Copy under one of your messages.
Magenta puts the text in a fresh, editable draft and waits for you to send it.
The original chat and its draft stay in place. The new tab starts without
history, images, a project, a selected command or a retry target. As with
other tab switches, switching away cancels a pending model retry.

### Prompt library

Open the book icon beside **+** in the composer or press **Ctrl+Shift+P**
(**Cmd+Shift+P** on macOS). In narrow windows choose **+ → Prompt library**.
You can use the library while signed out.

1. Choose **New prompt** or **Save current draft** in the library. You can
   also choose **Save to prompt library** under a question you sent. Only
   the text is copied. Give the template a unique name of up to 100 characters.
2. Write a prompt such as `Explain {{topic}} to {{audience}}. Give one example of {{topic}}.`
   Choose **Save and preview**. Fill in each field once and check the result
   as you type. To get started with an empty library, choose **Try an example**.
3. Choose **Insert at cursor** or **Replace selection** to update your draft
   in one undoable edit. **Open in new tab** starts a separate text-only
   draft. Review the draft and send it when ready.

Search matches words across names and prompt text, ignoring case. Use ↑ and ↓
to choose a result and Enter to preview it. The preview also offers **Edit**,
**Duplicate** and **Delete**. Escape goes back. **Ctrl+Enter** (**Cmd+Enter**
on macOS) saves in the editor and inserts in the preview.

Variable names are case-sensitive. They can contain letters, numbers, spaces,
underscores and hyphens. Repeated names share a value. Write `\{{topic}}` to
insert the literal text `{{topic}}`. Values are plain text and must contain
at least one non-space character. A prompt supports up to 32 distinct variables
and 1 MiB of expanded UTF-8 text.

Templates are stored locally in plain text. Avoid saving secrets. Filling in
a preview leaves the template unchanged. Deleting a template leaves existing
drafts and messages intact.

### Export a conversation

Open **…** beside a saved chat in the sidebar, or use the arrow beside **+**
for the current chat. Choose **Export conversation…** and select **Markdown**
for reading or [**JSON**](crates/application/README.md#transcript-format)
for structured data. Choose **Copy** for the clipboard or **Save as…** for a
new file. Magenta leaves existing files untouched.

The export includes the title and every saved message, even those outside
the current page. It labels stopped and failed replies and counts omitted
images. Finish or stop any active reply and retry a failed save first.
You can still export another saved chat while that reply is running.

Drafts, image files, project settings and tool activity stay out of the
export. **Review the title and messages before sharing.** They can still
contain private details, code or paths. Deleting the chat leaves exported
files and clipboard copies in place. See the [backup guide](docs/alpha.md#local-data)
for preserving images and other app data.

## Current features

- Streaming chat with cancellation, Markdown, syntax-highlighted code, inline
  code, copy actions, and inline/display math rendered with RaTeX.
- Up to four local image attachments per message, with validation and
  managed copies so moving the original file does not break history.
- Local Turso history with pins, rename, confirmed deletion, generated titles,
  [find and archive](#find-and-archive), and navigation to matched messages. Pages contain up to
  50 messages. The conversation view retains at most 150 rendered messages.
- Model-aware context budgeting that selects recent whole turns independently
  of the visible page and indicates when older context was omitted.
- Conversation tabs with independent drafts, optional project access, model
  and effort choices, and indicators for running replies, reviews and failed saves.
- A [searchable prompt library](#prompt-library) with named templates,
  reusable variables and live insertion previews.
- [Conversation branches and temporary model comparisons](#branch-and-compare).
- [Explicit file excerpts and project instructions](#project-context).
- Registered projects, project conversations, and a read-only code workbench
  with a collapsible explorer, independent file tabs, breadcrumbs, search, and
  folding. Each open conversation keeps its own workbench when you switch tabs.
- File and unified-diff view modes for agent changes, change status, hunk
  navigation, and a per-tab view selection. Review diffs in the read-only
  workbench and approve changes in the conversation.
- A Git-aware Changes panel with repository status, staged and unstaged groups,
  file diffs, per-file and bulk stage/unstage actions, and confirmed commits.
- Workspace listing, literal/semantic search, bounded reads, file and directory
  creation, and patch previews. Approved edits are staged in AgentFS for a final
  Apply or Discard decision. Ordinary edits can be approved individually or for
  the current run. Protected reads still need individual approval.
- An animated pixel-grid loader and an expandable activity rail with Steps,
  Reasoning, Search, and Tools views, bounded details, real project search
  matches, and automatic collapse when the response reaches its final answer.
- Persistent, categorized response failures with relevant recovery actions,
  preserved partial output, and copyable, allowlisted diagnostic details.
- Provider-advertised `/plan`, `/review`, and `/explain` commands with a
  searchable, keyboard-accessible palette, one-turn command persistence, and
  read-only project tools for planning and review.
- Graphite dark and warm ivory light themes, restrained magenta accents, and
  separate UI, code, and math typography preferences in a TOML-backed settings
  window.

The sidebar spans the full height of the window. The titlebar stays within
the main panel, beside the sidebar.

[Dark start screen](assets/magenta-start-dark.png) ·
[Light start screen](assets/magenta-start-light.png) ·
[Project attached](assets/magenta-start-project.png) ·
[Activity timeline](assets/magenta-activity.png)

![Magenta conversation beside the code workbench](assets/magenta-code-workbench.png)

These interface previews use in-memory example conversations and account data.
See the [preview instructions](crates/ui/README.md#interface-previews) to regenerate them.

## Documentation and crate ownership

Each crate has a guide to its responsibilities, public API, source layout, and
verification commands. The package names below are also the names accepted by
`cargo -p`.

| Crate | Responsibility | Direct internal runtime dependencies |
| --- | --- | --- |
| [magenta-core](crates/core/README.md) | Domain values, ports, stream contracts, context budgeting | None |
| [magenta-application](crates/application/README.md) | Sending, regeneration, retry, agent orchestration, history and project workflows | core |
| [magenta-providers](crates/providers/README.md) | OpenAI authentication, model discovery, streaming; deterministic demo provider | core |
| [magenta-storage](crates/storage/README.md) | Turso history and agent data, legacy SQLite, embeddings, attachments, TOML settings | core |
| [magenta-workspace](crates/workspace/README.md) | Workspace access, AgentFS review, code indexing, repository operations, Bubblewrap commands | core |
| [magenta-ui](crates/ui/README.md) | GPUI conversations, composer, workbench, Changes panel, themes and settings | application, core |
| [magenta-desktop](crates/desktop/README.md) | `magenta` executable, adapter wiring, assets, windows and diagnostics | All six library crates |

See also the [development guide](docs/development.md) and
[error-handling guide](docs/error-handling.md). Generate the API reference with:

```bash
cargo doc --workspace --locked --all-features --no-deps
```

Cargo's default workspace member is `magenta-desktop`. Use `--workspace` when
you intend to document or test every crate; `--all-targets` alone does not select
all workspace packages.

## How a conversation runs

The desktop crate constructs concrete providers and stores and injects their
core traits into the application and UI. Core does not depend on GPUI, HTTP, or
SQLite. Application code uses ports rather than concrete adapters.

1. A workflow validates the request and asks storage to prepare a durable turn.
2. Storage selects budgeted context and commits the user message and a streaming
   assistant placeholder before provider work starts.
3. The UI consumes the returned stream, batches visual updates, and owns its
   cancellation lifetime. Agent runs additionally process tools and approvals.
4. Completion, cancellation, or failure saves the terminal message. Reasoning
   summaries and observable tool transitions are grouped into the assistant's
   Thinking timeline; individual text deltas do not write to SQLite.

Retry appends a new assistant attempt while retaining the failed response and
excluding its partial text from request context. Regeneration replaces the
addressed assistant response. Both require the same project access as the
original response. After changing projects, send a new message instead.
**Prepare continuation** fills a draft for you to review before sending.

## Local data and settings

| Data | Location |
| --- | --- |
| Conversations, projects, assistant traces | `<platform-local-data>/magenta/magenta.db` |
| History upgrade backups | `<platform-local-data>/magenta/app-db-backup-*/` |
| Managed image copies | `<platform-local-data>/magenta/attachments/` |
| Project memory, code index, cache and session records | `<platform-local-data>/magenta/projects/<root-hash>/agent.db` |
| Project instructions | `<platform-local-data>/magenta/projects/<root-hash>/instructions.txt` |
| AgentFS review overlays | `<platform-local-data>/magenta/agentfs/` |
| Cached embedding models | `<platform-local-data>/magenta/models/` |
| Prompt templates | `<platform-local-data>/magenta/prompts.json` |
| Daily rotating logs | `<platform-local-data>/magenta/logs/` |
| User preferences | `<platform-config>/magenta/settings.toml` |
| Provider credentials | Operating system keyring |

On Linux, local data normally lives under `~/.local/share` and configuration
under `~/.config`; `XDG_DATA_HOME` and `XDG_CONFIG_HOME` are respected. History,
attachments, and activity records are local and unencrypted. Selected message
context, attached images, and agent tool results are sent to the connected
provider to perform the requested work. Diagnostics have no built-in upload.

Only one instance can own a history database at a time. Before upgrading
history, Magenta saves a verified copy, including database sidecars. Older
SQLite history is retained separately. See the
[Alpha data and backup contract](docs/alpha.md#local-data).

On normal close, Magenta waits for pending saves and project reviews. After
an abrupt exit, interrupted responses reopen as stopped and unsaved output
may be lost. A failed save keeps the response visible for retry. Resolve it
before sending again in that conversation.

If Magenta closed with staged project edits, open the conversation marked
with a shield in the sidebar. **Recovered project edits** lists the saved
paths. Select a file to preview its diff, then choose **Apply to project**
or **Discard changes**. Recovery never reruns tools or writes to the project
automatically. See [review recovery](docs/alpha.md#recovering-project-edits)
if the project moved, a file changed, or Magenta closed during Apply.

Deleting a conversation removes its live records and managed image copies.
Original files, project files and any earlier backups remain. Forgetting a
project removes its sidebar shortcut and keeps the folder and conversations.

Settings apply across Magenta windows and persist without blocking the UI. A
complete schema example is:

```toml
version = 3

[appearance]
theme = "dark"

[typography]
ui_font = "system-ui"
ui_size = 15
monospace_font = "system-monospace"
monospace_size = 13
math_font = "default"
inline_math_size = 13
display_math_size = 16

[generation.chat]
provider = "openai"
model = "gpt-5.4"
effort = "medium"

[generation.work]
provider = "openai"
model = "gpt-5.6-codex"
effort = "high"

[onboarding]
setup_acknowledged = false
```

The optional `generation.chat` and `generation.work` tables correspond to
**Without a project** and **With a project** in Settings. They seed new
conversations. Omitting a table selects **Automatic**, which uses the
highest-priority live model and its provider-defined default effort.
Attaching or detaching a project preserves an explicit choice or an existing
conversation's saved configuration. Supported effort strings are `none`,
`minimal`, `low`, `medium`, `high`, `xhigh`, and `max`. Non-empty provider-specific
strings are also retained as custom effort values.

If a configured model, provider, or effort is unavailable, Magenta keeps the TOML
value unchanged, uses the best live fallback, and shows one deduplicated warning
notice until the requested or effective value changes. An incomplete generation
table is treated as Automatic, retained in the source file, and reported to
diagnostics. Version-1 settings load with both generation preferences unset;
version-2 settings retain those preferences. Both load with setup unacknowledged
and are upgraded to version 3 only on a subsequent explicit save. The
`onboarding.setup_acknowledged` preference records dismissal or completion of
first-run setup; live readiness remains available in Settings.

Appearance accepts `system`, `light`, or `dark`; math styles accept `default`,
`roman`, `sans-serif`, or `typewriter`. The UI labels those math choices as KaTeX
styles. Font sizes accept values from 8 through 72, with invalid sizes falling
back to defaults. Component-specific text sizes also contribute to the visual
hierarchy; the UI size setting is not a global zoom control.

System font choices resolve to preferred installed families, starting with
Manrope for UI text and Google Sans Code for code, with platform fallbacks.
These fonts are not bundled or downloaded. A named family can be selected in
Settings. Existing saved preferences remain in effect after an update.

TOML saves preserve comments and unknown keys. **Reload from disk** applies a
successfully parsed file. **Restore defaults** backs up an existing file to a
`settings.toml.bak-*` sibling before attempting to save defaults. A malformed
TOML file must be repaired before that save can succeed. Credentials are never
stored in this file.

### Typed commands

Type `/` at the start of the composer to search the provider's command catalog.
Select a command with Enter, Tab, or the mouse. You can select a project
command before attaching a folder. Send becomes available once its
requirements are met.

| Command | Project | Subject |
| --- | --- | --- |
| `/explain` | Optional | Text or an image |
| `/plan` | Required | Text or an image |
| `/review` | Required | Optional. Defaults to reviewing the current changes. |

Each command applies to one submission. Retries and regenerations reuse the
saved command and report when the provider no longer offers it. With a project
attached these commands can use only read-only tools (`list_files`,
`search_text`, `search_code`, `read_file`, `repository_status`, `repository_diff`).

Unknown slash-prefixed text remains a normal prompt. With a project attached,
a prompt beginning with `/remember ` also saves the following text as active
project memory. This shortcut is separate from the command palette.

## Agent behavior and limits

File tools resolve paths beneath the selected canonical workspace root. Use
relative paths and `.` for the root. Parent traversal, paths escaping through
symlinks, and `.git` access are rejected. Protected reads such as `.env` files
need approval; protected file creation and patching are disallowed.

**Approve workspace edits for this run** covers eligible file creation and
patches only. It expires when the run ends and does not authorize protected
reads or commands. Every file mutation still goes through a preview and commit
check, including checking that an existing file has not changed since preview.

The desktop build checks Bubblewrap availability and keeps commands disabled
until the reviewed AgentFS overlay can be mounted inside the sandbox. File
tools remain available.

When command execution is enabled, Linux commands run through Bubblewrap with a
writable workspace, read-only system/toolchain mounts, an isolated temporary
home, no network, and no stdin.
The host home is not mounted wholesale; protected workspace paths and Git
metadata are masked. Approval is for the displayed command and its arguments,
not a per-file authorization for everything that command might change.

Discovered Rust, Node.js, and pnpm toolchains can be exposed to the sandbox.
pnpm uses offline mode and can reuse discovered cached packages through a
temporary store index. A package absent from the local cache cannot be fetched
inside the current sandbox.

The current guard permits up to **64 tool rounds and 256 tool calls per run**.
It stops before executing a third consecutive identical tool batch, comparing
tool names and normalized arguments. These are fixed guards, not user settings.
See the [application guide](crates/application/README.md) for orchestration and
the [workspace guide](crates/workspace/README.md) for file and command limits.

## Development

```bash
cargo fmt --all -- --check
cargo test --workspace --locked --all-features
cargo clippy --workspace --locked --all-targets --all-features -- \
  -D warnings -W clippy::pedantic -W clippy::nursery -W rust-2018-idioms
```

UI changes also need a real-window check. The
[development guide](docs/development.md) covers setup, focused crate checks,
documentation builds, and the manual review checklist.

## Current boundaries

Additional providers, non-image attachments, remote image URLs, clipboard image
capture, raw/private reasoning, and rich citation events are not implemented.
The Thinking timeline shows provider-authored reasoning summaries and observable
execution steps only; it never renders encrypted or private reasoning content.
The workbench does not provide direct editing, Git branch management,
Git branch comparison or side-by-side diffs. Repository operations are limited to status,
diffs, staging/unstaging, and commits. Closing a conversation tab releases its
file views and diff previews. Open tabs and unsent drafts last only for the
current window. Saved conversations remain available after restart.

Context selection uses conservative estimates, not an exact provider tokenizer
or conversation summarization. Budgeting is applied when preparing a turn or
retry; provider-specific tool continuations are not automatically compacted.
Network-enabled or interactive workspace commands are not supported.

The original visual direction drew inspiration from the
[Mogonta AI Chat Workspace design](https://dribbble.com/shots/27203662-Mogonta-AI-Chat-Workspace-UI-Design).
Magenta is an independent implementation and is not affiliated with the designer.
