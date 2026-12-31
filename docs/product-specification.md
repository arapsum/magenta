# Magenta product specification

**First stable release · Design draft · 31 December 2026**

This is the proposed destination. The [functional requirements](functional-requirements.md)
describe the current Alpha. The [release roadmap](../ROADMAP.md) covers
qualification of that build.

| Design question | Where to look |
| --- | --- |
| Who is this for, and what must work? | [People and scope](#people-and-responsibilities) and [seven release scenarios](#proposed-acceptance-criteria-for-the-local-release) |
| What is the difference between a task, a session and a run? | [Domain model](../ARCHITECTURE.md#domain-model) |
| Which component makes each decision? | [System architecture](../ARCHITECTURE.md) and [delegation contract](delegation-contract.md) |
| Where does the developer go next? | [Workspace navigation](workspace-navigation.md) and [offline walkthrough](delegation-walkthrough.html) |
| What do we build and verify first? | [Release plan](stable-release.md#first-implementation-issue) |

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

## People and responsibilities

| Participant | Problem to solve | Authority in this workflow |
| --- | --- | --- |
| Developer who owns the task | Leaving one agent to work while investigating another issue loses context. | Choose what to send, delegate, answer questions, stop work, share a revision and decide what enters the project. |
| Invited teammate | A code excerpt without the intended behavior or revision is hard to review. | Inspect the material shared with their role and discuss a particular revision. No local launch, credential, approval or integration authority. |
| Planner and independent critic | A proposal can overlook a constraint. | Exchange the selected brief, plan and feedback in separate contexts. They may recommend changes. |
| Implementation agent | A chat transcript can contain unrelated or conflicting requests. | Work from the authorized assignment in its checkout. Ask for clarification or additional access and wait when necessary. |
| Developer using chat or a CLI directly | A quick question or terminal session should take little setup. | Work without a task. Direct CLI trust is separate from delegated execution. |

The task owner and room owner may be different people. Hosting a room
grants control of membership. It cannot transfer another developer's right
to integrate. An independent check runner supplies evidence and never
votes on a change.

## Decisions and scope

| Decision | Direction | Standing |
| --- | --- | --- |
| Primary user | A developer coordinating agents and inviting teammates to review. | Chosen |
| Planning | A short brief and checks are sufficient. A planner and independent critique are optional. | Chosen |
| Delegation | Once authorized, implement and check the approved work in a separate checkout. Wait for the owner before integration. | Chosen |
| Teammate review | Show open findings and leave the integration decision with the task owner. No reviewer sign-off is required. | Chosen |
| Continuity | Ultimately, shared reviews and authorized work continue on a persistent host while the desktop is closed. | Chosen destination |
| First stable release | Save progress locally. On return, show the last reliable state and offer explicit recovery. | Proposed first step toward the host |

The first stable release should prove the entire workflow for **one
project, one delegated change and one optional reviewer**. Repeat it for
several agents without mixing up their work. A second agent can critique a
plan or review a result without inheriting the first agent's permissions.

### Choosing how to work

| Starting need | Minimum setup | End condition |
| --- | --- | --- |
| Ask or explore | A configured chat provider. Attaching a folder is optional. | An answer, or an interrupted response with a recovery action. |
| Run a local CLI directly | Installed program, selected folder and explicit trust. | The user ends the session. Its files can remain changed. No managed verification is implied. |
| Delegate a change | Local Git project with a committed base, supported restricted worker, approved scope and runnable checks. | The owner verifies integration, returns the result for another attempt or stops work. |
| Review a teammate's change | Invitation and an available room host. | A finding or reply on a shared revision, with the owner's decision still outstanding. |

An empty folder supports chat, planning and built-in edit review. Before
managed delegation, explain which prerequisite is missing and keep the
brief editable. Never initialize Git, switch execution modes, upload the
project or start a CLI as an automatic fallback.

## A day in the finished product

Suppose the owner of `hono-crud` wants an optional `limit` on `GET /tasks`.

1. **Describe the result.** Ask about the endpoint, then turn the useful
   part of that discussion into a task. Existing requests must keep working,
   `limit=2` must return the first two tasks and `limit=0` must return 400.
   Private conversation history stays out of the brief.
2. **Agree on the work.** The owner checks the brief and the three cases
   below. For this small change they skip planning. If the requirements
   are unclear, they can request a plan and independent critique first.
3. **Delegate once.** The owner sees the chosen revision, agent, starting
   commit, separate checkout, permissions and checks. They authorize
   implementation and verification. They can keep working on another task.
4. **Come back to evidence.** The task shows the diff, exact revision,
   results of the three checks and any questions. If a check failed,
   the owner sees the failure and can return the work for revision.
5. **Invite a reviewer.** A teammate sees the selected change and suggests
   documenting the error response. A replacement revision keeps the
   earlier discussion attributable to the code it addressed.
6. **Decide.** All required checks pass. The owner sees the open finding,
   decides to handle documentation separately and approves the patch.
   The finding stays open. After committing, the owner can verify the
   resulting project commit. A change to the target before approval
   requires a fresh review.

Use this same example in design reviews and release tests. Seed three
tasks in order, with IDs `a`, `b` and `c`. Start each check from that state.

| Owner-approved check | Expected observation |
| --- | --- |
| `GET /tasks` | HTTP 200, IDs `a, b, c` in the original order |
| `GET /tasks?limit=2` | HTTP 200, IDs `a, b` in that order |
| `GET /tasks?limit=0` | HTTP 400 |

For the failure trial, the last request returns 200 even though the agent
says the work is complete. Integration must stay unavailable. A second
attempt fixes it. The old result must still explain why it was rejected.

## What the developer sees

| Where | Question it answers | What belongs there |
| --- | --- | --- |
| Project | What are we working on? | Tasks, related conversations, files, changes and active agents for this project. |
| Task | What did I ask for and where does it stand? | Brief and checks, optional plan, assignments, results, feedback and the next decision. |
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
| S2 | **Control delegation.** Approve a brief and checks with zero planning requests. Repeat with a plan, critique and revision. On both paths, approval alone starts no work, stale approvals fail and duplicate confirmation starts at most one attempt. | FR-07–08, FR-10–12 |
| S3 | **Keep work separate.** Delegate two independent items in the same repository. Each has a distinct checkout. Stopping one leaves the other usable. The original checkout and branch remain unchanged during execution. | FR-09, FR-14 |
| S4 | **Show proof.** A successful agent message alongside a failing check must show a failure. The developer can inspect the exact change, which checks ran, their results and which were skipped. Replacing the change invalidates the old evidence for approval. | FR-15–16 |
| S5 | **Share deliberately.** A reviewer can comment on the shared revision, cannot integrate or see private work, and loses access to future revisions after revocation. The owner sees open findings and may proceed with passing checks. Integration never resolves findings implicitly. | FR-17–18 |
| S6 | **Keep the owner in control.** Refuse integration without owner approval for the reviewed candidate and target. Move the target and try an old approval. No patch is applied. Only a verified project commit releases dependent items. | FR-09, FR-15–16 |
| S7 | **Recover without repeating work.** Interrupt planning, execution, verification and integration in separate trials. On restart, return to the right task, show the last confirmed step and any uncertainty, and never silently rerun a tool or reapply a patch. | FR-13, FR-20 |

**Later host acceptance test.** Close the desktop during an authorized run.
With the host still online, a teammate can review a shared revision and
the agent can finish the authorized checks. Integration waits. Reconnect
from the desktop and see the same task, findings and single result.

## Release priorities

| Priority | Scope and rationale |
| --- | --- |
| Required | Pass S1–S7 on a real local project with at least one qualified execution path. The reviewer is optional per task. Supporting their participation is part of the release. |
| Preserve | Chat, comparisons, prompts, notes, history, file inspection, built-in edit review and direct CLI sessions remain independent entry points (FR-05, FR-14, FR-19, FR-22). An upgrade must preserve the user's work. |
| Later | Persistent hosting, work across machines and additional managed runtimes follow evidence that the local workflow is reliable. |
| Outside this release | Direct source editing, general team messaging, a provider marketplace and autonomous integration. |

For a new proposal, identify the person blocked, the step that fails
and the observable improvement. If it changes who can act, what data
leaves the project or what survives a restart, review the architecture
before scheduling implementation. The Alpha's accessibility, recovery,
privacy and packaging requirements continue to apply.
