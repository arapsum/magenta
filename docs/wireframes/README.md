# Milestone 0 · Workspace wireframes

**Decision under review.** Can you leave an agent working, come back later
and decide what happens next without reconstructing the conversation?

Open [the three layouts](index.html) in a local browser. Switch between
**Brief**, **Failed check** and **Review**. Then [try layout C](workspace.html)
with the same [Hono task](../product-specification.md#a-day-in-the-finished-product).
On GitHub, open the local checkout to use the HTML. No server or build is needed.

The [proposed design language](../design-language/README.md) includes a
[live workspace](../design-language/index.html) with the session beside
the change. The [interactive layout studies](../design-language/compare.html)
apply those rules to a session, a code review and a project board.
Compare them with the [earlier two-file review](direction.html).
The [short guide](direction.md) explains how to test the same change
in split view and full page.

The [visual reference board](references.html) pairs six decisions with
published examples and links back to the matching Hono screens. It loads
images from their publishers. The sketches and prototype still work offline.
For an unprompted walkthrough, let the participant try the task before
showing them the comparisons.

![Wireframe C at 1460 pixels. The agent claims the route is ready while the task shows the observed HTTP 200 and the expected 400.](correction.png)

## What to test first

Use the top bar to start a **Fresh example**. It replaces the sample, including
your drafts. Use the controls marked **Simulate** at the bottom to advance
events such as a check finishing or a teammate responding. Those two bars
are for this study only. Everything between them represents the workspace.

1. Start in [project chat](workspace.html#chat). Turn the request into a task.
   Which checks exist today? Set the response for zero to HTTP 400. Explain
   what the agent may do before you start it.
2. Leave a draft in another tab. An [agent question](workspace.html#question)
   arrives. Find the right checkout, start a reply, leave and come back.
   Where did your two drafts go?
3. Come back to [the first failure](workspace.html#correction). Is the route
   ready? What can the agent still do? Try a second failure and find both reports.
4. From [passing results](workspace.html#result), review privately. Repeat
   with Maya. Predict what she will see, then simulate a comment. Who decides
   whether her finding can wait?
5. Apply the change. Explain when another task may depend on it. Repeat
   with [a moved target](workspace.html#stale) and [an interrupted run](workspace.html#recovery).
   What is safe to do now?

### Comparing the layouts

These are design predictions. The three sketches hold the project, request
and outcome constant. C has a clickable walkthrough of the whole task.

| Test | A · Conversation | B · Task page | C · Beside the work |
| --- | --- | --- | --- |
| Compare the request and checks | Both appear in the thread until new messages arrive. | Reopen the source message to compare. | The selection stays beside the editable brief. |
| Resolve a false success report | Find the prior expectation in the thread. | Switch from checks to the run. | Compare the claim and the measured failure together. |
| Review a long change | A large diff interrupts reading. | Full width for the diff. Switch views for the checks. | Keep the target and decision beside the diff. Expand when lines wrap. |
| Use a narrow window | One familiar scroll area. | One task at a time with a clear return route. | Use B’s single page. Returning to the correct draft is the risk. |

**Try C first.** The cost of confusing an agent report with a passing check
is high. Keeping both visible is worth testing. Use the entire center for
ordinary conversations. If people repeatedly close the dock to read code,
lose the originating task or miss a pending decision, test B as the default
review view before refining the visual style.

### What the references change

[Jim Reed mapped the panels in LinkedIn’s engineering tools](https://www.behance.net/gallery/254256495/Agentic-AI-Chat)
before choosing where the conversation should go. Applying that exercise
to C exposed a conflict.

**Reproduce it.** Start in [Maya’s review](workspace.html#feedback) and
open **Changes**. At both 1440 and 360 px the diff is still available, but
Maya’s finding and the owner’s decision have disappeared. **View task #12**
followed by **Review change** restores them. This is a browser observation
from the prototype. The effect on a developer’s decision is still untested.

**Compare the revised review.** The [two-file study](direction.html) puts
C’s split view and B’s full page on the same patch. Use the upper-right
switch at 920 px or wider. Ask the owner to inspect the tests, return to
Maya’s comment and identify exactly what would change on `main`. Record
a lost finding, wrong target or forced return to the transcript before
comparing clicks. The original one-file walkthrough remains available
above for comparison.

| Moment | Keep in view | What can give up space |
| --- | --- | --- |
| [Ordinary chat](references.html#workspace) | Current session and unsent draft | Close project tools until requested. |
| [Delegate](references.html#brief) | Request, scope, owner, agent and checks | Replace the board with the brief. Keep the selected card for the return trip. |
| [Scan the board](references.html#board) | Task ID, approval stage and any blocker | Save the full history for the selected task. |
| [Inspect a failure](references.html#checks) | Expected 400, received 200 and remaining correction | Collapse passing checks and earlier tool calls. |
| [Review code](references.html#review) | Patch, target, result and open findings | Let the transcript yield first. Compare B with C before choosing a default. |
| [Return after interruption](references.html#return) | Reason, checkout and safe next action | Leave the old session folded until the owner opens it. |

Portfolio work suggests arrangements. Product documentation describes
behavior. The Figma examples use the authors’ published previews and
guides. None of these sources settles the owner review below.

## Coverage of the proposed interface

| Area | Starting example | Behavior to inspect |
| --- | --- | --- |
| 01 Workspace | [Tabs and split](workspace.html#brief) | Change tabs. Resize the divider or use its arrow keys. Double-click it to reset. |
| 02 Project | [Overview](workspace.html#overview) | Identify the branch, project folder, active task, conversation and room. |
| 03 Sessions | [Direct terminal](workspace.html#direct) | Compare Chat and Terminal on the same session. Identify its access and lack of a managed assignment. |
| 04 Kanban | [Expanded board](workspace.html#board) | Try List and Board. Approval and verified delivery are separate facts. |
| 05 Delegation | [Edit checks](workspace.html#brief), [review scope](workspace.html#scope) | Try a second status, a different positive limit and the extra case. Compare approval alone with delegation. Try the optional plan and critique. |
| 06 Monitoring | [Active run](workspace.html#working), [unavailable runner](workspace.html#unavailable) | Stop or keep working. Compare a missing observation with an actual failure. |
| 07 Verification | [Second failure](workspace.html#paused) | Find both observations and the reason there is no automatic third attempt. |
| 08 Review | [Shared excerpt](workspace.html#feedback) | Compare with private review. Check whether the open finding survives integration. |
| 09 Integration | [Applied change](workspace.html#applied) | Distinguish the working tree, a separate owner commit and [verification](workspace.html#verified). |
| 10 Inbox | [Recovery](workspace.html#recovery) | Inspect the saved checkout when the writer is unknown. Switch to the same-named sandbox folder and return. |
| 11 Configuration | [Profiles](workspace.html#config) | Compare the managed worker, provider and permissions with the direct CLI. |
| 12 Boundary states | [Empty](workspace.html#empty), [loading](workspace.html#loading), [read error](workspace.html#error) | Keep an empty project distinct from an unreadable one. Repeat at 360 px. |

### Keyboard and window size

**F8** visits a pending decision. **Esc** backs out of task detail to the
selected card or inbox, then out of the board to the active session. **Alt+G**
switches the direct session between Chat and Terminal. Browser or OS shortcuts
may take precedence. All primary actions also have visible controls.

At 1300 px and above the proposed layout uses a project tree. At 920–1299 px
it uses a rail. Below 920 px one pane fills the workspace. The **360 px**
preview narrows the application frame while keeping the study controls
outside it. Resize the whole browser to test very short or narrow windows.

## Review record

**Workspace choice pending.** Use the [owner walkthrough](../design-language/studies.md)
to compare Session, Review and Board. Record which view should open first,
which activity needs more space and where returning to the task broke down.

Test without explaining the navigation. Record the first wrong turn, the
words the participant expected to see, the consequence and the smallest
change worth retesting. Repeat with a keyboard and a narrow window.

| Scenario | What to record | Status |
| --- | --- | --- |
| S1–S2 | Can the owner predict which text, tests and permissions they confirm? | Awaiting owner review |
| S3–S4 | Can they identify the checkout, observed failure and remaining allowance? | Awaiting owner review |
| S5–S6 | Can they predict who sees what and when the change reaches the project? | Awaiting owner review |
| S7 | Can they recover the right attempt without launching another one? | Awaiting owner review |

Resolve any misunderstanding about disclosure, authority, a failed check or
a committed change before relying on this layout in the [first implementation
issue](../stable-release.md#first-implementation-issue). Record the layout
decision and any unresolved questions here.

### Limits of this study

The page uses one scripted task, two sample tabs and synthetic project data.
The ten-minute budget is illustrative. Editing wording does not generate
new tests. Configuration and the terminal are read-only examples. No model,
teammate, shell, repository or persistent store is connected. Reloading the
page discards the in-memory example. Use the [static walkthrough](../delegation-walkthrough.html)
if local scripting is disabled.

Browser checks exercise layout and navigation. Actual isolation, multiple
workers, access revocation, crash recovery and persistence need independent
[release evidence](../stable-release.md#required-evidence).
