# Magenta desktop feature milestones

Research and implementation plan · 22 December 2026

**Delivered in the current build** · A through G cover
[portable transcripts](../README.md#export-a-conversation),
[reusing a question](../README.md#reuse-a-prompt), the
[prompt library](../README.md#prompt-library),
[find and archive](../README.md#find-and-archive),
[branch and compare](../README.md#branch-and-compare),
[project context](../README.md#project-context), the
[review inbox](../README.md#review-inbox) and
[working notes](../README.md#working-notes).

**Preview** · H adds [provider selection](../README.md#choose-a-provider)
and separate model defaults. OpenAI remains the Alpha provider. I delivers
[manually confirmed task runs](../README.md#run-a-saved-task). Scheduling
and command execution remain outside this preview.

The [second product round](desktop-round-two.md) covers the next nine
features and their verification in groups J, K and L. The
[Alpha release roadmap](../ROADMAP.md) tracks packaging and qualification
separately.
It leaves the Ubuntu qualification, review, reliability and packaging gates
in place. [The next nine features](desktop-round-two.md) build on this work
in groups of three.

## What to borrow

This comparison uses first-party documentation and release notes for 12
desktop chat clients, local AI workspaces and coding tools. The selection
favors breadth across conversation management, reusable context, long-form
outputs, model choice and reviewable agent work.
Availability can vary by build, plan and operating system. This is a desk
review, without comparative performance tests or an exhaustive market ranking.

| Reference and evidence | Useful behavior | Magenta adaptation |
| --- | --- | --- |
| [Msty Studio exports](https://docs.msty.ai/studio/v3/conversations/export-import) and [split chats](https://docs.msty.ai/studio/v3/conversations/split-chat) | Save or copy a readable branch, export structured data and optionally send a prompt to several models. | Use one transcript for file and clipboard. Compare answers later with an explicit send to each model. |
| [VS Code session history](https://code.visualstudio.com/docs/agents/run/sessions/session-history) and [session management](https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions) | JSON export, Markdown copying, reversible archive and forking from an earlier request. | Make export independent of the rendered page. Separate hiding a chat, starting a branch and deleting data. |
| [BoltAI Prompt Library](https://help.boltai.com/en/help/articles/0616287-prompt-library-and-memories) and [Msty prompts](https://docs.msty.ai/studio/v3/prompts) | Store frequently used prompts and insert them for editing. Msty also supports variables. | Reuse the text of a prior question first. Add named, searchable snippets with an insertion preview. |
| [ChatGPT projects](https://help.openai.com/en/articles/10169521-projects-in-chatgpt) | Project instructions and sources stay with a project. Branches preserve the original discussion. | Tie visible project instructions to the attached folder. Keep file access separate from copied text. |
| [Chatbox changelog](https://chatboxai.app/en/help-center/changelog) | Regeneration creates alternate responses with a branch selector. | Preserve an existing answer when trying a different approach. Keep tool execution out of branch creation. |
| [Cursor agent workflows](https://cursor.com/blog/agent-best-practices) | Save plans in the workspace, write project rules and reuse custom commands. | Let users review and save a plan as a local note. Require an explicit choice to attach instructions or write a file into the project. |
| [Zed Agent Panel](https://zed.dev/docs/ai/agent-panel) | Independent threads, archive, explicit context mentions and selected code as context. | Give users an explicit choice of project files or ranges, with a size preview and removal controls. |
| [AnythingLLM documents](https://docs.anythingllm.com/chatting-with-documents/introduction) | A thread attachment, indexed workspace material and pinned context have different lifetimes. | Show which excerpts will go to the provider and why. Start with one-turn references. |
| [Claude artifacts](https://support.claude.com/en/articles/17153992-what-are-artifacts-and-how-do-i-use-them) and [Cherry Studio](https://github.com/CherryHQ/cherry-studio) | Claude separates an editable output from the dialog. Cherry Studio brings notes, attachments and knowledge search into a desktop client. | Let users keep useful answers as versioned Markdown notes beside the transcript. Start with inert text. |
| [Codex app](https://openai.com/index/introducing-the-codex-app/) | Diff review, independent worktrees and a review queue for automation results. | Gather existing pending decisions in one inbox before allowing parallel project writes. |
| [LM Studio offline use](https://lmstudio.ai/docs/app/offline) and [presets](https://lmstudio.ai/docs/app/presets) | Run a downloaded model locally and switch reusable prompt and parameter bundles. | Add explicit provider capability checks and a local option after validating a second provider. |
| [Claude Cowork scheduled tasks](https://support.claude.com/en/articles/13854387-schedule-recurring-tasks-in-claude-cowork) | Repeated work has a schedule, instructions and tool permissions. | Start with a reviewed manual run and an auditable result. Defer unattended access until isolation is proven. |

For **daily chat**, use Msty Studio and BoltAI as the primary references.
For **project work**, favor Zed and Codex. For **user control over data**,
follow the explicit export choices in VS Code and the context boundaries in
AnythingLLM. Implement the behavior with Magenta's own Rust workflows,
GPUI controls and copy. No third-party implementation, branding or assets
are required.

## Delivery order

The order weighs how often the workflow helps, how much existing code it
can reuse, whether the action is reversible and what new data or permissions
it would expose. The risk estimates describe relative engineering complexity.

| Milestone | First usable change | Dependency | Risk | Release fit |
| --- | --- | --- | --- | --- |
| A · Portable transcripts | Copy or save Markdown or JSON | Existing durable history | Low | Delivered for Alpha milestone 5 |
| B · Reusable prompts | Reuse a question in a fresh tab, then save named templates | Existing tab and composer state | Low to medium | B1 and B2 delivered |
| C · Find and organize | Find within one chat, archive and restore | Search and verified migrations | Medium | Delivered |
| D · Branch and compare | Fork at a message, compare two replies | A, stable message identity, attachment ownership | High | Delivered |
| E · Explicit project context | Attach a file excerpt, view the context budget, save project instructions | Existing workspace policy and context budgeting | High | Delivered |
| F · Review inbox | Collect approvals, unsaved replies and pending edits across projects | Existing run coordinator and recovery | Medium | Delivered |
| G · Working documents | Keep an answer as a local note, compare revisions and export | A and verified migrations | Medium | Delivered |
| H · Provider choice | Validate a second provider, then local models and presets | Provider tests and separate release qualification | High | Opt-in previews |
| I · Repeatable tasks | Manually run a saved task, then consider schedules and isolated worktrees | B, E, F and scoped access | High | Manual runs delivered |

### A · Portable transcripts

- Open **Export conversation…** from the sidebar or tab menu. Choose
  Markdown or JSON and then **Copy** or **Save as…**. Include the whole
  saved thread in order, label partial replies and represent images by count.
- Use a dedicated projection containing only the title and conversation text
  with role, status and image count. Exclude drafts, credentials, project
  paths, attachments, provider diagnostics and tool traces as metadata.
  The typed message text can itself contain sensitive information.
- **Done when** both stores agree on a thread longer than 150 messages, the
  clipboard and file contents agree, JSON has a version, cancel creates
  nothing, existing files survive collisions and active or unsaved replies
  cannot produce a silently incomplete transcript. Import and a full backup
  with media are separate work.
- **Evidence** · [Both storage adapters](../crates/storage/test/context_and_paging.rs),
  [format contract](../crates/application/README.md#transcript-format) and
  [desktop interaction tests](../crates/ui/test/app/export.rs).

### B · Reusable prompts

- **B1** Use **Reuse prompt in new tab** beside a user's message. Put the
  exact text in a fresh editable draft without carrying over history, a
  project, command, retry target or attachments. Preserve the source draft.
  A pending model retry clears on tab switch as usual. See the
  [paged project chat tests](../crates/ui/test/app/reuse_prompt.rs).
- **B2** Save named templates from an editor, the current draft or a sent
  question. Search names and bodies, edit, duplicate and confirm deletion.
  Preview repeated variables, replace a selection, insert at the cursor or
  open a fresh tab. See the [template rules](../crates/application/test/prompts.rs),
  [persistence checks](../crates/storage/test/prompts.rs) and
  [desktop interaction tests](../crates/ui/test/app/prompts.rs).
- **Done when** B1 works from a paged or project chat without sending, and
  B2 survives restart, preserves unrelated drafts and never executes text
  as a tool instruction on insertion.

### C · Find and organize

- Scope find to the selected thread with previous and next results across
  pages. Keep the existing global finder. Add archive, restore and a filter
  for archived chats. Keep deliberately hidden threads out of recents.
- **Done when** moving between results preserves drafts and file views,
  archiving preserves history and images across restart, and pending reviews
  remain reachable. Verify the migration and rollback on both stores.
- **Evidence** · [Navigation and drafts](../crates/ui/test/app/thread_organization.rs),
  [SQLite rollback](../crates/storage/test/persistence/migration.rs) and
  [Turso upgrade retry](../crates/storage/test/turso/migration.rs).

### D · Branch and compare

- Fork through an explicit saved turn in a new tab. Record its origin.
  Keep independent copies or reference-counted ownership of managed images.
  Compare a reviewed question in two temporary streams with independent
  model and effort choices, input estimates and scrolling. Support
  comparing two efforts on one model. Explain the cost of both requests
  before sending.
- **Done when** deleting either chat leaves the other readable, forks never
  replay a tool, and either response can be canceled independently. The first
  comparison is read-only with respect to the project.
- **Evidence** · [Managed image ownership](../crates/storage/test/attachments.rs),
  [source navigation](../crates/ui/test/app/branch.rs) and
  [effort, scrolling and cancellation checks](../crates/ui/test/app/compare.rs).

### E · Explicit project context

- Select a file or lines from the workbench. Show a removable source chip,
  the excerpt and estimated budget before sending. Revalidate scope and
  changes on submit. Treat file contents as data. Allow visible,
  user-authored project instructions with a per-turn override.
- **Done when** detaching or switching folders invalidates stale references,
  protected paths and oversized files fail safely, and a retry cannot gain
  access to a different folder. Keep automatic retrieval distinguishable.
- **Evidence** · [Workspace reads](../crates/workspace/test/excerpt_files.rs),
  [turn validation](../crates/application/test/work_regeneration.rs) and
  [instruction overrides and conflicts](../crates/ui/test/components/prompt_input/instructions.rs).

### F · Review inbox

- Aggregate running, blocked, failed-save and pending-review states. Open
  the exact message in its owning tab and reuse the existing decision UI.
  Include recovered reviews when the owning tab is closed.
- **Done when** a two-project restart restores the correct targets and
  retrying a decision write cannot apply an edit twice. Keep approvals
  specific to a tool invocation. No bulk approval.
- **Evidence** · [Two-project restart, retries and stale decisions](../crates/ui/test/app/review_inbox.rs),
  [review navigation and recovery](../crates/ui/test/app/workspace_review.rs)
  and [inbox ordering](../crates/ui/src/app/runs/inbox.rs).

### G · Working documents

- Promote an answer or code block to a local Markdown note, keep its source
  link and compare revisions. Allow a deliberate save outside the app.
- **Done when** a restart preserves edits, undo restores an earlier revision
  and changes to a note do not rewrite chat history or touch project files.
  Defer executable previews until a separate isolation review.
- **Evidence** · [Fenced blocks and safe export](../crates/application/test/notes.rs),
  [persistence](../crates/storage/test/notes.rs) and
  [desktop revisions and source navigation](../crates/ui/test/app/notes.rs).

### H · Provider choice

- Follow the Alpha roadmap's second-provider plan first. Add capability
  tests for streaming, cancellation, images, limits, default choices,
  supported commands and unavailable models. Evaluate a local runtime next.
- **Done when** the UI identifies where data will go, incompatible controls
  explain their availability, and a failed local request never silently
  routes to a cloud provider. Verify offline behavior with networking blocked.
- **Preview** · Each provider has its own default model preset. Selection
  takes effect on restart. Chat-only previews have no workspace tools.
  See [Claude fixtures](../crates/providers/test/anthropic.rs),
  [Ollama loopback tests](../crates/providers/test/ollama.rs),
  [destination checks](../crates/desktop/test/backends.rs) and
  [model removal and saved history](../crates/ui/test/app/account.rs).
  Live Claude API access and an installed Ollama model still need
  separate qualification before production support.

### I · Repeatable tasks

- Start with reusable task instructions, a manual run, per-run permission
  checks, cancellation and an inbox entry. Evaluate scheduled read-only tasks
  before writes. Compare isolated worktrees with the existing AgentFS review
  model, including conflict checks and cleanup.
- **Done when** interrupted jobs recover without duplicate execution, revoked
  access prevents a run, and no scheduled job can grant its own approvals.
  Keep desktop commands disabled until the Alpha sandbox requirement is met.
- **Delivered** · Review the template and destination, then run once in a
  new chat. Project review requires a registered folder and read-only tools.
  The [scheduling and isolation evaluation](repeatable-tasks.md) keeps
  execution manual and retains AgentFS for edit review.
- **Evidence** · [Restart](../crates/application/test/persisted_workflows.rs),
  [revocation and replay](../crates/application/test/work_regeneration.rs),
  [preview, inbox navigation and cancellation](../crates/ui/test/app/prompts.rs).

## What has been verified

On 22 December 2026 the Linux desktop checks used disposable profiles
under headless Mutter on Ubuntu 26.04.1. The X11 client ran through
XWayland. The Wayland client ran directly. Export checks used the native
file picker and the same synthetic two-message conversation.

- The X11 client copied JSON and saved Markdown. The Wayland client
  copied Markdown and saved JSON. Clipboard text and saved files matched
  byte for byte in both formats. Both new files had owner-only permissions.
- The X11 client also opened a prompt as an unsent draft in another tab
  and switched back to the original conversation. The automated tests
  cover images, project state, older pages and interrupted saves.
- Both clients saved the example template, restarted, found it by a word
  in its body and filled in two variables. The inserted text matched byte
  for byte, including both uses of the first variable and a blank line.
  The owner-only library file retained the template without the filled values.
- X11 found three matches across a 64-message chat, excluding another
  chat containing the same word. Both clients branched at the first reply,
  returned to the source draft and retained the two-message branch history
  after restart. The archived chat survived restart and Wayland restored it.
- X11 previewed lines 5–6 of a seven-line file with a token estimate.
  Wayland read back the project instructions after restart.
- X11 compared two long Markdown replies with C and Rust examples at
  1920 × 1010. Scrolling B left A, the model headers and the footer in
  place. Reading a single reply and returning to both sent no new
  requests. The clipboard matched both the full Markdown and a single
  C block byte for byte. At 740 × 760 the A and B controls switched
  between full-width replies. On Wayland the same question reached two
  models and history stayed empty after restart. These checks used a
  loopback fixture with fixed effort. GPUI tests exercised both effort
  menus, switching models and comparing two levels of one model.
- X11 opened the review inbox from a second tab and returned to the
  original reply during a delayed stream. The reply finished once and
  the second draft survived. Two-project recovery and decision-write
  failure cases used GPUI test fixtures.
- X11 created a note, saved an edit, restarted, compared both versions
  and exported the edited text through the native file picker. The new
  Markdown file had mode 0600. Wayland restored the earlier text after
  restart and retained all three revisions.
- With only a loopback interface and no credentials, both clients streamed
  and stored replies from a local Ollama protocol fixture. The opening
  prompt and title request both stayed local. A simulated 503 produced a
  failed reply. A server reporting cloud mode enabled received only the
  status check. X11 also selected Anthropic, continued to use the saved
  local model for a new tab until restart and then displayed guidance
  for the missing API key.
- X11 ran a filled template through the same loopback fixture. Restart
  preserved the titled chat and complete reply. Wayland was interrupted
  during a delayed response and recovered it as stopped. The fixture saw
  exactly one chat request in each case, with only the filled user text.

Release qualification on Ubuntu 24.04 remains a separate check on the
[Alpha roadmap](../ROADMAP.md).

## Verification for each delivery

Use the [repository checks](../CONTRIBUTING.md#validate-a-change), temporary
profiles and synthetic provider data. Exercise the real desktop, keyboard
navigation, narrow windows, long history, error handling and tab switches
during asynchronous work. Update the [user guide](../README.md), relevant
crate guides and this map when behavior ships. Keep release qualification
evidence in the Alpha roadmap.
