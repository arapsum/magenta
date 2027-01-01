# Finding and reviewing delegated work

**Proposed information architecture for the local release.** Start at the
[Hono example](product-specification.md#a-day-in-the-finished-product).
Compare [three layout sketches](wireframes/index.html) and try the
[interactive workspace](wireframes/workspace.html) in a local browser.
The [review guide](wireframes/README.md) lists the decisions to test.
The [proposed desktop design language](design-language/README.md)
shows how a session, a check report and a review share the window.
Follow the [screen walkthrough](design-language/screens.html?tour=1#welcome)
or use the [requirements map](design-language/screens/README.md#coverage-and-limits)
to inspect individual decisions and recovery paths.
Try the [three workspace studies](design-language/compare.html) to decide
when the session, patch or board should take the centre.
The [static walkthrough](delegation-walkthrough.html) also works without
scripts. The current application keeps its existing [desktop layout](desktop-design.md).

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
| S1 · Capture | **Create task** from a selection or **New task** on the board → review suggestions from the request and existing tests → edit and confirm checks → **Save brief**. | Show the source of each suggestion and flag missing test coverage. Cancel preserves the draft. In an empty folder, keep the brief and explain the Git prerequisite. |
| S2 · Authorize | **Brief → Review delegation** shows the inputs, worker, permissions, destination and one permitted correction. **Approve and delegate** starts once. | **Plan & review** is optional. **Approve only** saves the decision. Review without confirmation sends nothing. |
| S3 · Monitor | A running card shows the agent, checkout and current step. **View session** follows live work. | **Stop** shows which attempt will stop. Closing the pane preserves the run. Blocked items name the unfinished prerequisite. |
| S4 · Verify | Lead with the failed check, expected output, actual output and candidate. Show **Correcting · 1 of 1** when the agent is fixing it. Rerun all confirmed checks. | Preserve both reports. On another failure, show **Needs your decision** and pause. Missing checks say **Unavailable**. |
| S5 · Discuss | **Review privately** opens the result without publishing. **Share revision** previews the exact excerpt and audience. **Review findings** opens line discussions. | Show current open findings beside the decision. Group older findings by their original revision. Revocation stops future access. |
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

Without coaching, ask them to identify the existing test, edit a proposed
check and explain when the agent will stop. Have them find why a check
failed, say which folder changed, finish privately and then repeat with
a teammate's open comment. Can they tell who can approve the change and
whether the project actually contains the patch? Then switch projects
halfway through a decision and try the same tasks using only the keyboard.
Record the first wrong turn and any unexpected side effect against the
relevant scenario above.
