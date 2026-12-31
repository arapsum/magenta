# Magenta product specification

**Design draft · 31 December 2026**

This is the proposed destination. The [functional requirements](functional-requirements.md)
describe the current Alpha. The [release roadmap](../ROADMAP.md) covers
qualification of that build. The [architecture](../ARCHITECTURE.md)
connects each proposed release test to the current code.

## The product

Magenta is a developer workspace for **delegating a software change to
agents, reviewing the result with people and deciding what ships**.
The primary user is one developer responsible for a project. They can
work alone and invite a teammate when another opinion matters.

The test of the product is what happens when the developer comes back.
From the task they should be able to tell what they asked for, who worked
on it, exactly what changed, which checks ran, what remains uncertain and
what decision is theirs. They should be able to do that without finding an
old tab or reading a terminal transcript.

## Decisions and scope

| Decision | Direction | Standing |
| --- | --- | --- |
| Primary user | A developer coordinating agents and inviting teammates to review. | Chosen |
| Delegation | Once authorized, implement and check the approved work in a separate checkout. Wait for the owner before integration. | Chosen |
| Continuity | Ultimately, shared reviews and authorized work continue on a persistent host while the desktop is closed. | Chosen destination |
| First stable release | Save progress locally. On return, show the last reliable state and offer explicit recovery. | Recommended first step |

The first stable release should prove the entire workflow for **one
project, one delegated change and one optional reviewer**. Repeat it for
several agents without mixing up their work. A second agent can critique a
plan or review a result without inheriting the first agent's permissions.

## A day in the finished product

Suppose the owner of `hono-crud` wants an optional `limit` on `GET /tasks`.

1. **Describe the result.** Ask about the endpoint, then turn the useful
   part of that discussion into a task. Existing requests must keep working,
   `limit=2` must return at most two tasks and `limit=0` must return 400.
   Private conversation history stays out of the brief.
2. **Agree on the work.** A planner proposes a change. A reviewer spots
   that the behavior for a missing limit is unclear. The owner corrects
   the plan and reviews the revised checks.
3. **Delegate once.** The owner sees the plan revision, agent, starting
   commit, separate checkout, permissions and checks. They authorize
   implementation and verification. They can keep working on another task.
4. **Come back to evidence.** The task shows the diff, exact revision,
   results of the three checks and any questions. If a check failed,
   the owner sees the failure and can return the work for revision.
5. **Invite a reviewer.** A teammate sees the selected change and comments
   on validation. A replacement revision keeps the earlier discussion
   attributable to the code it addressed.
6. **Decide.** The owner reviews the current evidence, accepts or returns
   the change, and can see the resulting project commit after integration.
   A change to the target in the meantime requires a fresh review.

## What the developer sees

| Where | Question it answers | What belongs there |
| --- | --- | --- |
| Project | What are we working on? | Tasks, related conversations, files, changes and active agents for this project. |
| Task | What did I ask for and where does it stand? | Brief, plan revisions, assignments, results, feedback and the next decision. |
| Session | What is this agent doing? | Live conversation or terminal, working folder, activity, questions and stop controls. |
| Review inbox | What needs me across projects? | Pending decisions and recovery actions that open the exact work concerned. |

These are views of the same work. For example, a permission request
answered from a session must also disappear from the inbox. The Kanban
board summarizes tasks. It must never become a second place to approve
the same decision independently.

Simple requests stay simple. A question can end with an answer. A developer
can inspect a folder without Git or run an interactive CLI without creating
a task. Those paths must identify their actual access and guarantees.

## Proposed acceptance criteria for the local release

Each row is a release test. The references point to existing Alpha
capabilities to reuse. They do not imply the complete test passes today.

| ID | Requirement and observable pass condition | Alpha references |
| --- | --- | --- |
| S1 | **Capture intent.** Start a private question without a project. Create a task from selected text. Inspect the saved brief and verify that Magenta added no unrelated messages, files or account details. | FR-01–04, FR-06, FR-21 |
| S2 | **Control delegation.** Save and critique a plan, then revise it. An old approval cannot launch the new revision. Reviewing the plan alone starts no implementation. One confirmed delegation starts at most one attempt. | FR-07–08, FR-10–12 |
| S3 | **Keep work separate.** Delegate two independent items in the same repository. Each has a distinct checkout. Stopping one leaves the other usable. The original checkout and branch remain unchanged during execution. | FR-09, FR-14 |
| S4 | **Show proof.** A successful agent message alongside a failing check must show a failure. The developer can inspect the exact change, which checks ran, their results and which were skipped. Replacing the change invalidates the old evidence for approval. | FR-15–16 |
| S5 | **Share deliberately.** Invite a reviewer to a selected change. They can comment, cannot integrate it, and cannot see unrelated private work. A revoked reviewer cannot fetch a later revision. | FR-17–18 |
| S6 | **Keep the owner in control.** Refuse integration without owner approval for the reviewed candidate and target. Move the target and try an old approval. No patch is applied. Only a verified project commit releases dependent items. | FR-09, FR-15–16 |
| S7 | **Recover without repeating work.** Interrupt planning, execution, verification and integration in separate trials. On restart, return to the right task, show the last confirmed step and any uncertainty, and never silently rerun a tool or reapply a patch. | FR-13, FR-20 |

**Later host acceptance test.** Close the desktop during an authorized run.
With the host still online, a teammate can review a shared revision and
the agent can finish the authorized checks. Integration waits. Reconnect
from the desktop and see the same task, findings and single result.

## Where to draw the line

Keep ordinary chat, comparisons, saved prompts, notes and history useful
in their own right (FR-05, FR-19, FR-22). Their expansion can wait while
the delegation workflow is incomplete. Direct source editing, general
team messaging, a hosted provider marketplace and autonomous integration
are outside this proposed release.

For a new proposal, identify the person blocked, the step that fails
and the observable improvement. If it changes who can act, what data
leaves the project or what survives a restart, review the architecture
before scheduling implementation. The Alpha's accessibility, recovery,
privacy and packaging requirements continue to apply.
