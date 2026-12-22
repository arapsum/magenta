# Magenta desktop feature milestones

Research and implementation plan · 22 December 2026

**Start with portable conversations, then make good prompts reusable.**
A user should be able to take a long investigation out of Magenta, turn one
of its questions into a fresh draft, and explore an alternative in another
tab. Those workflows build on the unified composer and local history. They
work without new provider permissions or a second sign-in.

This is the product track alongside the [Alpha release roadmap](../ROADMAP.md).
It leaves the Ubuntu qualification, review, reliability and packaging gates
in place. The later milestones are proposals for future releases.

## What to borrow

I compared first-party documentation and release notes for desktop chat
clients, local AI workspaces and coding tools. The selection favors breadth
across conversation management, reusable context, long-form outputs, model
choice and reviewable agent work. These are documented product patterns.
Availability can vary by build, plan and operating system. This is a desk
review, without comparative performance tests or an exhaustive market ranking.

| Reference and evidence | Useful behavior | Magenta adaptation |
| --- | --- | --- |
| [Msty Studio exports](https://docs.msty.ai/studio/v3/conversations/export-import) and [split chats](https://docs.msty.ai/studio/v3/conversations/split-chat) | Save or copy a readable branch, export structured data and optionally send a prompt to several models. | Use one transcript for file and clipboard. Compare answers later with an explicit send to each model. |
| [VS Code session history](https://code.visualstudio.com/docs/agents/run/sessions/session-history) and [session management](https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions) | JSON export, Markdown copying, reversible archive and forking from an earlier request. | Make export independent of the rendered page. Separate hiding a chat, starting a branch and deleting data. |
| [BoltAI Prompt Library](https://help.boltai.com/en/help/articles/0616287-prompt-library-and-memories) and [Msty prompts](https://docs.msty.ai/studio/v3/prompts) | Store frequently used prompts and insert them for editing. Msty also supports variables. | Reuse the text of a prior question first. Add named, searchable snippets with an insertion preview. |
| [ChatGPT projects](https://help.openai.com/en/articles/10169521-projects-in-chatgpt) | Project instructions and sources stay with a project. Branches preserve the original discussion. | Tie visible project instructions to the attached folder. Keep file access separate from copied text. |
| [Chatbox changelog](https://chatboxai.app/en/help-center/changelog) | Regeneration creates alternate responses with a branch selector. | Preserve an existing answer when trying a different approach. Keep tool execution out of branch creation. |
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
| A · Portable transcripts | Copy Markdown, save Markdown or JSON | Existing durable history | Low | Alpha roadmap §5 |
| B · Reusable prompts | Reuse a question in a fresh tab, then save named templates | Existing tab and composer state | Low to medium | Now |
| C · Find and organize | Find within one chat, archive and restore | Search and verified migrations | Medium | Next |
| D · Branch and compare | Fork at a message, compare two replies | A, stable message identity, attachment ownership | High | After C |
| E · Explicit project context | Attach a file excerpt, view the context budget, save project instructions | Existing workspace policy and context budgeting | High | After B |
| F · Review inbox | Collect approvals, unsaved replies and pending edits across projects | Existing run coordinator and recovery | Medium | Can proceed alongside C |
| G · Working documents | Keep an answer as a local note, compare revisions and export | A and verified migrations | Medium | After A and C |
| H · Provider choice | Validate a second provider, then local models and presets | Alpha release and provider tests | High | Post-Alpha |
| I · Repeatable tasks | Manually run a saved task, then consider schedules and isolated worktrees | B, E, F and a reviewed command sandbox | High | Post-Alpha |

### A · Portable transcripts

- Offer **Copy as Markdown**, **Export Markdown…** and **Export JSON…** from
  a saved chat. Read the whole saved thread in order, including earlier pages.
  Label failed and stopped messages and represent images by count.
- Use a dedicated projection containing only the title and conversation text
  with role, status and image count. Exclude drafts, credentials, project
  paths, attachments, provider diagnostics and tool traces as metadata.
  The typed message text can itself contain sensitive information.
- **Done when** both stores agree on a thread longer than 150 messages, the
  clipboard matches Markdown output, JSON has a version, cancel creates
  nothing, existing files survive collisions and active or unsaved replies
  cannot produce a silently incomplete transcript. Import and a full backup
  with media are separate work.

### B · Reusable prompts

- **B1** Add a reuse action beside a user's message. Open its exact text in
  a new editable tab. Preserve the source draft and leave the project,
  command, retry, attachments and message history in the original chat.
- **B2** Save named prompts locally. Search, edit, duplicate and remove them.
  Preview variable values before insertion. Offer insertion at the cursor
  and a fresh tab. Keep built-in slash commands typed and distinct.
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

### D · Branch and compare

- Fork through an explicit saved turn in a new tab. Record its origin.
  Keep independent copies or reference-counted ownership of managed images.
  Later compare two responses with separate model choices and explicit cost
  and context disclosure before a second request.
- **Done when** deleting either chat leaves the other readable, forks never
  replay a tool, and either response can be canceled independently. The first
  comparison is read-only with respect to the project.

### E · Explicit project context

- Select a file or lines from the workbench. Show a removable source chip,
  the excerpt and estimated budget before sending. Revalidate scope and
  changes on submit. Treat file contents as data. Later allow visible,
  user-authored project instructions with a per-turn override.
- **Done when** detaching or switching folders invalidates stale references,
  protected paths and oversized files fail safely, and a retry cannot gain
  access to a different folder. Keep automatic retrieval distinguishable.

### F · Review inbox

- Aggregate running, blocked, failed-save and pending-review states. Open
  the exact message in its owning tab and reuse the existing decision UI.
  Include recovered reviews when the owning tab is closed.
- **Done when** a two-project restart restores the correct targets and
  retrying a decision write cannot apply an edit twice. Keep approvals
  specific to a tool invocation. No bulk approval.

### G · Working documents

- Promote an answer or code block to a local Markdown note, keep its source
  link and compare revisions. Allow a deliberate save outside the app.
- **Done when** a restart preserves edits, undo restores an earlier revision
  and changes to a note do not rewrite chat history or touch project files.
  Defer executable previews until a separate isolation review.

### H · Provider choice

- Follow the Alpha roadmap's second-provider plan first. Add capability
  tests for streaming, cancellation, images, limits, default choices,
  supported commands and unavailable models. Evaluate a local runtime next.
- **Done when** the UI identifies where data will go, incompatible controls
  explain their availability, and a failed local request never silently
  routes to a cloud provider. Verify offline behavior with networking blocked.

### I · Repeatable tasks

- Start with reusable task instructions, a manual run, per-run permission
  checks, cancellation and an inbox entry. Evaluate scheduled read-only tasks
  before writes. Compare isolated worktrees with the existing AgentFS review
  model, including conflict checks and cleanup.
- **Done when** interrupted jobs recover without duplicate execution, revoked
  access prevents a run, and no scheduled job can grant its own approvals.
  Keep desktop commands disabled until the Alpha sandbox requirement is met.

## Verification for each delivery

Use the [repository checks](../CONTRIBUTING.md#validate-a-change), temporary
profiles and synthetic provider data. Exercise the real desktop, keyboard
navigation, narrow windows, long history, error handling and tab switches
during asynchronous work. Update the [user guide](../README.md), relevant
crate guides and this map when behavior ships. Keep release qualification
evidence in the Alpha roadmap.
