# magenta-ui

Magenta's native GPUI application shell and components. This crate depends on
`magenta-application` and `magenta-core`; concrete storage, provider, and
workspace adapters are injected by the desktop crate. UI code owns interaction
state, rendering, background-task lifetimes, and recovery presentation.
[Workspace overview](../../README.md).

## Public entry points

[src/lib.rs](src/lib.rs) exports `MainView`, `MainServices`, `init_settings`, `set_active_backend`,
`MagentaError`, `Result`, and error-presentation helpers. `MainServices` supplies
account, model, settings, note and prompt storage ports plus optional agent and
project workflows.

The public [theme module](src/theme.rs) registers bundled themes and provides
`init`, `available`, `apply`, `apply_named`, and `toggle`. `ThemeInitOutcome`
allows desktop startup to report a theme failure while using a default theme.
Initialize GPUI Kit and settings globals before constructing the main view;
the [desktop entry point](../desktop/src/main.rs) shows the complete setup.
`UiIcons` is the small additional icon asset source; compose it with GPUI Kit's
default `Assets` and the desktop assets when embedding `MainView` elsewhere.

## Source map

| Area | Source and responsibility |
| --- | --- |
| Main application | [app/mod.rs](src/app/mod.rs), [app/render](src/app/render/mod.rs): services, view composition, layout |
| Transcript export | [app/export](src/app/export/mod.rs) owns format selection, the file picker, background work and clipboard |
| Review inbox | [Projection](src/app/runs/inbox.rs) and [navigation](src/app/review_inbox.rs) for active runs, approvals, failed saves and recovered edits |
| Search open tabs | Ctrl+Shift+A or Cmd+Shift+A on macOS |
| Open a tab search result beside the current chat | Alt+Enter or Option+Enter on macOS |
| Split conversations | Ctrl+Alt+S or Cmd+Alt+S on macOS |
| Focus the other pane | F6 |
| Session board | Ctrl+Alt+B or Cmd+Alt+B on macOS |
| Jump to attention | F8 |
| Annotate a Markdown selection | Ctrl+Alt+M or Cmd+Alt+M on macOS |
| Latest unread reply | Ctrl+Shift+U or Cmd+Shift+U on macOS |
| Previous / next question | Alt+Page Up / Page Down or Option+Page Up / Page Down on macOS |
| Quick Open | Ctrl+P or Cmd+P on macOS |
| Message bookmarks | [Finder](src/app/finder/mod.rs) searches bookmarked messages and opens their exact page. The conversation view tracks saved markers across page changes |
| Working notes | [Notes](src/app/notes/mod.rs) opens a separate editor with revision history, export and a link back to the saved turn |
| Provider selection | [Settings](src/app/settings_window/providers.rs) chooses the next provider. [Session state](src/settings.rs) pins the current destination until restart |
| Action palette | [Local commands](src/app/finder/palette.rs) filter by label, alias and shortcut inside the finder and defer to the normal review screens |
| Prompt library | [app/prompts](src/app/prompts/mod.rs) owns search, editing, preview fields, persistence tasks and the original insertion target |
| Thread navigation | [Find](src/app/thread_find.rs), [archives](src/app/history/archive.rs) and [branching](src/app/history/branch.rs) |
| Reply details | [Inline disclosure](src/components/conversation/rendering/reply_details.rs) reads the saved model and outcome |
| Text file context | [Picker and draft selection](src/components/prompt_input/state/text_files.rs) keep the preview bound to the original composer |
| Temporary chat | [Session](src/app/temporary/mod.rs) owns temporary turns, the input and the cancellable stream independently of saved tabs |
| Temporary comparisons | [app/compare](src/app/compare/mod.rs) keeps separate model and effort pickers, scroll offsets, streams and cancellation controls |
| Explicit context | [Workbench selection](src/components/agent_workbench/excerpts.rs), [composer sources](src/components/prompt_input/state/project_excerpts.rs) and [project instructions](src/components/prompt_input/state/instructions.rs) |
| Conversation tabs | [app/tabs](src/app/tabs/mod.rs) manages open views, closed drafts, keyboard actions and title bar controls |
| Parallel work | [Session board](src/app/tabs/sessions/mod.rs), [multi-chat drafts](../../docs/session-board.md) and [split controls](src/app/tabs/split.rs) |
| Activity history | [Insights, tool lookup, saved excerpts and local session previews](src/app/activity/mod.rs) |
| Preview tools | [Project document and table views](src/components/agent_workbench/previews/mod.rs), [answer charts](src/components/conversation/rendering/charts.rs) |
| History and recovery | [app/history](src/app/history/mod.rs): loading, turn operations, terminal saves, deferred navigation |
| Accounts and settings | [app/account](src/app/account/mod.rs), [app/settings_window](src/app/settings_window/mod.rs): login, model discovery, separate Settings window |
| Saved searches | [Finder](src/app/finder/saved.rs) reads the private query library off the UI thread and reruns a selected query against current history |
| Project navigation | [Switcher](src/app/finder/projects.rs), [project selection](src/app/projects/mod.rs) and [sidebar](src/components/sidebar/projects/mod.rs) for folder preferences, drafts and scoped history |
| Git | [Checkout dialog](src/app/worktrees/mod.rs), [branch review](src/components/agent_workbench/changes/branches.rs) and [file filters](src/components/agent_workbench/changes/filters.rs) |
| Sidebar and landing | [components/sidebar](src/components/sidebar/mod.rs), [workspace.rs](src/components/workspace.rs): navigation, projects, account controls, start screen |
| Prompt navigation | [Conversation markers](src/components/conversation/navigation.rs) use one Tab stop and existing message IDs. They stay at the trailing edge of the pane. [Heading jumps](src/components/conversation/outline.rs) belong to the reply menu. |
| Composer | [components/prompt_input](src/components/prompt_input/mod.rs): one draft per conversation, optional project, images, commands, model and effort, [error toasts](src/app/feedback.rs) |
| Conversation | [components/conversation](src/components/conversation/mod.rs): paged rendering, streaming, unified Thinking timeline, approvals and failures |
| Project contents | [File search](src/app/finder/code.rs), [commit inspection](src/app/commits/mod.rs) and [named file bookmarks](src/components/agent_workbench/landmarks/mod.rs) |
| Workbench | [components/agent_workbench](src/components/agent_workbench/mod.rs): project tree, file tabs, read-only code/diff review |
| Rich content | [markdown.rs](src/components/markdown.rs), [inline_code.rs](src/components/inline_code.rs), [math](src/components/math/mod.rs): text and RaTeX rendering |
| Appearance/errors | [settings.rs](src/settings.rs), [theme.rs](src/theme.rs), [error.rs](src/error.rs): globals, theme mapping and safe error copy |

## State and interaction rules

- Keep the sidebar full height and place the titlebar only inside the main
  panel. It must never extend over the sidebar. The code workbench is split
  beside the conversation at sufficient width and takes the content area in
  narrow layouts.
- Keep GPUI `Task` handles with their owning view. Replaceable loads use
  generation checks so stale responses cannot overwrite a new conversation,
  project, or reopened tab. Do blocking work through injected async workflows.
- The composer acknowledges a send before the background task prepares
  the turn. Keep project selection and repeated sends disabled during
  preparation. Preserve the draft on failure and keep edits made while
  waiting. See the [delayed send test](test/app/workspace_review/submission.rs).
- Setup, Settings and the sidebar use the same [account state](src/app/account/state.rs).
  Dispatch only the currently offered action. A pending disconnect clears
  the model list immediately. A failed delete offers a retry and warns that
  the saved entry could restore on restart.
- Conversation rendering retains at most 150 messages. Provider context comes
  from storage and must not be assembled from that visible slice. Terminal
  saves happen separately from streaming text updates. Failed saves keep the
  response in memory and block sends in that thread until recovery. The sidebar
  marks unresolved saves and file reviews even after navigating elsewhere.
  A normal window close waits for both.
- The activity header uses an animated nine-pixel grid and a tenths-of-a-second
  elapsed timer. The animation follows GPUI's reduced-motion preference.
- The expandable activity rail has Steps, Reasoning, Search, and Tools views.
  Steps follow recorded execution order; Reasoning shows provider summaries;
  Search shows project queries and file matches; Tools shows file and command
  targets, completed patch counts, and expandable input/output. These views use
  observed events, without synthesizing steps or exposing private reasoning.
- Activity opens while work is active and collapses when the final answer starts,
  unless the user explicitly overrides it. Tab choices and detail disclosures
  survive live updates. Approval controls remain outside the rail and stay
  accessible while completed activity is collapsed.
- Quiet hides successful activity when the reply has text and no
  unresolved decisions. Expanded opens completed timelines. Keep
  the user's choice local to the conversation view.
- A [split](src/app/tabs/split.rs) references two existing tabs. The
  active tab owns input and review actions. The other pane follows its
  transcript or previews its draft. [Tab search](src/app/finder/open_tabs.rs)
  stays local to the window. Revalidate matching idle tabs before closing.
- [Side chats](src/app/temporary/side.rs) use a previewed passage and
  the temporary provider flow. Check the originating tab and conversation
  before appending a reply to the draft.
- Attaching, changing or detaching a project keeps the conversation and draft.
  Files and Changes follow the selected folder. Project access is saved on
  the next turn. Retry and Regenerate require matching saved and visible access.
- Each open conversation has its own transcript, composer and optional
  workbench. Use the composer entity to identify a tab before and after its
  first send. New chat focuses an existing blank composer even if the user
  selected a model. Loading saved history requires a pristine composer.
  Reuse open conversations by ID. A message search can load
  another page in the same tab without replacing its composer.
- The window owns streams and saves. Route each response, file change and
  review to its originating conversation. Closing a tab leaves its run in
  progress. Selecting an open tab cancels pending page loads and restores
  the sidebar selection, project, current settings and account state.
- Keep [closed drafts](src/components/prompt_input/state/drafts.rs) in memory
  until reopened, deleted with their saved conversation or the window closes.
  Restore text, image paths, commands, folder and generation choices. Cancel
  outstanding pickers and model retry targets on a switch.
- **Reuse prompt in new tab** opens a text-only draft. Delegate to normal
  tab navigation so a pending turn can finish preparation first. Keep the source page and
  draft intact. Never submit on insertion.
- [Task confirmation](src/app/prompts/tasks.rs) compares the saved template
  and current model and project against the preview before submitting in a
  new tab. The inbox and normal stop action track the resulting run.
- Read and write prompt templates on background workers. Keep preview
  values in the dialog and apply changes to the library only after a
  successful save. Before insertion, recheck the tab, conversation, draft,
  selection and write availability. Use one undoable edit and treat a
  leading slash as literal text. A new tab follows the reuse path.
- Capture the target conversation when opening export. Read its complete
  saved transcript once on a background worker. Use that snapshot for
  selection and preview. Copy or write the exact reviewed source.
  Check for pending replies on that thread, skip clipboard writes if focus
  has moved to another app and restore focus when the dialog closes.
- Keep project review actions inline with their response, including after
  Stop or a failed review check. Serialize review actions and prevent another
  send or a project change in that thread until the review is resolved.
  On startup, show recovered reviews on the original response. Open the
  matching history page from the sidebar and load each verified diff on
  demand. Clear staged previews after Apply or Discard.
- Keep the editor above the composer controls, including on the first
  keystroke. Below 560 px of composer width, put the library in the add
  menu and use an icon for project attachment. Suggestions populate and
  focus an empty draft without sending or replacing existing text.
- Opening a file creates or focuses its tab. Each tab retains file and diff
  state; a new change for that path can update its preview. Closing the active
  tab selects a neighbor. Pause repository polling in hidden workbenches.
  Changing the project or closing its conversation releases the file views.
  [Quick Open](src/app/finder/files.rs) searches relative paths in memory
  and hands off a zero-based cursor position. Deferred loads must never
  take focus from another editor or dialog. Reopening a closed file uses
  a fresh read and restores its position within the updated document.
- The active tab owns the sidebar Git summary. Recheck on tab or window
  activation and poll while Changes is visible. Keep branch comparison
  separate from staged and unstaged changes. Check the project and compared
  revisions before showing a late diff. A path or status filter must never
  stage, unstage or change a file.
- Editors are read-only. Agent changes use unified diffs with hunk
  navigation. File mode can
  show proposed content while reviewing an uncommitted agent change. Diff
  snapshots and tabs are not restored from history after a session reset.

## Keyboard and appearance

| Action | Shortcut |
| --- | --- |
| Action palette | F1 |
| Switch projects | Ctrl+Shift+O or Cmd+Shift+O on macOS |
| Search project contents | Ctrl+Shift+F or Cmd+Shift+F on macOS |
| Navigate file positions | Alt+Left / Alt+Right or Cmd+[ / Cmd+] on macOS |
| Search the selected project’s chats | Alt+Enter or Option+Enter in the project switcher |
| Temporary chat | Ctrl+Shift+M or Cmd+Shift+M on macOS |
| Send a temporary message | Ctrl+Enter or Cmd+Enter on macOS |
| Conversation finder | Ctrl+K; Cmd+K on macOS |
| Message bookmarks | Ctrl+Shift+B or Cmd+Shift+B on macOS |
| Move open tab in its group | Ctrl+Shift+Page Up / Page Down or Cmd+Shift+Page Up / Page Down on macOS |
| Find in this chat | Ctrl+F or Cmd+F on macOS |
| Next / previous matching message | Enter / Shift+Enter in Find |
| New conversation tab | Ctrl+T or Cmd+T on macOS |
| Next / previous tab | Ctrl+Tab / Ctrl+Shift+Tab |
| Close tab | Ctrl+W or Cmd+W on macOS |
| Reopen closed conversation tab | Ctrl+Shift+T or Cmd+Shift+T on macOS |
| Export saved conversation | Ctrl+Shift+S or Cmd+Shift+S on macOS |
| Prompt library | Ctrl+Shift+P or Cmd+Shift+P on macOS |
| Review inbox | Ctrl+Shift+I or Cmd+Shift+I on macOS |
| Working notes | Ctrl+Shift+N or Cmd+Shift+N on macOS |
| Reuse the selected note from search | Ctrl+Enter or Cmd+Enter on macOS |
| Save a note revision | Ctrl+Enter or Cmd+Enter on macOS |
| Save a template or insert its preview | Ctrl+Enter or Cmd+Enter on macOS |
| Switch file/diff mode | Ctrl+Shift+D; Cmd+Shift+D on macOS |
| Next / previous diff hunk | F7 / Shift+F7 |

When the workbench has focus, next, previous and close target its file tabs.
Elsewhere they target conversations. Diff actions need an active diff.

Light/dark surface and syntax colors live in
[themes/magenta.json](../../themes/magenta.json). Use theme tokens and semantic
status colors. Settings choose installed UI/mono font families and sizes; they
do not download fonts, and explicit component sizes remain part of typography.
Zig code fences and `.zig` workbench files use the bundled Tree-sitter Zig grammar.
Math has separate style and size settings. See the
[root settings reference](../../README.md#local-data-and-settings).

Choose a semantic surface in [visual.rs](src/components/visual.rs).
Use `FloatingSurface` for dialogs and menus and `Elevation` for smaller
controls. Keep the native focus handle and reserve the border width before
focus changes. The desktop asset source supplies the small brand mark.
[Motion helpers](src/components/motion.rs) use the GPUI clock and the
effective reduced-motion preference. Apply transitions to paint while the
layout and focus tree follow the interaction immediately. See the
[desktop design guide](../../docs/desktop-design.md#surfaces-and-light) for
the palette, type scale and interaction timings.

## Workflow tests

The [Session board tests](test/app/tabs/sessions.rs) exercise recipient
eligibility and pending work. The [activity tests](test/app/history_activity.rs)
cover source navigation and draft identity. Run the optional
`export_history_tool_previews` and `export_file_and_chart_previews` tests
for native renders with synthetic data. See [Git review](../../docs/git-review.md)
and [project previews](../../docs/file-previews.md) for the user flows.

## Interface previews

Render the real views with isolated in-memory fixtures, native text shaping
and GPUI's offscreen GPU renderer. Run all suites in sequence or
choose a single suite by name.

```bash
cargo test --locked -p magenta-ui previews -- --ignored --nocapture --test-threads=1
cargo test --locked -p magenta-ui export_reading_previews -- --ignored --nocapture
```

The opt-in exporter writes light and dark start screens with and without a
project (`*-new-project.png` and `*-new-chat.png`), conversations, temporary
chats (`*-temporary.png`), comparisons
of two effort levels (`*-compare-efforts.png`), compact setup and a split
workbench to `target/design-preview/`.
The activity exporter adds loading and all four detail views in dark, light,
and compact layouts. Its visual reference is [Beautiful UI](https://www.beautifului.dev/).
Search adds the action palette down to a 344 × 456 window. Panels cover
the prompt library, working notes, a mixed review inbox and an empty inbox.
Use `export_typography_previews` for a structured reply with a quote, table,
equation, list and code, then a multiline draft beside it in both themes.
The exporter settles one-shot transitions using 250 ms of virtual time
before capture. Export into separate `MAGENTA_PREVIEW_DIR` directories for
before and after comparisons. Project room fixtures require local loopback.
Use `export_reading_previews` for message menus, code, question navigation,
tabs, Find and transcript export. Run `export_quote_previews` to compare the
same passage in a side chat, a draft, the Markdown editor and a saved
message. Run `export_comparison_previews` for blind and revealed comparisons,
`export_note_previews` for Markdown, revisions and quoting,
`export_sharing_previews` for selection and exact export review, and
`export_history_previews` for combined filters and saved searches.
Use `export_project_previews` for the sidebar, switcher and scoped history,
`export_worktree_previews` for discovery, branch entry and confirmation,
and `export_branch_previews` for local changes and committed diffs.
Run `export_project_spaces_previews` for hidden and focused folders,
`export_project_send_previews` for the composer during project setup,
`export_code_search_previews` for filtered results, `export_commit_previews`
for project and file history, and `export_location_previews` for pinned
files, navigation and the bookmark panel. Run
`export_project_workbench_previews` to exercise an in-memory Hono checkout
from the empty editor through a line selection, five tabs, a hidden
explorer and expanded code. The narrow split and compact examples enable
word wrap. The fixture uses reduced motion for stable tab indicators.
Use `export_project_task_previews` for the project task list, role selection,
a new brief and compact review feedback. Run `export_kanban_previews` for
[the same tasks in Board](../../docs/project-kanban.md), including the
decision view and collapsible groups at 420 and 360 pixels in both themes.

The other suites are `export_design_previews`,
`export_activity_previews`, `export_search_previews`, `export_panel_previews`,
`export_appearance_previews`, `export_picker_previews` and
`export_workbench_previews`.
See the [design review](../../docs/desktop-design.md) for the expected behavior.

Set `MAGENTA_PREVIEW_DIR` to choose another output directory. It uses example
account data and requires a working Metal or Vulkan renderer. It does not use
the user's database, keyring, network account, or project files. Native window
decorations and desktop focus behavior still need a real-window review.

## Verify

From the repository root:

```bash
cargo test --locked -p magenta-ui --all-features
cargo doc --locked -p magenta-ui --all-features --no-deps
```

Tests use GPUI Kit's `test-support` feature and cover lifecycle, navigation,
composer validation, [prompt reuse](test/app/reuse_prompt.rs),
[template management](test/app/prompts.rs), [insertion and undo](test/components/prompt_input/library.rs),
[transcript export](test/app/export.rs), workbench state and recovery.
Layout, focus, contrast, system fonts and real windows also need the manual
checks in the
[development guide](../../docs/development.md). Error changes must follow the
[error-handling guide](../../docs/error-handling.md).

## Desktop workspace previews

The native [scene fixtures](test/app/design_preview/direction.rs) run in
the main GPUI window with isolated ports. Use a fresh directory and run
`cargo test --locked -p magenta-ui export_direction_b -- --ignored --nocapture --test-threads=1`
from the repository root with `MAGENTA_PREVIEW_DIR` set. See the
[desktop guide](../../docs/desktop-design.md) for view ownership, shortcut
behavior and comparison sizes. The workspace fixtures use the production
project tree, conversation, code viewer, review and board. Inspect both
the contextual view and the explicit expanded view. Use
`export_note_previews` and `export_coding_agent_previews` to check the
other contextual tools with isolated data.
