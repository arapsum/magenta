# First stable release plan

**Proposed scope · Local desktop.** The release promise is that a developer
can delegate a bounded change, recover the work, inspect independent checks,
invite a reviewer and control integration. The [product specification](product-specification.md)
defines success. The [Alpha roadmap](../ROADMAP.md) continues to govern
the experimental build. Qualification of the stable release is pending.

## Delivery order

First review the [workspace wireframes](wireframes/README.md) against the
Hono example. In parallel, establish the [native submission baseline](performance-checks.md#first-investigation)
on the Alpha. Use a delayed project to verify the pending prompt design
before adopting it. Then test the riskiest implementation assumption. Can Magenta
reconnect a saved task to the right attempt and checkout after the window
that launched it is gone? Prove that before connecting a real worker.

| Order | Deliverable | Depends on | Exit demonstration |
| --- | --- | --- | --- |
| 0 | Interface architecture and wireframes | Product decisions | Compare three layouts. Have the owner find a failed check, a private review and an interrupted task. Record the preferred layout and unresolved issues before implementation. |
| 1 | Recover one delegated attempt | 0, existing board and queue | Restart Magenta during a scripted assignment, identify the exact task, attempt and checkout, and launch zero workers during recovery. |
| 2 | Approve a brief with or without planning | 1 | Create a task from a selection. Edit and confirm suggested checks with zero planning requests. In a second trial, interrupt assisted review and retry only the missing critique. |
| 3 | Isolate changes and observe checks | 1 | Run the Hono case in a disposable checkout. Detect the false success report. Reject unavailable isolation and prove that a test edit cannot replace an approved check. |
| 4 | Complete one real change locally | 2 and 3 | Qualify one managed agent. Observe one automatic correction and a full rerun, then verify the owner's project commit. Prove a second failure pauses work and a moved target prevents apply. |
| 5 | Review with another person and coordinate concurrent work | 4 | Share a selected revision. Integrate with one open suggestion, preserve the discussion and verify access after revocation. Repeat with two independent items and a dependent item. |
| 6 | Qualify the release candidate | 1–5 | Pass the scenario and quality checks below on the same candidate. Record remaining limitations and rehearse rollback. |

Steps 2 and 3 can proceed independently against the same recorded run
identity. Keep experimental worker access confined to disposable projects
until the execution boundary is demonstrated.

## First implementation issue

**Reopen the exact assignment after interruption.** A developer leaves
one task running, works on something else and loses the application.
On restart, opening that task must tell them what happened and which
checkout to inspect, even if the CLI no longer has session history.

1. Use two temporary repositories with the same folder name and local task
   number. Seed an approved task in each. Record both initial Git states.
2. Persist the original project binding, task revision, item version,
   claim, delegation, attempt and request receipt. Start one scripted
   worker in the first checkout. Submit the same request twice.
3. Close the view, change the selected project and interrupt the app.
   Restart with the last worker status unknown. Reopen from the inbox.
4. Assert one total launch, zero launches after restart, unchanged target
   branches and project files, and no reassignment by folder name.
   Keep retry blocked until the old worker is confirmed stopped.
5. Reclaim the item, deliver the previous worker's delayed completion and
   verify that it cannot change the new item. Repeat with the board save
   failing before launch. The failed reservation must start zero workers.

Limit this issue to the domain, task store, application workflow and
one existing task or inbox view. Use a fake worker. Leave real execution,
new navigation, network services and provider credentials out of this issue.

## Required evidence

Each row names existing tests to extend. A passing Alpha test alone
does not establish the proposed behavior.

| Scenario | Verification on the release candidate | Starting point |
| --- | --- | --- |
| S1 · Intent | Suggest checks from the request and existing tests, edit an expectation and compare the saved definitions with the confirmed set. Verify the no-matching-test case. Assert unrelated content is absent and cancellation preserves the draft. | [Task UI](../crates/ui/test/app/project_tasks.rs) |
| S2 · Authorization | Record call counts on the short and assisted paths. Reject stale versions, duplicate launches and consent inherited from an import. | [Assignments](../crates/application/test/project_tasks.rs), [task persistence](../crates/storage/test/project_tasks.rs) |
| S3 · Separation | Record both checkout identities and before/after target HEAD, index and tracked files. Stop one agent. The other continues and both remain outside the target. | [Queue](../crates/application/test/task_queue.rs), [worktrees](../crates/workspace/test/worktrees.rs) |
| S4 · Proof | Deliver the first 2/3 report concurrently and replay it. Verify one correction, distinct candidates and a fresh 3/3 report. Repeat with a second failure and assert zero further launches. Skipped, missing, cancelled and mismatched reports can trigger neither a correction nor a pass. | [Delivery status](../crates/ui/test/app/kanban_delivery.rs), [queue rules](../crates/core/test/task_queue.rs) |
| S5 · Review | Finish privately and assert zero room publications. With separate owner and reviewer profiles, compare shared content to the preview, revoke access and attempt a fresh read. Confirm open feedback survives integration. | [Project rooms](../crates/ui/test/app/project_rooms.rs) |
| S6 · Integration | Change the target between review and apply. Assert zero target writes. Restore a valid review with passing checks, apply once, commit separately and verify before unlocking dependents. | [Integration](../crates/application/test/task_queue.rs) |
| S7 · Recovery | Interrupt at each save, launch, check, apply and commit boundary. Reopen with the last confirmed state and zero silent repeats. Test a failed save after a successful effect. | [Recovery](../crates/application/test/recovery.rs), [inbox](../crates/ui/test/app/review_inbox.rs) |

## Extensibility evidence

For [AR-01](../ARCHITECTURE.md#ar-01-extensibility) and NFR-23, attach
three results to the release candidate. The existing ports are enough to
exercise this requirement.

1. **Check dependencies.** Inspect `cargo metadata --locked --no-deps --format-version 1`.
   Excluding development dependencies, `core` must depend on no other
   workspace crate and `application` only on `core`.
2. **Swap an adapter.** Run the same [chat stream contract](../crates/providers/test/contract.rs)
   against the [demo provider](../crates/providers/test/demo/mod.rs) and
   the [Anthropic adapter with scripted HTTP](../crates/providers/test/anthropic.rs).
   Verify ordered output and a single terminal outcome for success and
   failure. Record which bindings changed. The use case and domain rules
   stay unchanged.
3. **Remove an integration.** Keep the selected chat provider available.
   Register a test CLI profile. Repeat the [project submission trial](performance-checks.md#test-sequence)
   with its executable present and then unavailable. Require zero CLI
   launches on Send and the same NFR-01 limits. After restart, reopen a
   saved task from that project within NFR-12's recovery budget. Its
   confirmed content and history must survive. An explicit request for
   the missing agent must preserve the draft and start no replacement.

## Release decision

Evaluate the [non-functional requirements](non-functional-requirements.md)
alongside S1–S7. Record a pass, failure or missing evidence for each ID on
the candidate. A failed or unverified required row blocks qualification.
Record target misses with a follow-up and keep live provider observations
separate from the controlled results.

Use a disposable profile and repository. Record the build and package
identifier, machine, display backend, scenario, expected and observed
outcome, evidence location and unresolved defects. Use synthetic data in
automation and review any shared logs for private content.

| Area | Proposed pass condition |
| --- | --- |
| Safety and recovery | No unauthorized launch, duplicate apply, private disclosure, lost work or false pass in the scenario trials. An unavailable worker leaves a clear explanation and a usable brief. |
| Upgrade | Restore a backup in a separate profile. Compare projects, histories, claims, pending reviews and manual reports. Unreadable or newer data stays untouched. |
| Responsiveness | Attach [native results](performance-checks.md#recording-a-release-result) for NFR-01–11. Verify visible receipt while project preparation is deliberately held. Include cancellation and two concurrent streams. |
| Access | Complete the [navigation review](workspace-navigation.md#review-with-a-developer) by keyboard at 360 px and desktop width in both themes. Announce status changes, preserve focus after resize and verify reduced motion. |
| Regression and packaging | Pass [CI](../.github/workflows/ci.yml), preserve the [Alpha exit criteria](../ROADMAP.md#alpha-exit-criteria) and follow the [package rehearsal](releasing.md#rehearse-installation-and-rollback) on Ubuntu 24.04 Wayland and X11. |

Keep the build experimental while a required scenario lacks evidence or
a release blocker remains. A walkthrough screenshot is evidence of a
design review only. Actual execution requires candidate results.

## After the local release

Decide who operates the persistent host and where an accepted change
lands. Then repeat the same tests with the desktop disconnected, host
restart, expired access and two clients submitting the same decision.
The host must continue only previously authorized work. A disconnected
client must never take over integration.
