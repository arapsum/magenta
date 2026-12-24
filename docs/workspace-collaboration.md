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

## Implementation status

The [local project board](../README.md#plan-and-review-a-project-task)
implements steps 1–4 for the person using this installation. It also covers
the copyable Markdown summary in step 5. Portable import, authenticated
teammates, background agent queues and shared sessions are future work.

## First workflow

For a Hono service, write “Add task updates. Invalid titles must return 400.
Cover missing IDs and preserve existing tasks on validation failure.” A planner
proposes the API and tests. A second invocation checks that plan against the
same brief. Ask for a revision if the plan omits a case. Approve a satisfactory
version and inspect the draft before asking the project agent to implement it.

## Sequencing and trust

- **1–4** establish a local task record and exercise a real two-agent handoff
  with one human decision maker. The two roles can use the same model in
  separate contexts. A critique is advice and cannot approve work.
- **5–8** build on durable versions. Start with explicit sharing, then give
  background runs a place to ask for help before introducing parallel writes.
- **9–12** need shared identity, access control, transport and conflict handling.
  A room must use a portable project identity. Never sync an entire local
  profile, confidential project file or private conversation by default.

Measure successful handoffs, repeated work after interruption, time waiting for
a person and edits rejected at integration in disposable test scenarios.
Keep task content out of analytics.
