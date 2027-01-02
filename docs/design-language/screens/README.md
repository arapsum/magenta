# Magenta screen review

[Open the screen gallery](../screens.html) or [start the 21-step walkthrough](../screens.html?tour=1#welcome)
in a local browser. Both work offline from a checkout. Use the walkthrough
first to see how a developer takes one small API change from a request
through teammate review to a verified commit.

The 131 designs include distinct states of the same workspace. For example,
a prompt awaiting dispatch, a missing attachment and an interrupted reply
all use the conversation screen. The numbers above the window identify
the designs for feedback. They also match the printed pages.

![The screen gallery with section filters, search and previews of the first conversations](index.png)

## How to review

- Use **←** and **→** to move through the current selection. **Escape**
  returns to the index. Select **All screens** to leave a filtered view.
- Search by number, screen name or purpose. Try **empty folder**, **approval**
  or **recovery**. Copy a screen's address to save its place.
- Switch between light and dark or select **360 px** above the window.
  In the workspace, **F8** opens the inbox. **Alt G** switches between
  [Terminal](../screens.html#terminal) and [Chat](../screens.html#cli-chat).
- Open the [light print layout](../screens.html#print) or
  [dark print layout](../screens.html?theme=dark#print) for one sheet per
  design. In Firefox, print at original size with backgrounds on and browser
  headers and footers off.

The gallery uses the [proposed design language](../README.md). These are
linked samples with fixed example data. Some controls show where an action
belongs and others navigate to an example outcome. Following a link loads
that screen's sample, including its draft and selections. No sign-in,
clipboard transfer, model request, file edit, Git operation or invitation occurs.
Use the [earlier interactive studies](../compare.html) to test keeping a
draft while switching layouts.

Open any of the eight cards from the [Board](../screens.html#board),
[List](../screens.html#task-list) or [Kanban beside chat](../screens.html#docked).
For example, #10 opens its two work items and #9 opens its integration record.
The link includes the task and its starting view. **Back** returns focus to
that card. The search text, scroll position and adjacent chat draft are kept
for the round trip within the page. Reloading a link reopens the example
without restoring those edits. The seven tasks besides #12 are read-only.

In the dock, start a private draft for #12. Switch to **Claude · Sonnet**.
The selector names the provider for your next message. The earlier reply
still says **ChatGPT · #12**. Open #16 alongside the conversation and check
that the composer keeps #12, the draft and Claude. Return to Kanban and
scroll the conversation.
Choose **Close board**. Focus returns to the same draft, even if the narrow
layout hid the chat. Select **Kanban** to return to the task search field.
Both layouts stay on screen 54. The [standalone result](../screens.html#session)
still opens its task inspector.

Start at task search and use **Tab** and **Shift+Tab** through all eight
tasks. A vertical bar marks the current task, #12. The ring shows which
task **Enter** will open. Move to #9, open it and use **Back** to check
that the ring returns to #9. In List, each focused row and its status should remain visible,
including when you resize the window. In Board and the dock, narrow the
window with the last card focused. Its focus ring and the **Brief approved**
heading should both stay visible.

One sample follows a sent request across screens. From the
[line discussion](../screens.html#finding), choose **Owner review** and
**Request changes**. Enter a sample explanation and select **Send request**.
Reopen **Limit task results** from the board, then open **Approved brief** or
**Owner review**. Each shows the same request for `f31b20d` at `src/app.js:17`.
The finding remains open. No files change and no agent starts.

The request stays in this tab, including on reload when session storage is
available. Use a fresh tab to try the original example again. You can also
[preview the returned task](../screens.html#session/requested) with sample text.

## Model picker and files

- In the [standalone chat](../screens.html#plain) and
  [split conversation](../screens.html#split), the reply names its author.
  The control below the draft names the next destination. Try switching
  just the right pane and compare both drafts with their original replies.
  The [comparison result](../screens.html#compare) is a fixed sample.
- On **11** and **15**, narrow the window until the two panes stack.
  Focus the switch above them. **←** and **→** move between panes here.
  **Enter** or **Space** moves focus into the chosen pane. Try editing
  both drafts on **11**, then widen the window to see them side by side.
  Narrow it again to return to the selected pane. With a draft or answer
  action focused, scroll to the other pane. Focus moves to the switch so
  typing or pressing **Enter** cannot act on the hidden pane. **Tab** and
  **Shift+Tab** continue in the visible pane. On **15**, each compact
  completion label names its provider beside **Use in draft**. Resize
  while reading to check that the same passage returns.
- **13 · [Model and effort](../screens.html#models)** opens above the draft.
  Search, star a model or expand **Legacy models**. From the search field,
  **Tab** cycles providers and favorites. Use **↑** and **↓** to highlight a
  model, **Enter** to select it and **Esc** to close. With the search cleared,
  **←** and **→** adjust effort. Each side of a [comparison](../screens.html#pair)
  has its own picker.
- On **14**, try a 360 × 478 app area. Check both providers, models and
  effort levels above **Compare answers**. The question shows two lines
  at this size. Paste a longer draft and scroll inside the field to edit it.
- Open the [reasoning menu](../screens.html?theme=dark&reasoning=1#models)
  or select **Low** in the picker. At **360 px**, the choices replace the
  list until you select a level or go back. [View the wide layout](picker.png).
  Model names, effort levels and modes are examples for design review.
- **42 · [File explorer](../screens.html#files)** shows the same file-type
  icons in the tree and editor tabs. Look for the JavaScript mark beside
  `app.js` in [Quick open](../screens.html#quick), [search results](../screens.html#code-search)
  and [changes](../screens.html#changes). [View the explorer](files.png).

## What to look for

1. **Is the app listening?** Compare [a prompt in an empty folder](../screens.html#sandbox-send)
   with [a missing attachment](../screens.html#blocked). Look for the exact text,
   the selected folder and whether the provider has received it.
2. **What is being authorized?** Compare [approval alone](../screens.html#approved),
   [a managed attempt](../screens.html#delegate) and [trusting a direct CLI](../screens.html#trust).
   Identify the files and operations available to each worker.
3. **What did the teammate actually see?** Compare the [outgoing excerpt](../screens.html#share),
   [Maya's view](../screens.html#guest) and [owner approval](../screens.html#integrate).
   Check that the owner can see the open finding while making the final decision.
4. **Is the work finished?** Compare [applied files](../screens.html#applied),
   [verification pending](../screens.html#verify) and [integrated work](../screens.html#done).
   Find when the dependent task becomes available.

![Dark owner review with the patch, recorded checks, current target and an open finding](approval-dark.png)

## Screen map

| Pages | Area | Examples |
| --- | --- | --- |
| 01–19 | Conversations | [New chat](../screens.html#new) · [Project session](../screens.html#session) · [Side chat](../screens.html#side) · [Split view](../screens.html#split) · [Comparison](../screens.html#pair) |
| 20–33 | Library | [Search](../screens.html#search) · [History](../screens.html#history) · [Notes](../screens.html#notes) · [Prompt variables](../screens.html#fill) |
| 34–52 | Projects and files | [Organize projects](../screens.html#organize) · [No Git](../screens.html#sandbox-brief) · [Explorer](../screens.html#files) · [Context](../screens.html#context) |
| 53–65 | Tasks and builds | [Board](../screens.html#board) · [Docked board](../screens.html#docked) · [Brief](../screens.html#brief) · [Critique](../screens.html#plan) · [Queue](../screens.html#queue) |
| 66–79 | Agents and inbox | [All sessions](../screens.html#sessions) · [Inbox](../screens.html#inbox) · [Native CLI](../screens.html#native) · [Handoff](../screens.html#handoff) |
| 80–89 | Checks and recovery | [Correction](../screens.html#failed) · [Paused](../screens.html#paused) · [Unavailable](../screens.html#unavailable) · [Interrupted](../screens.html#interrupted) |
| 90–103 | Changes and Git | [Patch](../screens.html#changes) · [Built-in edits](../screens.html#edits) · [Target moved](../screens.html#moved) · [Stage](../screens.html#git) · [Verify](../screens.html#verify) |
| 104–116 | Team review | [Room](../screens.html#room) · [Invite](../screens.html#invite) · [Share](../screens.html#share) · [Finding](../screens.html#finding) · [Import](../screens.html#import) |
| 117–131 | Setup and settings | [First launch](../screens.html#welcome) · [Providers](../screens.html#providers) · [Profiles](../screens.html#agents) · [Appearance](../screens.html#appearance) · [Diagnostics](../screens.html#diagnostics) |

## Coverage and limits

Use the [functional requirements](../../functional-requirements.md) to
check the available Alpha workflows. The walkthrough also explores the
[proposed local release](../../product-specification.md) and its
[seven delegation scenarios](../../workspace-navigation.md#a-task-from-start-to-finish).
In particular, automatic checks, isolated execution, one bounded correction
and verification of the resulting candidate illustrate the proposed contract.
The [manual test record](../screens.html#record) shows the existing owner-entered path.

| Requirement | Design to inspect |
| --- | --- |
| FR-01 | [Account connection](../screens.html#connect), [disconnect](../screens.html#disconnect), [model and effort](../screens.html#models) |
| FR-02 | [Local receipt](../screens.html#receipt), [stream](../screens.html#stream), [retry](../screens.html#retry) |
| FR-03 | [Switch or detach](../screens.html#attach), [empty folder](../screens.html#empty) |
| FR-04 | [Code search](../screens.html#code-search), [lines](../screens.html#files), [instructions](../screens.html#instructions) |
| FR-05 | [Tabs](../screens.html#tabs), [branch](../screens.html#split), [answers](../screens.html#compare) |
| FR-06 · S1 | [Suggested checks](../screens.html#brief), [saved brief](../screens.html#saved), [task list](../screens.html#task-list) |
| FR-07 · S2 | [Plan and critique](../screens.html#plan), [authorize](../screens.html#delegate) |
| FR-08 | [Approved work](../screens.html#approved), [launcher](../screens.html#launcher) |
| FR-09 · S3 | [Dependencies](../screens.html#dependencies), [claim](../screens.html#claim), [active run](../screens.html#active), [reclaim](../screens.html#reclaim) |
| FR-10 | [Discovery](../screens.html#agents), [launch review](../screens.html#trust) |
| FR-11 | [Native](../screens.html#native), [permission](../screens.html#permission), [terminal](../screens.html#terminal) |
| FR-12 | [Review and replace a handoff draft](../screens.html#handoff) |
| FR-13 | [Session board](../screens.html#sessions), [answer a question](../screens.html#question), [stop](../screens.html#stop) |
| FR-14 | [Edit scope](../screens.html#edit-permission), [protected read](../screens.html#protected), [review edits](../screens.html#edits) |
| FR-15 | [History](../screens.html#log), [worktrees](../screens.html#worktrees), [commit](../screens.html#commit) |
| FR-16 · S4, S6 | [Reports](../screens.html#checks), [private approval](../screens.html#integrate-private), [owner review](../screens.html#integrate), [verification](../screens.html#verify) |
| FR-17 · S5 | [Audience](../screens.html#share), [reviewer](../screens.html#guest), [resolution](../screens.html#resolved), [revocation](../screens.html#revoke) |
| FR-18 | [Import a portable brief](../screens.html#import) |
| FR-19 | [Bookmarks](../screens.html#bookmarks), [revisions](../screens.html#revisions), [export](../screens.html#export), [deletion](../screens.html#delete) |
| FR-20 · S7 | [Resume](../screens.html#resume), [failed resume](../screens.html#resume-failed), [failed save](../screens.html#save-error), [unknown apply](../screens.html#uncertain) |
| FR-21 | [Temporary conversation](../screens.html#temporary) |
| FR-22 | [Template](../screens.html#edit-prompt), [preview](../screens.html#fill), [insert](../screens.html#inserted), [run once](../screens.html#once) |

The scope is the desktop workspace. System file choosers, browser authorization,
external CLI interfaces and every possible combination of menus and errors
are outside the inventory. Persistent hosting comes later. The architecture
requirement for extensibility introduces no public plugin store.
Timing, native keyboard behavior and persistence still need
[product tests](../../non-functional-requirements.md).

Run `node docs/design-language/check.cjs` and
`node docs/design-language/screens/check.cjs` from the repository root to
check palette contrast, screen rendering, internal destinations and selected
role and recovery constraints.
