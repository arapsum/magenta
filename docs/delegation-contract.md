# Delegation contract

**Proposed local release design.** This specifies the boundary between
the [domain model](../ARCHITECTURE.md#domain-model), desktop and workers.
The [Alpha threat model](threat-model.md) describes the existing limits.

## The first execution path

Start with the built-in agent. Magenta already mediates its file tools
and can withhold commands. Qualifying it still requires a new way to
materialize and test an isolated candidate. The first proof should use
a scripted agent with no live account.

Keep direct Codex, Oh My Pi and terminal sessions available. Mark them
**Direct** and disclose that they run with the user's access. A working
folder, an ACP connection or an agent's read-only setting alone does not
qualify a CLI for **Managed** execution.

## Commands and outcomes

These are application operations, independent of any network protocol.
Resolve the actor from the local owner context or authenticated room
membership. Each change names its project, target record, expected version
and a unique request ID. The UI cannot supply its own privileges.

| Operation | Required input and authority | Durable outcome or refusal |
| --- | --- | --- |
| Suggest checks · S1 | Use the selected request and readable test definitions in the chosen project. | Show editable suggestions with their sources. Discovery runs no tests and approves no work. |
| Save brief · S1 | Owner selects a project and reviews the exact text and checks. | Create a revision and optional local source link. Saving never invokes a model. |
| Plan or critique · S2 | Owner chooses assisted planning and its inputs. | Save each complete response against the requested revision before advancing. A stale or cancelled response cannot advance the board. |
| Approve revision · S2 | Owner reviews the brief and checks, plus the critique if using assisted planning. | Save the decision. No checkout or process is created by approval alone. |
| Delegate · S2, S3 | Owner confirms the approved revision, item, agent, base, destination, check definitions and limits including one correction. Verify prerequisites and runtime availability. | Save the delegation, reservation and initial run ID together. Revalidate the checkout before launch. On a conflict return the current item with no launch. |
| Answer or stop · S3, S7 | Owner names the live run and question or issues Stop. | Consume a question once. An answer supplies text only. Revoke pending requests on stop and confirm shutdown before freeing the checkout. |
| Submit candidate · S4 | Active worker on the current claim finishes writing. | The application freezes the change and records the candidate commit. Reject a late submission, missing checkout or empty change. |
| Report check · S4 | The trusted check runner supplies the run, candidate, approved check ID and observed outcome. | Record the matching observation once. Conflicting reports require inspection. Free text and manual test records cannot satisfy a managed check. |
| Publish or discuss · S5 | A permitted publisher confirms the selected content and audience. A reviewer names a published revision. | Store a revision-specific discussion. Enforce current membership on each operation. A copied artifact cannot be recalled by revoking access. |
| Approve and apply · S6 | Task owner reviews the current result and target. Recheck the integration conditions below. | Record intent, apply the exact reviewed patch once and report the working tree state. A conflict preserves the candidate for review. |
| Verify commit · S6, S7 | Owner identifies the resulting project commit. | Verify the committed change on the selected branch. Save the commit ID and release dependents together, or explain what remains unverified. |

**Retry rule.** Check current access first. For a repeated request by the
same actor on the same project, return the prior receipt when its inputs
match. Reject reuse of the ID with different inputs. Validate new requests
against the current version under the write lock. Retrying a save after a
lost acknowledgement cannot create a new attempt or reset the correction
allowance.

## From a request to confirmed checks

Show which suggestions come from the request and which reuse an existing
test, with its relative path and test name. Let the owner inspect the
input and expected observation, edit or remove suggestions and add missing
cases. Never assume an inferred behavior has an existing test. If no
matching tests are available, explain the gap and keep the brief editable.

Each required check must map to a runnable, reviewable definition before
delegation. For example, an HTTP request and expected response can use an
existing in-process test harness. Show any unmapped case and let the owner
resolve it. Never silently drop a check. Owner confirmation fixes the
definitions to the revision. A later change to the brief, check definition
or referenced test invalidates the affected confirmation.

## Execution and trust boundaries

1. **Prepare.** Resolve the project binding, clean base commit, branch and
   destination. Record what the selected provider may receive, including
   the scope of retrieval. Exclude unrelated conversations, private notes,
   other projects and terminal buffers. A protected read needs its own
   decision. Reject protected writes.
2. **Implement.** Give the agent mediated access to the assigned checkout.
   The initial authorization covers ordinary edits there for this run.
   Keep the original project, Git control data, credentials, decision
   store and test harness outside worker write access. Refuse unsupported
   capabilities. The worker cannot commit to the target or grant requests.
3. **Freeze.** Stop writes and verify the approved overlay and original
   file identities. The trusted workspace adapter builds a candidate from
   that delta in the separate checkout. Preserve the original project's
   pending edits and normal built-in Apply and Discard controls.
4. **Check.** Pin the owner's check definitions and harness independently
   of agent changes. Use a fresh restricted copy of the candidate for each
   check, with bounded time and output, no user credentials and no network
   in the first release. Use prepared dependencies. If the runner cannot
   enforce the limits, record **Unavailable**. Never enable a general shell
   or substitute a direct terminal. The Hono example can exercise requests
   in process.

## One correction per delegation

Only a completed first check run with an observed failure can trigger
automatic correction. Verify the writer has stopped, the claim, target
and inputs are unchanged, and the same agent can address the failure
within the remaining authorized time, tools and access. If any condition
is uncertain, pause. A stop request, restart, unavailable runner, missing
observation, timeout or infrastructure error cannot authorize a correction.

Persist the first report, consumption of the allowance and the new run
reservation together before launching. Key the correction to the original
delegation and failed run. Concurrent or replayed failure notifications
must return the same reservation. Recheck the stop flag before launch.
On interrupted dispatch, reconcile instead of launching again.

Give the agent the failed expectations and relevant observations. Keep the
check definitions fixed. Verify a new candidate with the full suite, even
if only one check failed. A second failure keeps integration blocked and
opens an owner decision. No automatic third run is possible.

## Integration decision

Evaluate these conditions in order when opening a review and again before
writing. Only the last two rows permit an owner to proceed.

| Condition | Outcome |
| --- | --- |
| Wrong actor, retired claim, obsolete revision or already consumed approval | Refuse the action and refresh. |
| Worker still writing, unknown previous apply or unresolved workspace edits | Reconcile first. Never run a second apply to discover what happened. |
| Candidate differs from the reviewed tip, target moved since the candidate base, or working tree or index is dirty | Preserve local work. Prepare a new candidate and evidence for a new base, or clear the local conflict and review again. |
| No required checks, or any required observation missing, failed, skipped, cancelled or bound to other inputs | Block and identify the affected check. |
| Eligible result with open findings | Show the latest available findings and any stale discussion. The owner may accept or return the work. Leave findings open. |
| Eligible result without open findings | Offer the same owner decision. No automatic integration. |

If two items start from the same base, integrating the first advances the
target. The second must be checked against the updated target even when
the paths do not overlap. The first item's approval never carries over.

## Persistence and recovery

- **One writer.** Extend the [versioned task store](../crates/storage/src/project_tasks.rs).
  Under its lock, reload the board, validate versions and atomically
  replace the board with the changed records and request receipt. Keep
  decisions, check summaries and attempt references together. Store
  bounded diagnostics separately in private application data.
- **Upgrade.** Back up the previous file before altering it. Validate all
  histories, project bindings, claims and dependency edges before replacing
  the original. Keep legacy approvals and manual reports identifiable.
  They cannot grant a new run or satisfy managed checks. A corrupt or newer
  format produces a recovery error and no replacement empty board.
- **External effects.** A store write and a process launch or Git write
  cannot form one local transaction. Save intent, perform the effect, then
  save its observed outcome. After interruption, compare worker identity,
  checkout and Git state with the recorded intent. An unknown outcome
  blocks repetition. Surface the [recovery choices](../ARCHITECTURE.md#failure-and-recovery).
- **Read access.** The task, board and inbox read versioned snapshots.
  Refresh after a successful write and on return to the window. Ignore
  late updates for a different task or older version. Show missing data
  or a failed refresh explicitly. Never interpret it as zero outstanding
  decisions or permission to start again.
