# Kanban in Project tasks

Design proposal · 24 December 2026 · No application changes

**Put a List / Board switch inside Project tasks.** The board should answer
“What can I start, what is waiting for me, and what happened after approval?”
One card represents one saved task in the current project. A person can
open it, read the latest review, ask for changes and return to the same
place on the board. This first version covers planning through human
approval, with delivery progress visible on each approved plan.

![Proposed desktop Board view showing four project tasks, one in each planning stage](project-kanban/desktop-concept.png)

*Design concept made with the built-in ImageGen tool. The current
[native task preview](../assets/magenta-project-tasks.png) supplies the four
tasks and three open plans. The approved card also illustrates the two
items from the [Build queue preview](../assets/magenta-build-queue.png).*

## Where it appears

- **Project toolbar → Tasks** opens the existing floating panel. Keep the
  checklist icon at compact widths. Add “kanban” and “board” to the search
  terms for **F1 → Project tasks**. Start in List and remember the chosen
  layout per project for the window session.
- **Inside the panel**, keep the project name, Project room, Import and
  Close in the header. Put the layout switch at the start of a slim row
  below it, followed by the open plan count. Align **New task** to the
  right. Move those controls out of the list rail to avoid duplication.
  In Board, the columns take the entire area below that row.
- **Open a card** to replace the columns with the existing task detail.
  Keep the revision controls, Markdown, model and effort choices, request
  count and bottom decision bar. **Back to board** returns to the same card
  and scroll position. If the card moved, reveal it in its new column.
  Use one dialog, one backdrop and one focus boundary.
- **An empty project** still opens the small brief editor with Import
  available. Saving creates one local task and shows its detail. An explicit
  Board selection on an empty project offers **New task**. Saving a brief
  should work in a plain folder and make zero model requests.

The [Hono journey](../crates/ui/test/app/design_preview/journeys.rs) opens
Tasks over an unsent message, a selected source file and an explorer. The
[compact workbench](../assets/magenta-workbench-compact.png) already uses
icon-only project actions. A column of cards beside Files and Changes would
consume the space needed for code. A permanent top-level board button would
also compete with the [Session board](session-board.md), which tracks open
chats and live work across projects. Keep the Review inbox for pending
decisions across conversations and Project room for explicitly shared work.

## Card layout and sizing

Keep the first line of the brief as the title, wrapping to two lines. Give
the card a small local ID and a short status. Show the full title on focus
or hover. Reserve agent output, model names, paths and private feedback for
detail. Keep the existing newest-first order within each column.

- Start with the [current panel](../crates/ui/src/app/project_tasks/render.rs)
  maximum of 980 × 716 logical pixels. With 16 px outer padding and three
  12 px gaps, four columns get about 228 px each. Let a short board fit
  its contents. Keep headers visible when a long column scrolls.
- Below about **916 px of panel width** there is less than 212 px per
  column. Switch to a single column of collapsible stage groups with
  counts, in workflow order. This is separate from the existing 780 px
  window breakpoint for compact task controls. Adjust for enlarged type.
  Resizing preserves the chosen layout, selection and visible card.
- In the [420 × 680 light concept](project-kanban/compact-concept.png),
  the compact Tasks menu shows **Board** as the active layout. Keep the
  project name above the groups so the owner knows which folder is open.
  Give the full width to the selected task and keep feedback and its actions
  reachable. Hide secondary counts before crowding Close or New task.
- Follow the [desktop design guide](desktop-design.md). Use the navigation
  surface behind the cards, a recessed switch and quiet borders. A selected
  card gets the existing tinted fill and 2 px leading edge. Keep the focus
  ring distinct. Use text alongside color and respect reduced motion.
  Treat both generated images as layout studies. Check text and focus
  contrast against the native themes before accepting colors.

## What moves a card

Use the [saved task history](../crates/core/src/project_tasks.rs) for
column membership. Show current activity on the card. Only a saved
workflow step moves a card. Open plans count the first three columns.

| Column | What puts a task here | Action in detail |
| --- | --- | --- |
| To plan | New brief or saved change request | Plan & review, or Revise & review after feedback |
| Plan review | Saved plan awaiting its critique | Run review if the reviewer was interrupted |
| Your decision | Saved critique on the latest plan | Request changes or Approve plan |
| Approved | Owner approval recorded | Add to project draft or open Build queue |

For example, requesting changes on **#4** puts it back in **To plan**
with “Changes requested”. During a new round, show “Planning…” there,
then “Reviewing…” in **Plan review** after the plan saves. If the network
fails during the review, the owner can retry just the review. If a completed
answer failed to save, offer **Retry save** without another model request.
Keep recovery on the affected task even after a temporary
[window notification](../crates/ui/src/app/feedback.rs) disappears.

**Start and finish.** A brief joins the backlog on save. Planning starts
when the owner runs the planner and ends on approval. The current panel
can run one pair at a time. Waiting for feedback still counts as ongoing
work. The task records lack complete timestamps, so defer age and cycle
time metrics until they can be measured reliably.

**Approval finishes planning.** In Approved, show “Plan approved” for an
empty queue. For a [nonempty queue](../crates/core/src/task_queue.rs),
count integrated items and surface the most urgent remaining action, such
as “Verify commit”, “Needs review” or “1 blocked”. A blocked item can
coexist with a ready one. Only show “All integrated” when every item has a
confirmed project commit. Adding another item updates that summary. Keep
claims, tests, patches and commit verification in the existing queue window.

## Interaction and data safeguards

- Use arrow keys to move focus between cards and columns, Enter to open,
  and Escape to step back, then close. Honor pending confirmations, unsaved
  feedback and active runs first. Closing restores the original draft,
  file selection, pane split and keyboard focus.
- Keep the current single planner/reviewer run. **Run in background** and
  **View task** retain the originating project and task. If another project
  has a minimized run, name its project and offer an explicit return.
  Never display its cards under the newly focused project.
- Keep keyboard focus on the board separate from the task running in
  [the panel](../crates/ui/src/app/project_tasks/mod.rs). Selecting a task
  currently clears its run and input. While a pair is active, allow viewing
  the board and returning to that pair. Keep other task actions disabled
  until the run settles. Preserve Stop and Run in background.
- Read the existing [local task store](../crates/storage/src/project_tasks.rs).
  Match by project root and local task ID. Refresh on returning from a queue
  or room, preserving selection by ID. Defer refresh while editing, saving
  or running an agent. Ignore stale replies and recheck task and item
  versions before an action.
  Keep handoff and room sharing [explicit](workspace-collaboration.md).
  Layout and scroll state stay in the window. The first release needs no
  new task fields, service or migration.
- Opening, rearranging or filtering cards carries no permission to send,
  approve, publish, claim a worktree or modify files. Begin with action-driven
  transitions. If manual prioritization is needed, allow reordering within
  a column with **Move up**, **Move down** and optional drag. Store ranks
  separately because the task library validates increasing ID order.

## Research behind the choices

| Reference | What to carry into Magenta |
| --- | --- |
| [Ghostex Beads](https://ghostex.dev/docs/views/beads) and [Linear board layout](https://linear.app/docs/board-layout) | Switch the layout where people already manage work. A task keeps its identity across layouts and agent sessions. |
| [Vibe Kanban issues](https://vibekanban.com/docs/cloud/issues) and [Linear delegation](https://linear.app/docs/assigning-issues) | Open a card for detail and keep a human responsible while an agent contributes. Magenta's detail needs enough width for a plan and critique. |
| [Herdr Agent Board](https://herdr.dev/layouts/Jameson13B/herdr-agent-board/) | Show live agent activity automatically. Keep short-lived session states on the Session board and durable plan stages here. |
| [The Kanban Guide](https://kanbanguides.org/the-kanban-guide/2025.5/) and [GitHub Projects column limits](https://docs.github.com/en/issues/planning-and-tracking-with-projects/customizing-views-in-your-project/customizing-the-board-layout) | Define the finish point. If reviews pile up, try a visible, optional limit for Your decision. The current open count includes unstarted briefs, so label it accordingly. |
| [W3C guidance on dragging](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements) | Give every drag operation a click or tap alternative as well as keyboard access. |

## First implementation and checks

1. **Prove the layout.** Derive the columns from the same saved tasks
   that populate List. Use the [four existing tasks](../crates/ui/test/app/design_preview/project_tasks.rs)
   in both views. Confirm four unique cards, three open plans and one owner
   decision. Verify the same totals after restart. Import the approved task
   into an empty project. Expect one card in **Your decision** with no
   inherited approval or build items.
2. **Exercise the round trip.** Open #4 over an unsent Hono draft, request
   changes, interrupt the review, retry it and return to the board. Check
   keyboard navigation, focus restoration, draft preservation, background
   work and a second project with the same folder name.
3. **Verify delivery progress.** Try an empty queue, a blocked dependency,
   a failed check, an applied patch awaiting a commit and a fully integrated
   queue. Verify that reopening the board starts zero requests and creates
   zero worktrees.
4. **Review native previews.** Compare light and dark at 1280 × 830, the
   1680 × 920 split workspace, 420 × 680 and 360 × 600. Include long titles,
   empty columns, many cards, larger text and a keyboard-only pass.

After the first pass, test whether people need to keep planning visible
while editing code. If so, explore pinning this same board in the expanded
workbench. If people mainly track parallel builds, offer a separate grouping
by build item with its parent task visible. These are independent follow-ups.
