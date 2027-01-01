# Magenta non-functional requirements

**First stable release · Local desktop · Proposed 1 January 2027**

**When I press Enter in a project, I can immediately tell that Magenta
received my prompt.** The first visible acknowledgement should
arrive within **100 ms for at least 95% of submissions**. A developer
should never have to press Enter again to find out whether it worked.

The [functional requirements](functional-requirements.md) describe the
Alpha. These requirements define how well the [proposed product](product-specification.md)
must work. The owner prioritised the wait after Enter on small and medium
projects. [AR-01](../ARCHITECTURE.md#ar-01-extensibility) establishes
extensibility as a requirement. NFR-23 defines its release test.
The numerical limits and fixture sizes below are proposed engineering
budgets. Native measurements are pending.

## How to decide whether a build passes

- **Required** rows are proposed release gates. A missing measurement is
  unverified. A misdirected decision, disclosure or lost saved change fails the
  trial even if every timing passes. Never relax an access or durability
  check to meet a time limit.
- **Targets** guide tuning and require a recorded baseline. Review a miss
  against the reference workload before making it a release gate. **p95**
  means at least 95% of attempts meet the limit in each test condition.
- **Observe** the parts controlled by the network, model, external CLI or
  human. Include them in total user wait. Separate them when attributing
  a delay. There is no guaranteed live model completion time.
- Use the [native measurement protocol](performance-checks.md) for timing
  and resource trials. Test a plain chat, an empty non-Git folder and
  projects with 1,000 and 10,000 source files. Keep first use and repeat
  use separate. Include two other active runs.

## 1. Sending a prompt

Applies to ordinary chat and built-in project turns (FR-01–04, FR-13–14,
FR-20). The user experiences one wait. Measure its stages separately.

| ID | Required result | How to challenge it |
| --- | --- | --- |
| NFR-01 · Visible receipt | From Enter or Send to the first presented frame acknowledging **that prompt**, p95 ≤ 100 ms and every sample ≤ 250 ms. Aim for a median ≤ 50 ms. Show the prompt once in its conversation with a readable pending state, the selected project when attached and a Stop action. Announce the state to assistive technology. | Hold project preparation for five seconds. The receipt still appears. A disabled button, generic spinner, queued callback or internal state change alone cannot pass. |
| NFR-02 · No silent or duplicate submission | An invalid submission with a nonempty draft explains the blocker within the same visibility budget. Repeated Enter or a click during preparation creates at most one turn and one initial generation request. If preparation fails, keep the original text, attachments, project and selection available for correction. | Hold the Enter key, change focus, fail the save and retry. Check the originating tab, count requests and verify the retry cannot target a different project. |
| NFR-03 · Local preparation | From input to dispatch of the answer request, p95 ≤ 250 ms in plain chat or an empty folder. In a populated project allow ≤ 500 ms on repeat use and ≤ 1 s on first use. Keep full indexing and optional model downloads off the submission path. Validate required inputs and save the turn before dispatch. | Hold the optional index refresh. Surface reduced retrieval when relevant. Remove an explicitly attached file in a separate trial. Explain the failure and send nothing. |
| NFR-04 · Useful output | With a scripted first answer or tool event 250 ms after dispatch, show it within 1 s of input at p95. Allow 1.5 s on first use of a populated project. From receipt of displayable data to visible update, p95 ≤ 100 ms throughout streaming. Preserve ordering and the complete final text. | Run a text-first reply and a tool-first reply. A title, connection event, timer or generic “Thinking” label cannot count as useful output. Measure first answer text separately. |
| NFR-05 · Explain waits | By 1 s of waiting, show the actual phase, such as preparing files, waiting for the provider or running a named tool. After 10 s without progress, show elapsed time, the last confirmed step and the available action. Keep other work accessible. | Delay each stage separately, then disconnect. Never claim that a request reached the provider without evidence. Show a detected failure and recovery action within 1 s. |
| NFR-06 · Stop | Acknowledge Stop within NFR-01's timing limits, including during preparation. Once accepted, prevent further dispatches and new tool starts for that turn. Request cancellation of active work within 1 s. Preserve partial output and identify any uncertain outcome. | Stop before dispatch, during streaming and during a tool. Deliver a late event. The stopped attempt cannot resume or update its replacement. Show **Stopping** until confirmed, or **Status unknown** if confirmation is lost. |

A pending prompt signifies **local receipt**. Saving, contacting a provider,
executing a tool and applying files each require separate evidence. If a
fast reply is already available, the visible prompt and reply can satisfy
receipt in one frame. Never add a delay to display an intermediate state.

## 2. Working across a project

| ID | Level | Acceptance on the reference desktop |
| --- | --- | --- |
| NFR-07 · Interaction | Required | During two active streams, keystroke to visible draft edit p95 ≤ 50 ms. Switching between open sessions, the terminal and the task board shows the selected content p95 ≤ 200 ms. Preserve each draft, caret and scroll position. Zero misdirected keystrokes. |
| NFR-08 · Startup and lookup | Target | Launch to a usable local composer or setup screen p95 ≤ 2 s. With 5,000 chats, show the first matching history results p95 ≤ 300 ms. In the medium project, show the first matching filename p95 ≤ 500 ms. |
| NFR-09 · Resource use | Target | Idle desktop uses ≤ 512 MiB proportional memory and averages ≤ 1% of one CPU core. During the one-hour project trial, desktop memory peaks at ≤ 2 GiB and returns within 100 MiB of the warmed baseline after closing the work. Report child processes separately. |
| NFR-10 · Overload | Required | Opening an oversized file or diff, receiving a long reply or flooding terminal output cannot crash the app, delay Stop beyond NFR-06 or silently truncate review evidence. Bound each preview and queue. Identify omitted content and keep incomplete evidence from authorising integration. |
| NFR-11 · Concurrent state | Required | With two assignments and one reviewer, each pending decision refers to the correct origin. A recorded local change reaches every visible projection within 1 s, including a folded project's attention indicator. A second response to a consumed request has no effect. |

## 3. Reliability, safety and privacy

All rows are **required**. Run the [release scenarios](stable-release.md#required-evidence)
with synthetic data, including the failure cases. Each trial must preserve
the [delegation contract](delegation-contract.md).

| ID | Acceptance condition | Evidence |
| --- | --- | --- |
| NFR-12 · Durability | Preserve every confirmed save on process termination. After restart show the last confirmed step and correct checkout within 5 s of reaching the workspace. Block replacement work until any previous writer is confirmed stopped. No automatic repeat of a tool, launch, patch or commit. | S2, S6, S7. Interrupt before and after durable writes and external effects. Inject disk-full and failed-save errors. Compare receipts, files and process counts. |
| NFR-13 · Degraded operation | With network, provider or room host unavailable, saved local history, files, drafts in the open app and review evidence remain usable. Mark remote data stale or unavailable. Retry requires a deliberate action and retains the original destination. | FR-01–04, S5, S7. Disconnect before and after dispatch. Reconnect with a delayed response and verify zero silent reroutes, resubmissions or new grants. |
| NFR-14 · Isolation and authority | Zero unauthorised reads, writes, launches or approvals. A managed worker stays inside its grant. Refuse unavailable isolation. A direct CLI discloses the user's OS access. Only the owner may apply the checked candidate to the reviewed target. | S2–S6. Use same-named roots, protected paths, a stale claim, a moved target, a forged success and a revoked reviewer. Verify the unaffected checkout, check definitions and Git state. |
| NFR-15 · Confidentiality | Send only context allowed for the selected destination. Share only the previewed revision with the authorised audience. Temporary conversations leave no Magenta history or recovery entry after disposal. No automatic telemetry or diagnostic uploads. | FR-17–21, S1, S5. Seed unique synthetic markers in private, shared and excluded data. Inspect provider requests, room reads, exports, diagnostic output and reopened history. |
| NFR-16 · Bounded execution | A delegation cannot exceed its approved time, tool, output or correction limits. A timeout or missing check never counts as a pass or triggers correction. A completed failure can consume the single correction once. | S3–S4. Exhaust each limit and replay a failed report. Verify no additional execution, a visible reason and preserved evidence. |

The [threat model](threat-model.md) defines the Alpha trust boundaries.
These guarantees apply to Magenta-controlled operations. A direct CLI
can act with the user's privileges. A recipient may retain an earlier
copy. Local deletion cannot determine a provider's retention policy.

## 4. Usability and operability

| ID | Level | Acceptance condition |
| --- | --- | --- |
| NFR-17 · Accessible interaction | Required | Complete sending, stopping, switching tasks, inspecting a failure and returning to a draft with the keyboard and screen reader. Every control has an accessible name. Announce receipt, error and pending decisions once per transition. Focus stays visible and returns to the originating action. |
| NFR-18 · Display and input | Required | At 360 and 1,440 logical pixels, check both themes, 100%, 150% and 200% scaling, reduced motion, IME composition and long labels. No unreachable primary action. Minimum text contrast 4.5∶1 and essential control and focus contrast 3∶1. State is readable without colour. |
| NFR-19 · Comprehension | Target | In the [returning-to-work exercise](design-language/studies.md#returning-to-work), at least four of five developers independently find the right session, recover their draft and distinguish an ongoing correction from an interrupted worker. Record wrong turns and any unsafe decisions. |
| NFR-20 · Diagnostics | Required | For each scripted slow or failed turn, identify the last confirmed stage and distinguish local preparation, provider wait and rendering. Zero prompt text, file contents, paths, keys, account details or stable session identifiers in timing records or shareable diagnostics. Preview any export. |
| NFR-21 · Compatibility and rollback | Required | Install, upgrade, restart and rehearse rollback on Ubuntu 24.04 Wayland and X11. Restore a matching backup in a separate profile. Preserve saved work and leave newer or unreadable data untouched. Verify room access before reopening a restored room. |
| NFR-22 · Maintainability | Required | Reproduce submission delays, cancellation races and S1–S7 with deterministic adapters without live credentials. Run the [workspace checks](../.github/workflows/ci.yml) and adapter contract tests on the same revision. Repeat qualification separately on the real supported execution path. |
| NFR-23 · Extensibility | Required | Under [AR-01](../ARCHITECTURE.md#ar-01-extensibility), substitute a second implementation of an existing port without editing domain rules or application workflows. Both pass the same contract tests. Disable an optional integration and verify that ordinary chat and recovery still work within their budgets. Record [release evidence](stable-release.md#extensibility-evidence). |

Use [WCAG2ICT](https://www.w3.org/TR/wcag2ict-22/) when applying the
[design standard](design-language/README.md) to native controls. Review
diagnostic fields against [OWASP’s logging exclusions](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html#data-to-exclude).

## Release boundary

The local release assumes the desktop is running for live collaboration.
It promises recovery after interruption. Persistent availability while
the desktop is closed belongs to the [later host](../ARCHITECTURE.md#delivery-without-a-rewrite).
Set host uptime, backup loss limits and service restoration targets once
hosting responsibility is agreed. Review these requirements whenever
the execution boundary, supported project size or owner workflow changes.
