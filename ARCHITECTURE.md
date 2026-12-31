# Magenta architecture

**Proposal for the [stable product](docs/product-specification.md) · 31 December 2026**

The project organizes the work. **The task records what the developer
wants. A run records one attempt. A result identifies the exact change
the owner can accept.** Each has a different lifetime. Closing a view,
ending an agent process and finishing a task are three distinct events.

## System boundary

Keep a single application responsible for each project's tasks and
decisions. Start by running it inside the desktop. Later, a persistent
host can run the same workflows while the desktop is disconnected.

```mermaid
flowchart TB
    D[Developer] --> UI[Desktop workspace]
    T[Invited teammate] --> R[Project room]
    UI -->|Commands and queries| A[Project workflows]
    R -->|Shared revisions and findings| A
    A -->|Plans and critiques| P[Model providers]
    A -->|Authorized assignment| W[Worker in separate checkout]
    W -->|Candidate| V[Independent check runner]
    V -->|Candidate and evidence| A
    A --> S[(Task history and decisions)]
    A -->|Owner approved change| G[Git integration]
    G --> B[Project target]
    UI -->|Private conversations| C[Chat and history]
    UI -->|Direct interactive use| L[Local CLI or terminal]
```

Only selected content crosses from private chat to a shared task. Direct
CLIs retain their own operating system access. The controlled execution
path through the worker and check runner is a proposed capability.

## Where the Alpha stands

Magenta already has most of the individual tools. The main gap is
continuity between them. For example, a checkout can still exist after
the application has lost the connection between its task and the agent
that worked on it.

| Stable test | Reuse from the current source | Boundary to complete |
| --- | --- | --- |
| S1 · Intent | [Conversations](crates/core/src/conversation.rs) can attach a folder. [Tasks](crates/core/src/project_tasks.rs) have a brief and versioned steps. | Capture reviewed text and an optional local source reference. A chat can change folders, so its current folder cannot determine an existing task's project. |
| S2 · Delegation | The [planner and reviewer](crates/application/src/project_tasks.rs) exchange text. The [launcher](crates/ui/src/app/coding_agents/launcher.rs) rechecks a build claim. | Carry the approved revision and item through launch. The [live session](crates/ui/src/app/coding_agents/session.rs) and [resume shortcut](crates/agents/src/library.rs) lack that assignment identity. |
| S3 · Separation | [Queue transitions](crates/core/src/task_queue.rs) reserve work. [Worktree setup](crates/application/src/task_queue/worktrees.rs) can recover a reservation. | A separate directory keeps edits apart. Enforcing a write boundary requires a restricted worker. [Interactive CLIs](docs/threat-model.md#user-launched-coding-agents) can access the original checkout. |
| S4 · Proof | A queue review pins a commit and stores one owner-entered test result. [Desktop wiring](crates/desktop/src/main.rs) disables built-in shell execution. | Run approved checks on a known candidate. Distinguish observed exits, human reports and agent statements. |
| S5 · Sharing | [Rooms](crates/application/src/rooms/mod.rs) enforce roles and support selected revisions and review discussions. | Link a published diff to its exact task result. Preserve the relationship when a newer result replaces it. |
| S6 · Integration | [Git review](crates/workspace/src/repository/worktrees/integration.rs) checks the proposed patch and verifies the project commit. | Check evidence and owner authority against the same candidate and target. Reconcile interrupted application before retrying. |
| S7 · Recovery | [Built-in reviews](crates/application/src/agent/recovery.rs) recover pending edits. [Session controls](crates/ui/src/app/runs/mod.rs) track live replies. | Recover a delegated attempt without a surviving tab, live process or transcript. |

## What owns each fact

| Record | Identity and authority |
| --- | --- |
| Project | A stable project ID identifies the owner's project. Its local binding names a registered root and repository. Rebinding a moved checkout requires confirmation. A path or display name alone confers no authority. |
| Task | A project, task ID and revision identify the brief, plan, critique and decision. The owner approves that revision. Portable task IDs identify shared content only. |
| Work item | One approved task has one default item or several items with prerequisites. The item version and current claim determine who can work in its checkout. |
| Run | A unique attempt belongs to one item and claim. It records the agent, approved scope, starting commit, allowed checks, status and optional session reference. A retry creates a new attempt. |
| Result | The run produces a candidate commit, diff against its base and per-check evidence. Findings refer to a published revision. Results remain attributable when superseded. |
| Integration | The owner accepts a specific result for a named target branch and commit. The recorded project commit proves completion. Git determines actual repository state. |

The inbox, session list and board read these records. A pending action
carries its origin, revision and request ID. The application validates all
three when the owner responds, regardless of which view sent the answer.
Changing focus cannot redirect a decision.

## How this fits the existing code

Keep the [eight crates](README.md#documentation-and-crate-ownership) and
introduce a headless workflow for delegated work. A local call and a future
host request must go through the same authorization and revision checks.

| Responsibility | Proposed location |
| --- | --- |
| Task transitions, run identity, allowed actions and result validity | `core`, alongside the existing task and queue rules |
| Reserve, start, stop, reconcile, submit, review and integrate | `application`, behind commands that take an actor, request ID and expected revision. Return the updated state or a reason the action was refused. |
| Durable state | `storage`. Save the item change and attempt identity together. Keep large output outside the board. Version and back up the [path-keyed board](crates/storage/src/project_tasks.rs) before migration. Preserve task histories and claims. |
| External effects | `agents` handles CLI protocols. `providers` handles model requests. `workspace` controls checkouts, restricted process execution and Git. Only the trusted application can request integration. |
| Presentation and wiring | `ui` owns layout, focus and drafts. `desktop` connects the local implementations. The application owns managed run lifetimes independently of visible windows. |

The current interactive terminal can keep using the CLI library directly.
For managed runs, place a small adapter between the application and the
CLI library. It reports structured events keyed by run ID. Terminal text
cannot authorize work or mark a check as passed.

## Execution contract

### 1. Agree on scope

Preserve the existing plan stages of **To plan → Plan review → Your
decision → Approved**. Requesting changes returns the brief and feedback
to planning. Approval records agreement on a plan. **Delegate** authorizes
execution. An explicit **Approve and delegate** action can combine the two
when the owner has reviewed both the plan and the execution scope.

The scope names the agent, work item, base commit, checkout, permitted
operations, required checks and limits. A new agent or wider access needs
a new decision. A worker cannot expand its own grant through a message,
repository instruction or handoff.

### 2. Execute and verify

```mermaid
stateDiagram-v2
    [*] --> Active
    state Active {
        [*] --> Reserved
        Reserved --> Running: Checkout ready
        Running --> Waiting: Needs owner
        Waiting --> Running: Owner answers
        Running --> Checking: Candidate recorded
        Checking --> [*]: All required checks pass
    }
    Active --> Reviewable: Verification complete
    Active --> Failed: Setup, agent or check failed
    Active --> Interrupted: Worker lost
    Active --> Stopped: Stop confirmed
    Reviewable --> [*]
    Failed --> [*]
    Interrupted --> [*]
    Stopped --> [*]
```

These are **run** states. A reviewable run leaves the **item** waiting
for the owner's decision. A failed or interrupted run keeps its evidence
and checkout. Verify that the old worker can no longer write before
reusing or reclaiming that checkout.

- Reserve the item and record the attempt before starting a process.
  A repeated submission with the same request ID returns the existing
  attempt. Reject competing claims and out-of-date item versions.
- Allow controlled execution only where the worker can be restricted to
  its approved operations. Keep the target checkout, shared Git metadata,
  approval store and unrelated credentials outside its write access.
  If enforcement is unavailable, explain the limitation and stop.
- Collect the candidate through the trusted workspace adapter. Run the
  approved checks against a clean copy of that revision with the same
  restrictions on access to the project. The owner approves at least one
  check before dispatch. An agent can suggest a different check but cannot
  replace the agreed test. Record each check definition, commit, outcome,
  exit status where available and bounded diagnostics. Missing, skipped or
  cancelled checks cannot pass. A message saying “tests passed” remains a
  report.

### 3. Integrate once

Present the current diff, evidence, outstanding findings and target.
Keep the reviewed source and target revisions fixed through approval.
If either moved, refresh the proposed change and repeat the affected
checks and review. A reviewer can request changes. Only the owner may
authorize integration.

For the local release, retain the reviewed patch workflow. Record the
decision before applying. The owner commits the result. Verify that the
target contains the reviewed change before marking it integrated or
releasing dependents. Publishing to a remote is separate.

## Failure and recovery

| Interrupted operation | Required behavior |
| --- | --- |
| Save or launch | Persist the intent before the external effect. If the outcome is unknown, inspect the claim and worker. Show uncertainty and block duplicate launch until reconciled. |
| Run or check | On local shutdown, stop managed work and retain the checkout. After a crash, inspect for a surviving worker. Offer a new authorized attempt from the last confirmed state. Never reconstruct permission grants from terminal output. |
| Apply or commit | Compare the recorded target, working tree and project history. If already committed, verify it. If applied but uncommitted, return to review. If ambiguous, preserve the files and request inspection. Never replay a patch on startup. |
| Host connection, later | A disconnected desktop cannot grant new authority. The host may finish existing authorized work. Reconnect to an authoritative snapshot and reconcile outstanding request IDs before accepting new decisions. |

## Delivery without a rewrite

**First, prove the link.** Use a disposable repository and a scripted
agent. Approve one task, claim an item, start the agent and close the
view. Reopen the task after restart. Show the exact attempt and checkout,
reject a stale claim and prove that reopening launched zero processes.
This is the first implementation milestone. It requires neither a new
dashboard nor a network service.

**Then, prove the change.** Add the restricted worker and independent
checks. Run the same fixture with a failing check, a changed target and
an interrupted apply. Exercise teammate review and two concurrent items.
Qualify the [seven scenarios](docs/product-specification.md) on the local
desktop before committing to a host rollout.

**Finally, move ownership to a persistent host.** Give each hosted project
one authority for assignments, checks and approvals. Keep private chat,
local terminal sessions and desktop preferences local. Require explicit
project enrollment and host-side credentials. An offline desktop must
never silently become a second writer.

| Event | First local release | Persistent host |
| --- | --- | --- |
| Close a tab | Work continues in the application. | Work continues on the host. |
| Quit the desktop | Checkpoint managed work. The room goes offline. | Authorized work and room access continue. Decisions wait for the owner. |
| Lose the execution machine | Reconcile local records and Git when it returns. | Show the host as unavailable. Reconcile on the host before resuming. |
| Replace a reviewed revision | Keep the old evidence for reference and require a new assessment. | Same rule, including for clients that were offline. |

Two decisions can wait until the host phase. Who operates the machine
determines responsibility for identities, secrets and backups. Where an
accepted change lands determines whether the host needs a writable target
branch, a pull request integration or a handoff to a local checkout.
The local release needs none of those remote privileges.
