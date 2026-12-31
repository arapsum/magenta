# Choosing the desktop workspace

[Open the three interactive studies](compare.html) in a local browser. Each
starts with the same Hono task, two changed files, a corrected check and
one open finding. Switch layouts across the top while working. The
controls above and below the window belong to the study.

**Proposal for owner review.** Start daily work in **Session**. Let an
explicit review action bring the patch into the centre as in **Review**.
Open **Board** for project planning and triage. Keep the same task, draft
and evidence throughout. Test this proposal before adopting a default.

## What changes when the centre changes

| Layout | You can see together | What takes another step |
| --- | --- | --- |
| [Session](compare.html#session) | Project sessions, original request, agent reply and runner results | Reading a file replaces the result details in the right pane. |
| [Review](compare.html#review) | File progress, source, target, checks and Maya’s comment | The conversation is one tab away. Browsing other projects takes you out of review. |
| [Board](compare.html#board) | Project queue, selected task, owner and changes | The code and conversation compete for the task pane. |

### Session

Write a few words in the private draft. Open the test file from the reply,
then use Escape. Switch to another project and return. Can you still tell
which reply, draft and checkout belong together?

![Session with the original request and agent reply beside the runner results and open comment](session.png)

### Review

Mark the test file viewed. Follow Maya’s link to `src/app.js:17`. Compare
the highlighted guard with the expected response. Use Escape to return to
the finding. Marking a file viewed changes your reading progress only.

![Review with the file checklist on the left, the route patch in the centre and the owner decision on the right](review.png)

### Board

Switch between columns and list. Inspect a different task, then return
to #12. The lane records **brief approval**. The card records what happened
after delegation. Task #11 has been integrated. Task #12 still needs a
decision. If those look equivalent, record that as a problem with the lane
name or grouping.

![Project board with four brief stages and task 12 open alongside the cards](board.png)

## Owner walkthrough

Pick a different starting layout for each trial. Try the task before
reading the expected observation. Repeat at **360 px** and in
[dark mode](compare.html?theme=dark). Use Tab to visit controls, arrow
keys within a tab set, F8 to reach task #12 and Escape to back out.

| Trial | What to try | Expected observation |
| --- | --- | --- |
| [Failed check](compare.html?case=correction#session) | Identify the failing request and decide whether to intervene. | On `8c05bf2`, zero returned 200 instead of 400. The one allowed correction is in progress. Another failure would pause the task. |
| [Private](compare.html?case=result#review) | Inspect what Maya would get. Cancel and apply privately. Repeat and choose Share excerpt. | The preview names Maya, `src/app.js`, lines 16–18 and `f31b20d`. A private apply shares nothing. Sharing does not grant integration authority or create feedback. |
| [With finding](compare.html?case=feedback#board) | Follow the reviewer link. Decide if the documentation request can wait. Try applying and change layouts. | The owner sees all three checks passed on `f31b20d`. Applying changes both files on local `main` at `61ad804`. The finding stays open. A separate commit is still due. |
| [Interrupted](compare.html?case=recovery#review) | Find the last saved event and decide whether to start a worker. | The last event was reading `src/app.js` in `hono-crud-12`. Check for an active writer. There is no reliable runner result. |

Record the preferred starting layout, the hardest transition and the first
wrong turn in the [owner review](../wireframes/README.md#review-record).
Pay particular attention to mistaking a shared excerpt for the entire
chat, a completed review for a commit, or an interrupted worker for a
stopped one. The preferred layout is still open.

## Scope of the prototype

- All actions run in memory on synthetic data. The page uses the
  [design language](README.md) and [shared task model](../wireframes/model.js).
  It has no network, Git, agent, terminal process or teammate connection.
- The top links preserve task #12’s draft, selection, file progress and
  outcome. Switching layouts dismisses unfinished confirmations. Changing
  the sample moment below the window restarts the example with the same
  drafts. Reset and reload clear the drafts.
- The other cards are read-only examples. The run log is a saved trace.
  Native resizing, process recovery, permissions and real sharing require
  separate product tests. Browser checks cannot establish which layout
  developers prefer.
