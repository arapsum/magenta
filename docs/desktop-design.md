# Magenta desktop design

## Workspace layout

One 52 px native title bar spans the workspace at desktop sizes. The
Magenta mark, sidebar toggle, provider tabs, activity and temporary chat
live there. Keep a drag region between the tabs and the window actions.
The platform owns the button layout and decoration mode. Fullscreen and
server-decorated windows keep application actions without duplicate buttons.

With the project tree open, the 296 px navigation column also holds the
less frequent routes in its footer. A disclosure changes which chats are
visible. Only an explicit project choice changes the draft destination.
When the tree gives way to the 54 px rail, a compact project picker and
the known branch can use space in the bar. In a single pane the tab list
keeps navigation and window actions accessible. Check the transitions at
720, 920 and 1300 px in both directions. Measure the space inside the
client frame. A floating Linux window can lose 20 px on each side to
its shadow. In the narrowest windows keep the active tab, its menu and
the drag region. Move New tab, Split conversations and Close tab into
the menu first. A short stack keeps both pane headers and the focused
composer. F6 switches sides without transferring draft ownership.
The compact menu uses the same Split conversations or Exit split view
command as the wide header. Dragging the title bar keeps the insertion
point in the focused field.

Use the three-column board mark for project tasks and the layers mark
for sessions. Combine a background run’s status, project, provider and
conversation title in its tooltip and accessible name. Use the provider
saved on the reply, even if the selected account has since changed.
When two folders share a name, keep the shortest distinguishing suffix
in activity, the inbox and task-plan rows. Focus and preview the same
request on entry. Leave 4 px inside the scrolling list for the ring.
When the inbox changes layout at 1150 px, keep focus on the same
message or project and task. Include pending plans in the attention
count and give them the same navigation cue as permission requests.
For recovered work, the saved reply supplies the model label and
icon in the inbox, session monitor and expanded review.

### Reading, review and action ownership

- A new conversation has an 836 px composer at full size. Follow-ups and
  messages share a 753 px measure. Fit the question to its contents on
  the right and group reply metadata, Markdown and code on the left.
  Centre the column inside its chat pane, including beside project tools.
  Show the originating model when known. Keep Markdown headings available
  through **More reply actions → Jump to heading**. A fixed strip of short
  marks in the outer gutter reveals one target per loaded prompt on scroll,
  pointer hover or keyboard focus. Preview with Up and Down, jump with
  Enter, leave with Escape. Keyboard focus owns the preview while tabbed
  into the strip. A click changes the target. Jumping dismisses a pending
  Find result and keeps the draft. Alt+PageUp and Alt+PageDown continue
  across history pages. An ordinary fence needs no line annotation.
  Attach an explicit annotation to the corresponding line and name it
  for assistive technologies. A scrollable block announces the note on
  focus. Start the connector beyond the last column and omit the line
  while its endpoint is outside the viewport. Keep the scroll track
  anchored to the viewport. Reserve the keyboard focus edge so moving
  through code with Tab leaves the following paragraph in place.
  Check the scrollbar thumb against each surface at 3 to 1 or higher.
- Files, Changes, Kanban and Notes share one contextual tool strip on the
  right. At 1600 × 900 the default workspace leaves about 540 px for
  conversation and 764 px for source. Expanding a proposed change moves
  code to the left and keeps a 452 px chat on the right. Back to chat
  returns to the contextual view. The two dividers remember separate
  widths. A single pane takes over below the split threshold.
- Kanban opens beside the existing draft. Expand explicitly to inspect
  all four stages. The selected task, its saved revision and the running
  reviewer may have different owners. Keep the running task number
  separate from the decision. Review plan, the full plan and the card
  read the same saved state. The shortcut in chat checks the tab, folder,
  selected task and revision again when activated. A task number in
  model prose alone cannot establish that relationship. Approval never
  starts a build.
- The workspace proposal belongs to a specific response and project. Show
  the file count for the full verified proposal. The highlighted hunk is
  one part of that scope. Keep the original patch available for copying
  and navigation. Applying updates working files. A retry after the write
  records the decision without applying it a second time.
- Keep command approval independent of workspace review. Show only the
  access details reported by the runtime. The desktop keeps built-in
  command execution disabled. Render a paused command in tests through the
  isolated approval request fixture.
- Show test counts only for a matching, trusted report on the proposal.
  Free text and arbitrary command JSON cannot establish a pass. Without
  evidence leave the test state unavailable. Use actual queue counts.
  An unrun plan example describes expected responses. A pending
  review remains attached to its original task version while the user
  inspects another revision.
- In the model picker, choose a model and effort, then confirm with the
  button or Ctrl+Enter. Escape and Cancel preserve the draft and active
  choice. Measure the composer and controls before opening the picker.
  Keep the text caret clear when the panel fits above it.
  In Temporary chat, Enter adds a line and Ctrl+Enter sends.
  The ghost and retention disclosure remain separate from saved history.
- In Working notes, keep the revision and its source together. Edit and
  Preview read one draft. Only saved content is eligible for quoting.
  A long quote can scroll inside the composer with Page Up and Page Down.
- A terminal-backed agent can switch views with Alt+G on Linux. The
  input indicator follows actual focus. Ctrl+Tab leaves terminal input
  for controls. Wide views keep the switch beside connection status, and
  compact ones keep it on a separate line. Both use the same process.
- Appearance stages local changes and previews them together. Save changes
  merges edited fields into the current preferences. Revert abandons the
  local edits. Provider changes and setup acknowledgements have separate
  save lifetimes. Old typography settings keep their explicit values.

### Materials

Keep prose against a quiet canvas. Use cool blue navigation and light
paper in the light theme, with deeper graphite and slate in dark mode.
Use a muted rose tint for user turns. Keep code on an opaque background.
Separate navigation and the conversation dock with a luminance step and
a single edge. The raised reading composer, inset review composer and
prominent decision panel serve different roles. Use short contact shadows
under raised controls and a softer shadow under dialogs. Highlight selected
rows with a small accent marker and a tint. Keep the keyboard ring visible
independently. Evidence connections use live bounds during prepaint and
paint without adding another hit target.

## References and decisions

The studies below informed the choices of typography, separation
between panes and the position of actions in the desktop workspace.

| Reference | Decision for Magenta |
| --- | --- |
| [MonoCode](https://www.usemono.dev/) and [Ghostex window tour](https://ghostex.dev/docs/basics/the-window) | Keep project navigation narrow. Give the active project an icon in its tab and leave more horizontal room for conversation and code together. |
| [T3 Code](https://t3.codes/) and its [welcome page](https://t3.codes/docs/welcome-page) | Give the editor its own row. Keep the provider, model and effort together at the point of sending. |
| [Linear’s design refresh](https://linear.app/now/behind-the-latest-design-refresh) | Align the two headers. Keep workspace actions in predictable positions and use a neutral selection fill with one accent cue. |
| [Minimal Agent Desktop UI on Dribbble](https://dribbble.com/shots/27160331-Minimal-Agent-Desktop-UI) and [Promptly on Behance](https://www.behance.net/gallery/227751367/Promptly-AI-Powered-Chatbot-UI-Design-%28Dark-Mode%29) | Give the first draft the most space on the start screen. Use small suggestions and carry the same hierarchy through both themes. |
| [NeuroNest on Behance](https://www.behance.net/gallery/230621009/NeuroNest-Startup-LLM-AI-SaaS-Tool-Dashboard-Design) | Float temporary conversations on the right when there is room to see the original workspace. Keep the provider and retention notice visible. |
| [Pinterest’s guide to chat themes](https://guide.pinterest.com/design/messenger-theme-ai-ideas/) | Check everyday messages, code, controls and longer replies together. Reserve saturated color for identity, focus and meaningful states. |

### Developer workspace references

| Study | Decision for Magenta |
| --- | --- |
| [Zeron](https://zeron.sh/) and the [Ghostex window tour](https://ghostex.dev/docs/basics/the-window) | Keep the writing area conspicuous against the quieter transcript. Use a raised composer with a stable row of tools. |
| [MonoCode](https://github.com/hardbeat920/monocode), [Orca](https://github.com/stablyai/orca) and [Herdr](https://herdr.dev/) | Separate the tree, editor and active tab with tone. Keep path, status and close controls on compact lines. |
| [Reviu](https://reviu.dev/) and [Condr](https://github.com/condrdev/condr) | Keep review actions close to their file. Use aligned gutter marks to help the eye find the next edit. |
| [Wake](https://github.com/iAmCorey/Wake), [Zoes](https://zoes.dev/) and [Vibex](https://github.com/vibex-ai/vibex) | Keep context visible during a decision. Separate current activity from supporting details and keep shortcuts near the action. |

### Surfaces and light

Use [the bundled theme](../themes/magenta.json) for color and
[the shared surface helpers](../crates/ui/src/components/visual.rs) for
depth. A recessed well sits inside its parent, so contrast against that
parent matters more than its position in a global scale.

| Role | Dark | Light | Where to use it |
| --- | --- | --- | --- |
| Base | `#101218` | `#F6F7FF` | Reading column and start screen |
| Editor | `#121419` | `#FDFEFF` | File contents and fenced code |
| Recessed | `#16191F` | `#F8FAFF` | Segmented tracks and embedded input wells |
| Title bar | `#161820` | `#F1F3FF` | Window controls and status strips |
| Navigation | `#1C1F28` | `#EAF0FF` | Sidebar and project explorer |
| Raised | `#23262F` | `#F2F4F9` | Toolbars, panel headers and code headers |
| Composer | `#282B35` | `#FFFFFF` | Draft and project tools |
| Floating | `#2B2E38` | `#FFFFFF` | Dialogs, search and menus |
| Active tab | `#343844` | `#FFFFFF` | Current chat and selected project file |

Light comes from above. Controls have a one-pixel upper edge and a short
contact shadow. The composer adds a soft downward shadow and a small tonal
change across the writing area. Floating panels use a wider shadow and an
input-colored outline. In light mode the paper surfaces share white, so
the surrounding tones, borders and shadows carry more of the distinction.

Use 7 px corners on compact controls, 10 px on menus, 12 px on the
composer and 14 px on dialogs. Inset the colored header and footer corners
by the one-pixel frame. GPUI clips child backgrounds to a rectangle.
The project panel owns the Files, Changes, Kanban and Notes tabs.
Only a standalone explorer needs a second Files and Changes switch.
Keep file tabs on the editor’s own strip. In Project Tasks the list
shares the navigation surface, the decision stays at the bottom and
the brief sits in a recessed field. Keep task details inside the panel
so the draft stays visible where space permits. Use a single backdrop
for modal work, about 50% in dark mode and 22% in light mode.
A wide temporary chat uses 65% of that dimming.

### Type, selection and feedback

- Prefer Geist for the greeting, Inter for controls and JetBrains Mono for code. Respect user choices and installed fallbacks.
  Assistant text uses the interface size plus one pixel and a rounded
  line height of 1.56 times that size. User text keeps the interface size
  with 1.53 leading. Code uses the configured monospace size and 1.55
  leading. Headings scale from the reading size.
- Inline code uses monospace and accent ink. Keep its background clear
  so two examples on consecutive lines remain separate. Fill the matching
  characters in search results even inside the selected row. Use full
  secondary contrast for small timestamps. When restoring a long query,
  show the end of the text beside the caret.
- A Markdown fence closes only on the same marker with at least as many
  characters. Copy keeps literal math examples intact. Live updates look
  for formulas in changed and appended replies. At capacity the renderer
  drops obsolete keys before considering new ones. If 128 live formulas
  occupy the cache, additional expressions retain their TeX source.
- Use 13 px labels, 11–12 px metadata, 15 px toolbar glyphs and 6 px
  between related controls. Reserve stronger weight for the active path,
  headings and section labels.
- Hover is temporary. Selection uses a muted tint and a two-pixel edge.
  Keyboard focus uses a separate ring. Keep focus visible even when the
  selected file and the tree cursor differ. Keep native close buttons,
  overflow menus, keyboard cycling and drag regions intact.
- Check the outer focus ring against the surface behind it. GPUI Kit
  paints this band at half opacity. The dark theme uses `#FFB1D7` and
  the light theme uses `#5A0033` so even a borderless control retains
  3:1 contrast on the shared surfaces. Keep the three-pixel band clear
  of clipping. The stronger focus colors are reserved for interaction.
- Active conversation and file tabs share the same top light and
  contact shadow. File tabs also carry a two-pixel magenta underline.
  Give compact file tabs equal space, reserve room for the tab menu
  and keep the full path in the close button label and tooltip.
  Restore natural label widths when space allows.
- In source files a slim magenta gutter mark shows the lines Attach
  will include. The active-line tint follows the caret. A selection
  ending at the start of the next line excludes that line. Keep the
  gutter width stable and the read-only lock visible in narrow panes.
- A selection in Search chats keeps its left marker when the search
  field owns keyboard focus. Keep the mark inside the ten-pixel label
  inset. An unchecked switch uses a neutral track with at least 3:1
  contrast against both the reading and floating surfaces.
- Magenta identifies the active control, live agent, send action and
  focus. Use green and red for Git additions and deletions, alongside
  the original signs. One gutter bar covers each run of changes inside
  a hunk. The document keeps its original text and byte offsets.
- Keep transient errors out of the draft. Show a single native toast
  in the upper right, 12 px below the title bar. Its 320 px width leaves
  room for margins at a window width of 360 px. Preserve the reading
  position, composer height, keyboard focus and distance from Send to
  the edge. Combine a draft warning and a connection failure so both
  recovery steps are visible. If image validation finishes after the
  selection changes, report the failed attempt once. Keep the revised
  draft free of the previous selection’s warning. Retire that notice
  when the next send begins or the user switches to another draft.
  If navigation was already queued, show the unseen notice once on
  returning to the original draft. Reusing an empty tab for a different
  conversation must clear its earlier notice.
- Use the standard five-second GPUI Kit timeout. Keep account recovery
  available through the sidebar or setup. Hover pauses the timer. Close
  dismisses the notice without taking focus. Pressing Enter on a blocked
  draft recalls the explanation. Keep failed replies, unsaved changes
  and decisions with their content until the user can act on them.
- Use the [motion helpers](../crates/ui/src/components/motion.rs) for
  short ease-out transitions. The pressed shadow takes 80 ms, tab hover
  120 ms, menus 140 ms, composer focus 150 ms, code copy feedback 160 ms,
  tab selection 165 ms, disclosures 170 ms, dialogs 195 ms and sidebar
  appearance 210 ms. Keep the final geometry and hit targets throughout.
  Close a dialog and restore focus immediately while its backdrop fades.
  Sidebar collapse also frees the space immediately.
- Respect both **Settings → Appearance → Reduce motion** and the system
  preference. Transitions settle immediately and the active grid stays
  still. The progress timer can still update. Idle controls request no
  further animation frames.

### Settings and local sessions

- Use the same active provider label in Settings and Configuration.
  Mark a new choice as saved for restart only after the write succeeds.
  If a provider change fails, name the choice and ask for explicit
  reselection. Keep the action for unsaved local preferences separate.
  A successful setup save can also commit those preferences. Keep
  **Retry save** available while someone copies diagnostics or sees
  a separate file error. Include the settings file and its commands
  in search.
- Keep **Chat** and **Terminal** on one recessed track above the running
  terminal. The selected segment uses the active tab color, darker text
  in light mode and the short control shadow. Switching with Alt+G or
  Option+G preserves the process and its draft. Native agent sessions
  keep their transcript and composer.
- Show the executable, arguments, folder and trust guidance before a
  launch. Keep a prepared first message editable and wait for Send.
  If a connection ends with unsent text, focus **Copy draft**.
  Closing the session must offer a choice to keep or discard that
  draft. Preserve an existing launch draft until the user explicitly
  replaces it during a handoff.
- In a short window, scroll the decision details independently of
  the answer, validation and actions. Page Up and Page Down overlap
  by a line. Ignore callbacks from another session or an earlier
  question. Check the proposed action against the current turn before
  presenting an approval that refers to an item by ID.
- A covered session can still receive an approval or unread reply.
  Keep the status available from the workspace and return to the
  decision with F8. For similar project names preserve the end of
  the folder label, with the full path in the accessible name.
  When two sessions share a profile name and folder label, include
  the session number in both the visible and accessible labels.

## Ten desktop improvements

These ten changes are implemented. The ranking reflects how often people
use each part of the app and how many steps the change can save. The first
five cover starting, continuing and reading conversations. The next five
cover finding things and making decisions.

| Rank | Change | What to check in Magenta | Reference |
| --- | --- | --- | --- |
| 1 | Resume a recent chat from the start screen | Show up to three real titles on roomy windows. Respect the attached project, exclude archived chats and keep message bodies private. Hide the shortcuts while drafting. | [Craft navigation](https://www.craft.do/blog/craft-update-3-1-6) and [Notion's recent threads](https://www.notion.com/help/navigate-with-the-sidebar) |
| 2 | Refresh the starter suggestions | Use distinct icon colors for the three suggestions. Let people cycle through another set for chat or project work, preview a prompt and fill the draft without sending. | [Warp's palette](https://docs.warp.dev/terminal/command-palette/) and [AI Productivity Assistant on Dribbble](https://dribbble.com/shots/25742603-AI-Productivity-Assistant-UI) |
| 3 | Make long sidebar histories easier to scan | Collapse time groups independently. Keep an indication of hidden activity and leave search independent of the disclosure state. | [Slack sidebar options](https://slack.com/intl/en-gb/help/articles/212596808-Adjust-your-sidebar-preferences) and [Bear's sidebar](https://bear.app/faq/about-the-sidebar-in-bear/) |
| 4 | Connect project controls to the draft | Keep the folder and detach action together. Align Files, Changes and instructions in a distinct part of the composer that still fits narrow panes. | [Codex project workspace](https://openai.com/index/introducing-the-codex-app/) and [Linear's interface refresh](https://linear.app/changelog/2026-03-12-ui-refresh) |
| 5 | Identify the model behind each reply | Put saved model and effort beside the author. Keep the full details accessible and avoid guessing from the current picker. | [Raycast list accessories](https://developers.raycast.com/api-reference/user-interface/list) |
| 6 | Give search and commands a shared layout | Make scopes fit compact windows, use recognizable action icons, show keyboard hints where they apply and explain empty results. | [Warp Command Palette](https://docs.warp.dev/terminal/command-palette/) and [Raycast lists](https://developers.raycast.com/api-reference/user-interface/list) |
| 7 | Preview prompt requirements in the library | Distinguish ready-to-use prompts from templates with fields. Count repeated variables once and keep the actual insertion preview. | [Raycast dynamic placeholders](https://manual.raycast.com/quicklinks) and [Warp workflow arguments](https://docs.warp.dev/knowledge-and-collaboration/warp-drive/workflows/) |
| 8 | Make working notes recognizable at a glance | Pair each title with a short excerpt and revision information. Distinguish a new library from an unsuccessful search. | [Notes on Mac](https://support.apple.com/guide/notes/view-your-notes-apd8b73d28be/mac) |
| 9 | Prioritize the review inbox | Separate items that need a decision from ongoing work. Use icons with state labels and distinguish an empty inbox from failed discovery. | [Linear Inbox](https://linear.app/docs/inbox) |
| 10 | Clarify first launch | Separate chat readiness from optional project tools. Remove the repeated welcome and keep setup actions visible at laptop sizes. | [Apple onboarding guidance](https://developer.apple.com/design/human-interface-guidelines/onboarding) |

## Twelve more desktop improvements

All twelve changes are implemented. The ranking puts frequent reading and
navigation tasks first. The [native previews](#native-previews) show these
changes with sample data in the desktop app.

| Rank | Improvement | How to check it |
| --- | --- | --- |
| 1 | Simplify message controls | Keep common actions and saved state visible. Put less frequent actions in the **…** menu. Check it in a narrow split. |
| 2 | Jump directly to a question | List short previews of the user’s questions on the current page. Jump to one without typing a search or changing the draft. |
| 3 | Fold long code blocks | Show line counts and let readers fold an individual long block. Copy must still return the full code. |
| 4 | Make crowded tab strips legible | Show the saved model’s logo, mark unsent drafts and count hidden tabs. Keep running and unread indicators clear. |
| 5 | Search the composer’s model picker | Filter long catalogs by display name or identifier. Preserve the current choice until a model is selected. |
| 6 | Explain the selected model | Show the description, context window and maximum output. Keep effort choices usable in narrow windows. |
| 7 | Orient readers within in-chat Find | Identify the author and position of a match. Check keyboard hints, progress and empty results in a narrow window. |
| 8 | Preview theme choices | Make System, Light and Dark visually distinct and selectable from Appearance settings. |
| 9 | Preview typography | Show a live example of interface and code typography next to the font controls. |
| 10 | Distinguish file types | Carry recognizable, restrained file icons from the explorer into open file tabs. |
| 11 | Give the empty workbench a purpose | Offer a direct way to open a file and a path back to recently closed files when available. |
| 12 | Clarify transcript export | Explain Markdown and JSON at the point of selection. Keep the destination, sensitive content warning and actions clear in small windows. |

## Native previews

The native fixtures exercise production GPUI views and isolated ports.
Use a separate directory for each run. The workspace suites cover
3200 × 1800 captures, contextual tools, multiple tabs, board variants,
prompt navigation and two 452 px chat windows. The search fixture compiles and
runs the proposed Rust function over twelve isolated paths. The paused
command fixture executes no command. Use the note and coding agent
exports for the editor and terminal journeys. The larger suite includes
startup, recovery, alternate sizes and crowded layouts.

The workspace captures include the same proposal in light and dark mode.
The terminal preview uses a local echo peer. Its output shows what the
PTY received. Ctrl+Tab moves focus from terminal input to its controls.

```sh
export MAGENTA_PREVIEW_DIR="$(mktemp -d)"
cargo test --locked -p magenta-ui export_direction_b -- --ignored --nocapture --test-threads=1
```

Compare the raw PNGs at their native resolution. Preview tests exercise
isolated actions and state. Check window controls, scaling and keyboard
focus separately in a disposable Linux desktop session.


These screenshots use in-memory examples and the same GPUI views as the
desktop build. The [preview instructions](../crates/ui/README.md#interface-previews)
cover both themes and compact layouts.

| Area | Screens |
| --- | --- |
| Starting a chat | [Setup](../assets/magenta-setup.png) · [Dark](../assets/magenta-start-dark.png) · [Light](../assets/magenta-start-light.png) · [Project attached](../assets/magenta-start-project.png) |
| Projects | [Pinned and grouped folders](../assets/magenta-projects.png) · [Project switcher](../assets/magenta-project-switcher.png) · [Scoped chat history](../assets/magenta-project-history.png) |
| Git projects | [Linked worktrees](../assets/magenta-worktrees.png) · [Compact creation review](../assets/magenta-worktree-review.png) · [Committed branch diff](../assets/magenta-branch-review.png) |
| [Working in a project](desktop-projects-two.md) | [Focused group](../assets/magenta-focused-projects.png) · [Code search](../assets/magenta-project-search.png) · [File history](../assets/magenta-file-history.png) · [Line bookmarks](../assets/magenta-file-bookmarks.png) |
| [Project previews](file-previews.md) | [Markdown](../assets/magenta-markdown-preview.png) · [CSV viewer](../assets/magenta-data-viewer.png) · [Answer chart](../assets/magenta-answer-chart.png) |
| [Managing sessions](session-board.md) | [Session board](../assets/magenta-session-board.png) · [Chat reference](../assets/magenta-chat-reference.png) |
| [Activity history](activity-history.md) | [Usage insights](../assets/magenta-activity-insights.png) · [Compact tool history](../assets/magenta-tool-history.png) |
| Reading and working | [Conversation](../assets/magenta-conversation.png) · [Activity](../assets/magenta-activity.png) · [Workbench](../assets/magenta-code-workbench.png) |
| Reading and drafting | [Table, math and code](../assets/magenta-typography.png) · [Multiline draft beside a reply](../assets/magenta-split-draft.png) |
| Moving between chats | [Model logos](../assets/magenta-tabs.png) · [Draft and overflow](../assets/magenta-compact-tabs.png) · [Question list](../assets/magenta-questions.png) |
| Reviewing replies | [Reply menu and code](../assets/magenta-reply-menu.png) · [Find](../assets/magenta-find.png) · [Blind comparison](../assets/magenta-blind-comparison.png) |
| Sharing a conversation | [Export](../assets/magenta-export.png) · [Compact export](../assets/magenta-compact-export.png) · [Choose messages](../assets/magenta-export-selection.png) · [Review the output](../assets/magenta-export-preview.png) |
| Quoting a reply | [Side chat](../assets/magenta-quote-side.png) · [Multiple quotes](../assets/magenta-quote-draft.png) · [Expanded passage](../assets/magenta-quote-expanded.png) |
| Choosing a model | [Search and limits](../assets/magenta-model-picker.png) · [Compact picker](../assets/magenta-compact-picker.png) |
| Personalizing the workspace | [Theme and live samples](../assets/magenta-appearance.png) · [Quick Open and recent files](../assets/magenta-workbench-empty.png) |
| Finding and reusing work | [Action palette](../assets/magenta-actions.png) · [Prompt library](../assets/magenta-prompts.png) · [History filters](../assets/magenta-history-filters.png) · [Saved searches](../assets/magenta-saved-searches.png) |
| Working with notes | [Note library](../assets/magenta-notes.png) · [Markdown preview](../assets/magenta-note-preview.png) · [Compare revisions](../assets/magenta-note-diff.png) |
| Reviewing and following up | [Review inbox](../assets/magenta-inbox.png) · [Temporary chat in dark](../assets/magenta-temporary.png) or [light](../assets/magenta-temporary-light.png) |

## Checking a change

Use the same fixture, window dimensions and theme on both sides of a
comparison. In the rich reply, inspect the quote rule, right-aligned
numbers, equation, list and copy action. Compare the focused multiline
draft beside it. In Project Tasks, check the compact feedback footer and
the full board. In the file viewer, pin a tab, narrow the window and switch
files from the keyboard. The active file should remain visible and the
tree outline should follow keyboard focus.

Use the [native journey fixtures](../crates/ui/test/app/design_preview/journeys.rs)
for repeatable checks with synthetic data.

- In the [JVM conversation](../crates/ui/test/app/design_preview/feedback.rs),
  compare the same draft before, during and after a simulated connection
  failure. At 360 px, check that both a failed image pick and provider
  guidance fit in one toast with reduced motion. Remove a missing image
  from a pair, switch tabs and return. The valid image and text remain
  and the old warning stays cleared. Repeat with storage still pending.
- Check a blocked send in a native accessibility inspector. After Enter,
  the notification should contain one text label with the same safe title
  and recovery instructions as the visible toast, plus Close. AccessKit
  takes a label’s text from its value. Tab should reach Add context and
  Shift+Tab should return to the draft. Confirm the notification leaves
  the tree on expiry. Check the names of New conversation tab, Close tab
  and the account menu, and read the setup guidance before using Retry.
  Toggle Appearance twice in the account menu. Its accessible name should
  reflect both the current theme and the theme the action will select.
- Start in **Procedural Macros in Rust**. Type one character, insert a
  multiline question and resize through the 560 px composer breakpoint.
  Send stays put on the first key. The narrower controls should settle
  without waiting for a pointer event.
- In **Hono CRUD**, open `src/app.js`, inspect Changes and return to
  Files. Select three lines and move focus to the explorer. Check that
  the selected excerpt still agrees with Attach and that the active
  file stays distinct from the keyboard cursor.
- Open **Project Tasks** from an unsent draft. Check the empty brief,
  enter a task and save it locally. Escape should restore the original
  focus and keep the draft. Do not run an agent for a visual check.
- With a locked keyring, compare the initial and settled frames at
  720 × 660. Check that Retry, the reference and the composer fit.
  After dismissal, use the account menu to revisit setup. Check the
  provider action and Diagnostics at 16 px in the Settings window.
- On first use at 344 and 360 px, let the model and folder instructions
  wrap. Keep long paths, account names and model IDs on one line.
  Wrap provider instructions including usage and billing guidance.
  Give Project tools the same accessible name in both states, followed
  by the action. Check the Ready label against its actual tinted fill.
  Expand Project tools at 720 × 800 and check that the capability
  descriptions and the composer fit together.
- Open **Setup & readiness** and press Tab before clicking anything.
  Follow focus from Search to **Choose a project folder**. In Guidance,
  simulate a failed **Show on new chat** save. The action is disabled
  during the write. Keep the error beside the action until retry and
  clear it when the preference is saved. Expose progress and success
  as status text. If the theme changes during a delayed save, verify
  that both preferences survive in the window and on disk.
  Keep the error reference on one line and the action level with
  its heading across failure, retry and confirmation. Recheck the
  folder picker when a reply starts, finishes or changes tabs. Only
  offer project controls when the active provider supports them.
- In the [delayed save fixtures](../crates/ui/test/app/design_preview/settings/provider_save.rs),
  fail a local write after a successful provider change. Retry saves
  the latest preferences. Fail both writes in each order and check
  that retrying a local edit keeps the original provider active.
- Run the [offline agent fixtures](../crates/ui/test/app/design_preview/coding_agents.rs)
  in both themes. At 344 × 456 check a long question with an invalid
  answer. Page the details with the answer field focused. Keep Reply
  and Decline in view. End a fixture with an unsent draft, then reach
  Copy draft with the keyboard and check the clipboard contents.

The native tests check text and primary-action contrast of at least
4.5 to 1 and ring contrast of at least 3 to 1 against the sampled solid
surfaces. They also exercise reduced motion and a canceled Send press.
Check actual window decorations and pointer feedback on the target desktop.

Recent chats appear after setup in a single chat pane at least 680 pixels
wide in a window at least 700 pixels tall, with the workbench closed.
Only chats with the same project folder qualify. An unattached draft can
resume chats without a folder. Typing hides these shortcuts and reserves
their space so the editor stays put. Folded sidebar sections are local to
the window and keep ongoing work and pending reviews visible.

Compare the action palette in both themes. In a compact window, check
that the current section, result selection and keyboard hints remain
legible. The sample prompt with two distinct fields repeats one variable.
Check that it still shows two fields. The inbox should separate a failed
save from a reply in progress.

Check a narrow window with several tabs, then a split chat with a long
model name. With an empty draft, type a single character and then paste a
multiline example. Check that the picker remains reachable, that focus
returns after closing an overlay and that no draft is submitted by a
starter or lost during a resize.

Quote a reply with a heading, a list and a fenced code block. Check that
the side chat shows the formatted passage and keeps the composer visible.
In the main draft, add a second quote and switch between both markers.
Edit one passage, remove the other and undo the removal. After sending,
expand and collapse a long quote and copy the complete Markdown.

Use a saved chat with more than one question. Open a question by its
first few words, then use Find to locate a reply. Fold one of two long
blocks and copy it. The other block should stay open and the clipboard
should contain all the folded code. In a short window, switch between
Markdown, JSON and HTML. Check the filename, select a few messages and
review the exact output. Both destinations should remain reachable in
the preview. See the [fourth desktop round](desktop-round-four.md) for the
comparison, notes, sharing and history checks.

Open a new chat next to a saved one. Check the bubble and model logo.
Repeat **New chat** from the sidebar, the tab strip and the keyboard.
Each action should focus the same blank tab. Type in the saved chat. The draft pen should appear alongside the
logo. Try a model search and press Escape. The draft and saved logo
should remain in place. A model without a bundled logo uses its provider
icon, with a generic assistant icon as the final fallback.
