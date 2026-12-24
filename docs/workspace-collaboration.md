# A developer workspace for people and agents

Research and implementation map · 24 December 2026

Make a **project task** the place to find the brief, who is responsible, what
changed and whose input is needed. Conversations, files, runs and reviews can
then be different views of the same work. Start with a single human owner on
one machine. A local project path identifies that workspace only on that machine.

## Twelve features in delivery order

The links point to the design precedents. The acceptance checks describe what
Magenta should do.

| # | Feature and precedent | Acceptance check |
|---|---|---|
| 1 | **Human-owned project tasks** · [Linear delegation](https://linear.app/docs/assigning-issues) | Write a brief with acceptance criteria. Reopen the project after restart to find the task, its owner and the next action. Delegating keeps the human responsible. |
| 2 | **Scoped agent roles** · [VS Code custom agents](https://code.visualstudio.com/docs/agent-customization/custom-agents) | Show the planner and reviewer, their models and their access before a run. Planning gets text only. Neither role can write files or run a command. |
| 3 | **Direct handoffs** · [Anthropic prompt chaining](https://www.anthropic.com/engineering/building-effective-agents) | One explicit action lets the reviewer receive the brief and the completed plan. Save the plan first. A failed review can be retried independently. |
| 4 | **Human review and revision** · [GitHub review decisions](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/reviewing-changes-in-pull-requests/about-pull-request-reviews) | Read the critique, request a revision with feedback, or approve. Preserve prior versions and bring the result into an editable project draft. Approval alone never edits code. |
| 5 | **Versioned handoff packets** · [A2A task artifacts](https://a2a-protocol.org/latest/topics/life-of-a-task/) | Copy a summary for a teammate, then support a portable packet with stable task and revision IDs. A recipient previews changes and explicitly imports a new revision without local paths, credentials or execution rights. |
| 6 | **Questions and intervention inbox** · [GitHub agent management](https://docs.github.com/en/copilot/how-tos/copilot-on-github/use-copilot-agents/manage-and-track-agents) and [A2A input requests](https://a2a-protocol.org/latest/topics/life-of-a-task/) | Pause a blocked run, route a specific question to its owner in Review inbox and resume once with the owner's reply. Show the remaining turn and cost limits. |
| 7 | **Dependency queue and claims** · [Claude Code agent teams](https://code.claude.com/docs/en/agent-teams) | Split an approved plan into independently claimable tasks. Reject cycles and simultaneous claims. Release blocked tasks when prerequisites pass and let a human reclaim stalled work. |
| 8 | **Isolated parallel builds** · [Cursor worktrees](https://cursor.com/changelog/3-0) | Give each claimed change its own Git worktree and AgentFS review. Flag overlapping paths, compare tests and require approval to integrate each diff. |
| 9 | **Permissioned project rooms** · [Zed channels](https://zed.dev/docs/collaboration/channels) | Invite a teammate to a specific project with viewer, reviewer or contributor access. Authenticate membership, sync task events and enforce revocation before sharing any source. |
| 10 | **Addressable team messages** · [Claude Code teammate messaging](https://code.claude.com/docs/en/agent-teams) | A person or agent can ask one participant for help on a task. Deliver once, show attribution and replies, and bound agent exchanges. Mentions cannot grant tools or start paid runs by themselves. |
| 11 | **Line-level review threads** · [GitHub pull request reviews](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/reviewing-changes-in-pull-requests/about-pull-request-reviews) | Attach a human or agent finding to a diff version and range. Carry it forward when the range still matches, mark it outdated otherwise, and let a reviewer resolve or reopen it. |
| 12 | **Follow a teammate or agent** · [Zed pane following](https://zed.dev/docs/collaboration/channels) | Follow a shared file, selection or agent step in one pane. Keep the other pane independent. Editing, leaving or losing permission ends follow mode immediately. |

## How the twelve features fit together

Use **Project tasks** in the project toolbar or command palette. One owner
controls the [plan and review cycle](../README.md#plan-and-review-a-project-task).
Portable tasks and a project room let other people contribute without
giving them access to your editor, local worktrees or AgentFS approvals.

### Hand off a task

Select the latest revision and use **Handoff**. Check every step before
copying. A teammate can use **Import** even on an empty board. The preview
shows the brief and new steps. A repeated revision, different history,
locally approved task or stale preview cannot be appended. A new recipient
gets to make their own approval decision.

The `magenta.task/1` packet has a random task ID and a revision fingerprint
over the brief and ordered text entries. It carries no local approvals,
provider settings, project identity, tool access or build queue. The
fingerprint detects changed content. Verify the sender separately.
The packet limit is 256 KiB. Magenta checks common credential and path
patterns. Read the text yourself because these checks can miss private
details. Markdown summaries are ordinary clipboard text.

### Answer a blocked run

A project agent can use `ask_owner` alone to ask one question. **Review inbox**
shows the waiting run across tabs and displays the remaining continuation
rounds and tool calls. Magenta enforces no monetary cap. A reply of up to
8 KiB resumes that specific request once. It grants no additional tool
permissions. Closing the conversation tab keeps the request available.
Stopping the run or exiting the app ends that live request. After an
interruption, recover staged changes for review and start a new request
if work needs to continue.

### Split an approved plan

1. Open **Build queue** on an approved task. Choose **Add item** for each
   deliverable, including its acceptance checks. Select any prerequisites.
   A cycle is rejected. For example, two independent items could implement
   request validation and list pagination. Make an end-to-end test depend
   on both items.
2. **Claim** a ready item and check the location, base commit and branch.
   Each item gets a separate Git worktree. Use a project at a repository
   root with a commit and a checked-out branch. A reserved claim survives
   interrupted setup. **Resume setup** retries it. **Reclaim** lets the
   owner release stalled work while preserving its checkout. Claimant
   names are local labels. Claims and approvals stay in the local board.
3. Use **Open build chat** to work in that checkout. A new draft is editable
   and unsent. Different items can run in separate project tabs. Resolve
   AgentFS edits and commit the worktree changes before **Submit for review**.
4. Inspect each file at the submitted commit. Record the command you ran,
   its result and any notes. **Compare tests** shows owner-entered results.
   Check overlapping paths. Return failed work to the build stage and
   submit a fresh commit for review.
5. After a passing check, use **Review integration** and inspect both commits
   before **Approve and apply patch**. This writes to the original working
   tree. You control staging and the project commit. A changed target or
   conflicting patch requires another review. **Confirm project commit**
   checks the committed result before dependent items become available.

### Host or join a project room

Use **Project tasks → Project room**. A shared name identifies the room
to members. The two projects can have different paths. The host uses a
loopback port and keeps the room open in a separate window. On another
machine, arrange a private port forward to that listener. Copy the
invitation privately. The guest chooses **Join from clipboard** and can
enter the forwarded local port. Use the same port when reconnecting.

| Access | Actions |
|---|---|
| Viewer | Read shared revisions and diffs, address messages, follow and share room activity |
| Reviewer | Viewer access plus add, reply to, resolve and reopen findings and use a reviewer agent |
| Contributor | Reviewer access plus publish task revisions and diffs and use a planner agent |
| Owner | Contributor access plus invite and revoke members and resume hosting |

Each invitation carries a host key pin and a single-use secret. It expires
after 24 hours. Protect clipboard history. The service checks the pinned
host over TLS and checks membership for every request. Check participant
IDs with teammates, since they choose their own display names. The host
can revoke access in **People**. This stops future reads and writes.
Anyone who already copied or imported a shared artifact may keep it.

**Stop hosting** takes the room offline. **Disconnect** leaves the guest’s
saved membership available. Reopen the project room and use **Resume
hosting** or **Reconnect** to return. **Forget access** removes the local
binding. A guest will need a new invite. If the owner forgets the host key
they lose the ability to resume the room. This leaves the hosted history
on disk. Keep the app data directory private, including its backups.

### Work together in the room

- **Tasks** syncs revisions explicitly published to the room. Use **Share
  task** to review the outgoing text, and **Preview import** to copy a
  revision to the local board. Publishing never uploads a full project.
- **Messages** addresses a person or agent on one shared task. Only the
  participating memberships receive the thread through the app. The host
  stores and can read all messages. Incoming messages and mentions start
  no model requests. **Draft as Planner** or **Draft as Reviewer** shows the
  provider, model, effort and exact input. **Run once** uses the current
  model without tools. Read the result before **Post as agent**. Replies
  preserve the two original participants. The service limits agent messages
  to four per thread and 32 per membership per task.
- **Review → Share Git diff** previews a single staged or unstaged text diff
  before publication. Limit each diff to 128 KiB and 4,096 lines. Select a
  line and Shift-click to extend the range up to 128 lines. Add a finding
  yourself or ask your reviewer to draft it. Reply within the thread.
  Publishing a new version moves a thread only when the same lines can be
  located unambiguously. Other threads become outdated. Resolve and reopen
  as needed. Room review decisions never apply changes to a checkout.
- **People → Share my activity** opts in for this session. Share only a
  room diff and selection or the current room agent step. Choose **Follow**
  to open a second pane while keeping your own task and local editor
  independent. Starting a message or finding, disconnecting, or losing
  access clears the follow view. Clients poll every two seconds while idle.
  The host expires abandoned presence after 15 seconds.

Hosted content is stored under `rooms/` in Magenta’s private app data.
The host retains task history, current diffs, findings and messages,
including addressed ones. Each project saves credentials in
`room-access/`. These files rely on operating system access controls.
No hosted relay, cloud account sync or background provider session is
required. See [local data and recovery](alpha.md#local-data).
