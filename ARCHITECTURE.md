# Magenta architecture

**Architecture for the [stable product](docs/product-specification.md) · 1 January 2027**

[AR-01](#ar-01-extensibility) is accepted. The remaining design describes
the proposed local release and the path to a persistent host.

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

## AR-01 Extensibility

**Accepted · 1 January 2027.** Magenta must support new implementations
of existing capabilities without changing domain rules or the application
workflows that use them. Use hexagonal architecture (ports and adapters)
to keep those boundaries explicit.

1. **Define the contract inside Magenta.** A port describes one capability
   in terms of its inputs, results, failures and cancellation behaviour.
   Keep vendor types, protocol details and credentials in adapters.
   Within the workspace, `core` has no production dependencies on other
   crates and `application` depends only on `core`. The desktop selects
   concrete adapters. Tests can supply substitutes.
2. **Use the smallest extension that works.** Prefer data for reusable
   content and an existing protocol for a compatible agent. A new adapter
   can add configuration and wiring. A new permission, data destination
   or domain operation needs explicit review of its scope and consequences.
3. **Keep authority in the application.** An integration may supply a
   suggestion or observation. Magenta validates its origin, project,
   revision and scope before acting. Only the trusted runner supplies
   managed check evidence. Owner approval, integration and recovery follow
   the [delegation contract](docs/delegation-contract.md) for every adapter.
4. **Make optional integrations removable.** Ordinary Send must never
   discover, start or wait for unrelated integrations. A failed or disabled
   integration leaves existing work readable. If an action requires it,
   explain what is unavailable and preserve the draft. Never switch
   providers, widen permissions or replay an action as a fallback.

The [extension study](docs/extension-study.md) records the alternatives.
The first release can meet this requirement with bundled adapters and
existing protocols. A public SDK, executable plugin loader or marketplace
would require a separate decision. Verify [NFR-23](docs/non-functional-requirements.md#4-usability-and-operability)
using the [release checks](docs/stable-release.md#extensibility-evidence).

## Where the Alpha stands

Magenta already has most of the individual tools. The main gap is
continuity between them. For example, a checkout can still exist after
the application has lost the connection between its task and the agent
that worked on it.

| Stable test | Reuse from the current source | Boundary to complete |
| --- | --- | --- |
| S1 · Intent | [Conversations](crates/core/src/conversation.rs) can attach a folder. [Tasks](crates/core/src/project_tasks.rs) have a brief and versioned steps. | Suggest editable checks from the request and selected project's tests. Bind confirmed checks to the saved revision independently of the chat's current folder. |
| S2 · Delegation | The [planner and reviewer](crates/application/src/project_tasks.rs) exchange text. The [launcher](crates/ui/src/app/coding_agents/launcher.rs) rechecks a build claim. | Carry the approved revision and item through launch. The [live session](crates/ui/src/app/coding_agents/session.rs) and [resume shortcut](crates/agents/src/library.rs) lack that assignment identity. |
| S3 · Separation | [Queue transitions](crates/core/src/task_queue.rs) reserve work. [Worktree setup](crates/application/src/task_queue/worktrees.rs) can recover a reservation. | A separate directory keeps edits apart. Enforcing a write boundary requires a restricted worker. [Interactive CLIs](docs/threat-model.md#user-launched-coding-agents) can access the original checkout. |
| S4 · Proof | A queue review pins a commit and stores one owner-entered test result. [Desktop wiring](crates/desktop/src/main.rs) disables built-in shell execution. | Run approved checks on a known candidate. Distinguish observed exits, human reports and agent statements. |
| S5 · Sharing | [Rooms](crates/application/src/rooms/mod.rs) enforce roles and support selected revisions and review discussions. | Link a published diff to its exact task result. Preserve the relationship when a newer result replaces it. |
| S6 · Integration | [Git review](crates/workspace/src/repository/worktrees/integration.rs) checks the proposed patch and verifies the project commit. | Check evidence and owner authority against the same candidate and target. Reconcile interrupted application before retrying. |
| S7 · Recovery | [Built-in reviews](crates/application/src/agent/recovery.rs) recover pending edits. [Session controls](crates/ui/src/app/runs/mod.rs) track live replies. | Recover a delegated attempt without a surviving tab, live process or transcript. |

## Domain model

The following relationships apply to managed work. Each line starts at
one parent. A task always has a revision. A run can end before it produces
a candidate. Check observations and review findings can be numerous.

```mermaid
erDiagram
    direction LR
    Project ||--o{ Task : owns
    Task ||--|{ Revision : records
    Revision ||--o{ Item : defines
    Item ||--o{ Claim : has
```

The claim ties a particular checkout to its attempts. The delegation
records exactly what the owner permitted there. Only the current claim
can submit a result for review.

```mermaid
erDiagram
    direction LR
    Claim ||--o{ Delegation : scopes
    Delegation ||--|{ Run : authorizes
    Run ||--o| Result : produces
    Result ||--o{ Check : records
    Result ||--o{ Finding : receives
    Result ||--o| Integration : enters
```

This is a model of facts and lifetimes. Storage can keep related records
together. The execution contract below defines when transitions are legal.

| Record | Identity and authority |
| --- | --- |
| Project | A stable project ID identifies the owner's project. Its local binding names a registered root and repository. Rebinding a moved checkout requires confirmation. A path or display name alone confers no authority. |
| Task and revision | The project and local task ID identify the task. Each immutable revision fixes the brief, required checks and any plan and critique. An owner decision names the exact revision. A portable task ID identifies shared content only. |
| Work item | Use one implicit item for a single change. For a split task, each item has its own version, instructions, checks and prerequisites in the same revision. Reject cycles and claims with unfinished prerequisites. |
| Claim | A reservation identifies one item version, starting commit, checkout and branch. Only one claim can be active for an item. No two active claims can own the same checkout or branch. Reclaiming retires the claim ID. |
| Delegation | One owner authorization fixes the claim, revision, agent, inputs, checks and limits. Its ID covers the initial run and at most one linked correction. Both share the original limits. |
| Run | An attempt has its own ID, delegation, status and evidence. A correction also identifies the failed run. Only one worker may write through the claim at a time. |
| Result and checks | One submitted candidate fixes the base, tip and diff. Each check observation identifies its definition, candidate, outcome and source. A failed candidate remains inspectable. A new attempt cannot reuse an earlier pass. |
| Finding | A room, publication ID, candidate and thread identify a review discussion. Findings retain their original source lines and resolution state. Older feedback stays separate from current findings. |
| Integration | An owner decision names the result, target branch and expected target commit. An item can record at most one verified integration. Git supplies the actual project commit. |

A **session** is a conversation or process through which someone can work.
It may be used without a task. A run can link to a session, but a session ID
alone cannot identify or resume an assignment. Deleting a source chat
removes its navigation link and leaves the deliberately saved brief intact.

The inbox, session list and board read these records. A pending action
carries its origin, revision and request ID. The application validates all
three when the owner responds, regardless of which view sent the answer.
Changing focus cannot redirect a decision.

### Rules for changing work

| Change | What survives | What must be renewed |
| --- | --- | --- |
| Edit the brief, selected plan or required checks | The task ID, past revisions, decisions and results | Create a new revision. Old approvals and pending launches cannot apply. Stop or reconcile an active attempt before replacing its assignment. |
| Correct a failed check within scope | The approved revision, item, eligible claim and remaining limits | Consume the delegation's one correction and start a distinct run linked to the first. Preserve both results. Further attempts require an owner decision. |
| Reclaim a checkout | The old branch, files and history | Retire the claim after verifying the worker has stopped. A late reply cannot update the replacement claim. |
| Replace a candidate or move the target | Prior evidence, findings and their original commit references | Revalidate the proposed change against the new base, rerun checks and request fresh integration approval. |
| Add or reopen a finding | The candidate and check results | Refresh the owner's view of outstanding findings. Reviewers have no veto. Integration leaves findings open. |

An item becomes integrated only after the committed result is verified.
The task is complete when its current revision has at least one item and
every item is integrated. Revising requirements after delivery creates
follow-up work and preserves the earlier delivery record.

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
The [delegation contract](docs/delegation-contract.md) proposes qualifying
the built-in agent first. A managed CLI adapter would have to meet the
same isolation and recovery tests. Terminal text cannot authorize work
or mark a check as passed.

### Project submission and latency

The desktop owns [visible receipt](docs/non-functional-requirements.md#1-sending-a-prompt).
Bind the pending prompt, project and cancellation to the originating
session before scheduling file, database or provider work. Replace that
same pending entry when the durable turn arrives. On failure, preserve
the input for correction. A pending entry grants no tool access.

The application must validate project access and explicit context,
persist the turn and prepare any required review before sending.
Move optional index refresh off the submission path. Recheck the selected
project and authorization before using cached context. Prevent late
results from resuming a cancelled request. [Measure these boundaries](docs/performance-checks.md#clocks-and-evidence)
independently of provider activity.

## Execution contract

### 1. Agree on scope

Both paths lead to the same revision approval. For the proposed release,
rename the first board column from **To plan** to **Brief**.

| Path | Saved stages | Owner action |
| --- | --- | --- |
| Short brief | Brief → Approved | Confirm the brief and checks. No planner or critic request is made. |
| Assisted planning | Brief → Plan review → Your decision → Approved | Ask for planning and critique. Accept that revision or return to Brief with feedback. Retry only a failed stage. |

The current [task transitions](crates/core/src/project_tasks.rs) require
a critique before approval. Add an explicit brief approval transition.
Never invent a plan or synthetic critique for the short path. Once assisted
planning starts, abandoning a pending proposal requires an explicit return
to the brief. Late completions belong to the retired request.

Approval records agreement on the revision. **Delegate** authorizes
execution. **Approve and delegate** can combine those decisions when
the owner has reviewed the revision and execution scope. Both paths
require separate owner approval for integration.

The scope names the agent, work item, base commit, checkout, permitted
operations, confirmed checks, one correction and shared limits. A new
agent or wider access needs a new decision. A worker cannot expand its
own grant through a message, repository instruction or handoff.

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

An observed check failure ends the first run. Only the application can
reserve [one correction](docs/delegation-contract.md#one-correction-per-delegation)
under the same delegation. The correction has its own terminal state.
If it fails, surface both reports in the inbox and wait for the owner.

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
checks and review. A reviewer can request changes. Open findings are
visible and advisory. Failed or missing required checks block integration
even when all reviewers agree. Only the owner may authorize integration.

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
