# Finding and reviewing delegated work

**Proposed information architecture for the local release.** Start at the
[Hono example](product-specification.md#a-day-in-the-finished-product).
Open the [design walkthrough](delegation-walkthrough.html) in a browser
to inspect sample states. Its scene selector is a review aid. The actual
workspace keeps the existing [desktop layout](desktop-design.md).

## Where work lives

| Surface | What belongs here | What opens next |
| --- | --- | --- |
| Left sidebar | Projects and chats, running agents and Review inbox | Selecting a project scopes the work. Expanding a group only reveals rows. |
| Center | Conversation, live agent session or expanded review | **Create task** starts with a preview of the selection. **View task** opens the linked item. A direct CLI has no inferred task. |
| Project dock | Files, Changes, Kanban and Notes | **Kanban** shows the board or list. A card opens task detail in this pane. Expand to read a diff. |
| Task detail | Brief and checks, optional plan, current attempt, result and earlier attempts | For a single item, delegate here. For several, expand **Build queue** to select an item and inspect prerequisites. |
| Session board | What is running, waiting, finished or unread | Open the actual session. A stopped worker leads to the last saved attempt, with no silent relaunch. |
| Review inbox | Questions, decisions and recovery across projects | Open the precise question, review or recovery step. Return to the next pending row after a decision. |
| Project room | Shared revisions and findings for invited people | Preview content and audience before publishing. Readers see only published material allowed by their role. |

Each destination resolves by project ID and the relevant task, revision,
item, run or request ID. A path suffix distinguishes same-named folders.
Never resolve a link from a number in generated prose. If a target is gone,
explain why and offer the current task or the source view.

## A task from start to finish

| Scenario | Entry and primary action | Recovery or alternative |
| --- | --- | --- |
| S1 · Capture | **Create task** from a selection or **New task** on the board → review project, brief and checks → **Save brief**. | Cancel returns to the original selection and draft. In an empty folder, keep the saved brief and explain the Git prerequisite. |
| S2 · Authorize | **Brief → Review delegation** shows the exact inputs, worker, permissions and destination. **Approve and delegate** starts once. | **Plan & review** is optional. **Approve only** saves the decision. Review without confirmation sends nothing. |
| S3 · Monitor | A running card shows the agent, checkout and current step. **View session** follows live work. | **Stop** shows which attempt will stop. Closing the pane preserves the run. Blocked items name the unfinished prerequisite. |
| S4 · Verify | A failed result leads with the failed check, expected output, actual output and candidate. **Review retry** previews another attempt. | The old report stays readable. Missing checks say **Unavailable** and cannot appear as passed. |
| S5 · Discuss | On the result, **Share revision** previews the exact excerpt and audience. **Review findings** opens line discussions. | Show current open findings beside the decision. Group older findings by their original revision. Revocation stops future access. |
| S6 · Integrate | **Review change** shows diff, checks, open findings and target. **Approve and apply** changes local files. **Verify commit** follows a separate commit. | A moved target disables apply and offers a fresh review path. A patch awaiting commit stays visible. Never show an integrated count for an unverified patch. |
| S7 · Recover | **Review inbox → Interrupted work** shows the last saved step and what is known about the checkout. | Inspect first. Offer a new attempt only once the prior writer is gone. Unknown apply status leads to Git inspection. |

### Status belongs to a particular thing

Keep four durable task columns. **Brief** replaces **To plan** because
planning is optional. The assisted route continues through **Plan review**
and **Your decision**. **Approved** means the owner agreed to the work.
Display delivery separately, for example **1 of 2 integrated · 1 blocked**.
Show a check failure ahead of ordinary progress. Never let a completed
conversation imply that the task is integrated.

### Layout and return behavior

- At desktop width, keep the session and task visible together. Reuse the
  dock for setup, evidence, findings and recovery. Use an inline confirmation
  for the exact operation. Keep the action and its scope visible together.
- When only one pane fits, replace the visible pane and provide **Back**
  with its destination. Preserve selection, scroll position, draft and
  unsaved feedback. Keep waiting decisions reachable even in a full-width dock.
- **F8** visits pending decisions. **Esc** returns from task detail to the
  selected card, then to the originating draft. Keep the terminal's existing
  **Ctrl+Tab** and **Shift+Esc** behavior. Never send input while navigating.
- If a refresh removes the focused action, announce the change and move
  focus to the next safe row or heading. If the source has disappeared,
  return to the draft. Restore the visible focus ring after resize.

## Review with a developer

Without coaching, ask them to find why a check failed, say which folder
changed, identify whether a teammate's open comment blocks approval and
show how to tell whether the project actually contains the patch. Then
switch projects halfway through a decision and try the same tasks using
only the keyboard. Record the first wrong turn and any unexpected side
effect against the relevant scenario above.
