# Changelog

## 0.1.0-alpha.1 — unreleased

This is the first experimental Alpha candidate for technical Linux users.
The release target is Ubuntu 24.04 on Wayland and X11. Packaging, release
automation, and the remaining Alpha exit checks are tracked in [ROADMAP.md](ROADMAP.md).

### Added

- Start a trusted coding CLI from the sidebar, Session board, project,
  approved task or claimed build worktree. Review native requests and
  resume supported sessions. In a terminal session, switch between direct
  input and a chat composer with Alt+G.
- Search agent profiles, choose a default, select a chat provider and
  manage saved prompts in Configuration.
- Open Files, Changes, Kanban and Notes beside a chat or agent. Expand the
  panel to review all four task stages. Pending agent decisions stay
  reachable when the panel fills the window.

- Stage or unstage a reviewed hunk, track reviewed diffs, collect local
  feedback into a draft and copy a branch summary for a pull request.
- Preview Markdown, annotate plan passages, browse CSV and TSV files
  and chart numeric tables in completed answers.
- Find idle and running chats on the Session board, jump to a decision
  with F8, rearrange conversation panes and prepare separate drafts.
- Review usage by model and project, search tool history, quote a saved
  chat and browse a selected Claude Code or Codex session locally.

- Color project folders, focus a group and restore hidden projects.
- Search project contents with file patterns, case and whole-word filters.
  Start with a code selection and open a match at its line and column.
- Search recent commits, follow one file’s history and inspect changes in
  a local commit without switching branches.
- Save named file bookmarks across restarts, navigate back and forward
  between positions, and keep pinned files open when closing other tabs.

- Pin projects, assign local display names and organize folders into
  collapsible groups with live activity indicators.
- Switch folders with Ctrl+Shift+O, start independent project drafts
  and search one project’s active or archived history.
- Open Changes from a checkout summary, filter files by path or status
  and compare committed changes with a local base branch.
- Discover linked Git worktrees and create a new checkout after reviewing
  its source commit, branch and destination.

- Compare replies blind, vote locally or reveal the models, retry one side
  and bring both answers into a separate synthesis draft.
- Preview note Markdown, compare changed lines across saved revisions
  and quote a saved note into the current draft.
- Select messages across conversation pages, preview the exact export
  and save a self-contained HTML transcript for offline reading.
- Filter chat history by author, date, fenced code or images. Search
  archived chats explicitly and save queries for reuse on this device.

- Read formatted quotes in side chats and drafts. Edit a quote’s Markdown
  before sending, or expand a long passage in the conversation.
- Jump to a question by its opening words, see who wrote a Find match
  and fold long code blocks while keeping the complete code available to copy.
- Identify saved chats by model logo and spot drafts and hidden tabs.
  New chat returns to the existing blank tab in the window.
- Open **…** under a message to branch a chat or save a prompt.
- Search models by name or ID, read the selected model’s limits and
  choose an effort level even in a narrow composer.
- Preview theme choices and see changes to interface and code fonts live.
- Recognize files by type in the explorer and tabs. Use Quick Open or
  reopen a recent file directly from the empty editor.
- Preview the suggested transcript filename and check the sharing reminder
  beside the export actions in small windows.

- Resume up to three chats from the start screen, scoped to the current
  project. Cycle through starter prompts and review one before sending.
- Fold sidebar date groups while keeping active work and reviews visible.
- Read the original model and effort beside replies, check how many fields
  a template needs and preview the latest revision of each note.
- Inspect the version, local files and a sanitized summary in Settings.
  Copy the summary or open the issue chooser without automatically sharing it.
- Reduce motion and navigate the file tree and review inbox with the keyboard.
- Build a Linux desktop package with a desktop entry, checksums, component
  inventory and third-party notices using the Alpha release workflow.

- One conversation for questions, images and project tasks. Attach or detach
  a folder without leaving the thread or losing your draft.
- Conversation tabs with separate drafts and file views, keyboard navigation,
  background replies and a way to reopen a closed draft in the same window.
- Resizable split conversations, unread reply indicators and a searchable
  list of open tabs with filters for drafts, pins, activity and reviews.
- Choose a split partner from search, review idle tabs before closing
  them together and adjust how much completed activity each chat shows.
- Quote selected text or a full reply, ask about it in a temporary side
  chat, and jump between questions across conversation pages.
- Quick open project files, draft questions about attached lines and
  discuss one reviewed change in a side chat.
- Jump to a file location, copy its relative path with line and column,
  and reopen recently closed files at their previous positions.
- Inspect a saved reply’s model, stop reason and available token counts.
- Review a local text file and insert its contents without granting access
  to a folder. Start a temporary text chat outside saved history.
- Search actions from the keyboard with F1. Move saved prompt templates
  between libraries using reviewed JSON imports and exports. Start a new
  branch with an earlier question open for editing.
- Pin and reorder open conversation tabs within the current window.
- Bookmark individual questions and answers, search them and jump to the
  matching message. Search working notes and open the saved text as a draft.
- Copy or save an entire conversation as Markdown or versioned JSON from
  the sidebar or tab menu. Exports mark partial replies and omitted images.
- Reuse a question as an editable draft in a new tab without sending it or
  passing along attachments, commands or project access.
- Save named prompt templates from drafts or sent questions. Search by
  name or content, fill in variables, then preview the text before inserting
  it in the current draft or opening it in a fresh tab.
- Review and run a saved template once in a separate chat. Optionally
  choose a read-only project review and follow it from the inbox.
- Find matching messages across all pages of a chat with Ctrl+F. Archive
  and restore chats while retaining their messages and images.
- Branch from a completed reply in a new tab or send a reviewed question to
  two models or effort levels. Scroll formatted replies independently or
  read one at full width. Stop either temporary answer without canceling
  the other.
- Attach a file or selected lines with a preview and input estimate. Save
  local project instructions, override them once or skip them for a turn.
- Open pending approvals, failed saves and recovered edits across projects
  from the review inbox. Reject stale decisions if a newer request is active.
- Keep an answer or code block as a local Markdown note with a source link,
  revision comparison, restore and export.
- Choose an opt-in Claude or local Ollama chat preview in Settings. Switch
  at restart and retain separate model presets for each provider.
- Streaming, cancellation, Markdown, code, math and managed image attachments.
- Local conversation history, project registration, search, and response recovery.
- Workspace file previews, approvals, AgentFS staging, and final Apply/Discard.
- A read-only code workbench and Git status, diffs, staging, and confirmed commits.
- ChatGPT browser sign-in, live model discovery and defaults for new
  conversations with or without projects.
- One-turn `/plan`, `/review` and `/explain` commands. Project commands can be
  selected before attaching the folder.
- First-run setup guidance and persistent appearance, typography, and onboarding settings.
- An explicit Alpha support/privacy contract, contribution guide, and issue forms.

### Changed

- Show the active project branch and Git changes in the file explorer.
  Reveal files through clickable paths, wrap lines per tab and check the
  selected line range before attaching it. Expand code and return to the
  same chat draft.
- Render JavaScript and TypeScript lettering in color, distinguish tests
  and package manifests, and keep file icons visible on pinned tabs.
- Keep project controls with the draft and show keyboard hints for the
  current search or command. Compact layouts reserve space for results.
- Separate decisions and unsaved work from running replies in the inbox.
  Show chat readiness before optional project checks during setup.
- Refresh Codex catalog compatibility to expose current account models,
  including GPT-6.1, and keep long model lists scrollable in the picker.
- Refresh both themes with neutral surfaces, a fixed sidebar header and a
  composer that keeps its controls in place when typing starts.
- Open temporary chats and working notes from the title bar. On wide
  desktops, temporary and side chats float over the right of the workspace.
- Adapt prompt suggestions and file controls to the attached project. Keep
  unsent drafts with each conversation for the lifetime of the window.
- Add an opt-in native renderer for light, dark and compact interface previews.
- Establish `0.1.0-alpha.1` across all workspace packages, with shared MIT
  licensing, repository metadata, Rust requirements, and disabled crates.io publication.
- Pin the development toolchain to Rust 1.99.1 and update direct dependencies
  to their current stable releases, including GPUI Kit 0.9.0. Retain Turso 0.4.4
  as a documented AgentFS compatibility exception.
- Check all workspace targets with strict Clippy and warning-free Rust
  documentation, and configure weekly Cargo/GitHub Actions dependency updates.

### Fixed

- Show progress when a send starts and keep the draft intact if setup
  fails. Repeated presses of Enter during setup no longer add blank lines.
- Skip the local search model download for new empty projects. Use text
  matching while the model loads in the background for other projects.
- Retry a failed keyring lookup or disconnect in place. A canceled refresh
  or late browser redirect can no longer restore a signed-out account.
- Explain expired browser sign-ins, ignore stale callbacks and offer
  reconnection when model discovery rejects an expired credential.

- Prevent a second instance from marking an active response as stopped.
  Reject newer database schemas before changes and keep verified backups
  when upgrading or repairing history.
- Match retries and regenerations to the original project's access. A question
  sent without a project cannot gain tools through a later retry.
- Apply nested edits through existing directories, preserve file permissions,
  recheck conflicts and attempt rollback on partial failure. Enforce the same
  protected paths and read limits across file adapters.
- Keep pending reviews reachable after Stop, failed checks and navigation.
  A normal window close waits for unsaved responses and unresolved edits.
- Recover staged edits after a crash in the original conversation. Preview
  verified file diffs and choose Apply or Discard without replaying tools.
  Retry a failed decision save without writing project files twice.

### Known limitations

- OpenAI through ChatGPT sign-in is the only production provider.
- Built-in agent command execution remains disabled while the reviewed AgentFS overlay
  cannot be mounted inside the command sandbox.
- Local data is unencrypted. Workbench tabs are session-local, and interrupted
  streaming can lose text that has not reached a terminal save. Reviews
  created without durable approvals cannot be applied after a restart.
  Inspect project files manually if Apply was interrupted.
- See [Alpha limitations and privacy](docs/alpha.md) before using real projects.
