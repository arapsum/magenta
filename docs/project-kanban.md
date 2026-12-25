# Kanban in Project tasks

Choose **Kanban** in the project panel, **Tasks** in the project toolbar
or search for **Kanban** with **F1**. Choose **Board** to see where each
project task stands. Switch back to **List** to read a plan beside the
list of briefs. Both layouts use the same local tasks. Magenta remembers
the layout for each folder while the window stays open.

![Expanded Hono project board in dark mode showing all four stages and a plan awaiting a decision](project-kanban/desktop.png)

## Using the board

- **New task** opens a brief editor. **Create task** saves your brief
  locally, including in an empty folder. Planning starts only when you
  explicitly run the planner.
- **Open a card** to read the plan and critique, compare revisions, choose
  models and efforts, or make a decision. **Back to board** returns to the
  selected card in its current column. Use the arrow keys to navigate,
  **Enter** or **Space** to open, and **Esc** to return, then close.
  Magenta asks before discarding unsaved text.
- **Beside chat**, the panel can fit two or three stages at a time. Use
  **Show earlier stages** and **Show later stages** to reach either end
  of the board. You can also scroll horizontally.
- **On smaller screens**, the columns become collapsible groups. At narrow
  widths, use the **Tasks** or **Board** menu to switch layouts. The same
  task stays selected when you resize the window.
- **Run in background** keeps the planner and reviewer working while you
  change tabs. **View task** returns to the original project. Only one
  pair runs at a time. You can browse the board, stop a run, or reopen
  its task while the pair works.
- **Retry save** writes a completed contribution again without repeating
  the model request. If a reviewer was interrupted after the plan saved,
  open its card in **Plan review** to retry just the review.

<img src="project-kanban/compact.png" width="420" alt="The light board at 420 pixels wide with four collapsible groups and a project name above them">

## What moves a card

Each card represents a [saved task](../crates/core/src/project_tasks.rs).
The first line of its brief supplies the title. Within a column, newer
tasks appear first. Only a saved workflow step moves a card. Dragging
between columns is intentionally unavailable because approval and review
require explicit decisions. The open plan count covers the first three
columns.

| Column | What puts a task here | Action in detail |
| --- | --- | --- |
| To plan | New brief or saved change request | Plan & review, or Revise & review after feedback |
| Plan review | Saved plan awaiting its critique | Run review if the reviewer was interrupted |
| Your decision | Saved critique on the latest plan | Request changes or Approve plan |
| Approved | Owner approval recorded | Add to project draft or open Build queue |

For example, request changes on **#4** in the preview and it returns to
**To plan** with “Changes requested”. During the next round it shows
“Planning…” there, then “Reviewing…” in **Plan review** once the plan saves.

### After approval

An approved plan starts with “Plan approved”. Open **Build queue** from
its detail to manage work items. Cards with a [queue](../crates/core/src/task_queue.rs)
show integrated and total item counts and the next thing that needs
attention. A failed test takes priority over a pending commit or review.
“1 blocked” means one item is waiting on a prerequisite. Other items can
still be ready to claim. “All integrated” requires at least one item and a
confirmed project commit for every item. Adding more work updates the count.

Choose **Run with agent…** on an approved task to prepare a brief in the
project folder. To work in a separate checkout, claim a build and choose
**Run with agent…** on that build instead. Check the working folder and
command in the [agent launcher](coding-agents.md#delegate-a-project-task).
Opening the launcher leaves the brief unsent.

The board refreshes from the [task store](../crates/storage/src/project_tasks.rs)
when you return from detail or activate the board window. Refresh preserves
the selected task by local ID and leaves drafts, active runs and pending
saves alone. Opening the board creates no worktrees and sends no requests.
Sharing through a [handoff or project room](workspace-collaboration.md)
remains explicit.

## How it fits in the workspace

The right panel switches between **Files**, **Changes**, **Kanban** and
**Notes**. On wide screens, drag the divider to resize it or choose
**Expand panel** for more room to read a plan. **Show beside chat** brings
the conversation back. Small windows show one pane at a time. A CLI
working in the same folder can stay beside the board. A different working
folder hides the unrelated project tools.

The [Session board](session-board.md) tracks open chats and live work across
projects. The Review inbox collects decisions across conversations. Project
room is for explicitly shared work. Each project board stays scoped to its
folder, even when two folders have the same name.

The [desktop](project-kanban/desktop-concept.png) and
[compact](project-kanban/compact-concept.png) design concepts preceded the
native screenshots above. The [desktop design guide](desktop-design.md)
informs the recessed layout switch, selection marker, focus ring and
reduced-motion behavior.

## Research behind the choices

| Reference | What to carry into Magenta |
| --- | --- |
| [Ghostex Beads](https://ghostex.dev/docs/views/beads) and [Linear board layout](https://linear.app/docs/board-layout) | Switch the layout where people already manage work. A task keeps its identity across layouts and agent sessions. |
| [Vibe Kanban issues](https://vibekanban.com/docs/cloud/issues) and [Linear delegation](https://linear.app/docs/assigning-issues) | Open a card for detail and keep a human responsible while an agent contributes. Magenta's detail needs enough width for a plan and critique. |
| [Herdr Agent Board](https://herdr.dev/layouts/Jameson13B/herdr-agent-board/) | Show live agent activity automatically. Keep short-lived session states on the Session board and durable plan stages here. |
| [The Kanban Guide](https://kanbanguides.org/the-kanban-guide/2025.5/) and [GitHub Projects column limits](https://docs.github.com/en/issues/planning-and-tracking-with-projects/customizing-views-in-your-project/customizing-the-board-layout) | Define the finish point. If reviews pile up, try a visible, optional limit for Your decision. The current open count includes unstarted briefs, so label it accordingly. |
| [W3C guidance on dragging](https://www.w3.org/WAI/WCAG22/Understanding/dragging-movements) | Give every drag operation a click or tap alternative as well as keyboard access. |

## Checking the implementation

The [interaction tests](../crates/ui/test/app/kanban.rs) exercise navigation,
feedback, project boundaries, refresh and recovery. The [delivery tests](../crates/ui/test/app/kanban_delivery.rs)
cover queue status from creation through verified integration. The
[preview fixture](../crates/ui/test/app/design_preview/project_tasks.rs)
uses fictional Hono tasks and renders both themes. To regenerate the native
previews locally, run the following from the repository root.

```sh
MAGENTA_PREVIEW_DIR="$PWD/target/kanban-design/native" \
  cargo test --locked -p magenta-ui --lib export_kanban_previews \
  -- --ignored --nocapture --test-threads=1
```

The 1280 × 830 screenshots cover List, the board beside chat, the expanded
and restored board, and task detail. The same window then shrinks to
420 × 680 and 360 × 600. Look for four distinct cards, three open plans,
one decision and one blocked build item. The selected decision should
remain visible after resizing.
