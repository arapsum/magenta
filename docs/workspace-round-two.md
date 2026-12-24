# Sixteen additions to the developer workspace

24 December 2026 · Study of ten agent workspaces

A developer should be able to open a busy project, find the work that needs
them, review the evidence and take one deliberate action. Magenta already
has chat tabs, linked worktrees, a project task board, a review inbox, rooms
and whole-file staging. The list below starts where those workflows stop.

## What to borrow

| Workspace | Observed idea | How it translates to Magenta |
|---|---|---|
| [Zeron](https://zeron.sh/) | Session states and native charts in answers | Show work across conversations and make numeric results easy to compare. |
| [MonoCode](https://www.usemono.dev/) and [its operator workflow](https://github.com/hardbeat920/monocode) | An operator can coordinate sessions across projects. | Let the owner choose recipients and prepare the same instruction in multiple chats. |
| [Ghostex](https://ghostex.dev/) | Mark up steps in a rendered Markdown plan and return them to an agent. | Take feedback directly from a project document. |
| [Orca](https://orca.dev/) | Flexible pane arrangements, parallel workers and rich previews | Read output in the workspace and keep a second conversation visible on narrow displays. |
| [Herdr](https://herdr.dev/layouts/Jameson13B/herdr-agent-board/) and [attention navigation](https://herdr.dev/tui/docs/agents/) | A board groups sessions by state and directs the owner to the right pane. | Keep open chats and outstanding work visible together. |
| [Reviu](https://reviu.dev/) | Hunk staging, local review comments, review queues and pull request handoffs | Prepare one precise follow-up and keep control over what enters the Git index. |
| [Zoes](https://zoes.dev/) | Review changes at a checkpoint and coordinate parallel workers. | Tie review progress to the exact version seen and make delegation explicit. |
| [Condr](https://condr.dev/docs/using/workspaces/) and [pane controls](https://condr.dev/docs/using/overview/) | Split, swap and temporarily maximize panes. | Adapt to the content and return to the same pair of tabs. |
| [Wake](https://wake.cool/) | Read existing agent histories locally and compare activity over time. | Bring selected sessions into view without scanning the home directory. |
| [Vibex](https://github.com/vibex-ai/vibex) and [session references](https://github.com/vibex-ai/vibex/releases) | Rich file previews, session digests and auditable tool activity | Preview a bounded excerpt before sharing and revisit tools across saved chats. |

## Implementation order and acceptance checks

The priorities within each group follow the order a developer encounters
the work. The groups can ship independently.

| # | Feature | Acceptance check |
|---|---|---|
| 1 | Partial Git staging | Stage or unstage one reviewed hunk. Preserve the other changes and reject stale diffs. |
| 2 | Local review comments | Collect feedback on several changes and hand it back as one editable, unsent request with locations. |
| 3 | File review progress | Mark a diff reviewed, track remaining work and invalidate the mark when the reviewed version changes. |
| 4 | Pull request handoff | Preview and copy a Markdown summary of the committed branch comparison, with a testing section. Nothing is published. |
| 5 | Markdown file preview | Read a project document with the native renderer and return to its source without losing position. |
| 6 | Plan annotations | Mark individual passages in a project plan and collect feedback for an editable agent request. |
| 7 | Data file viewer | Inspect CSV and TSV files as a bounded, navigable table including quoted cells. Keep the source available. |
| 8 | Charts in answers | Chart compatible numeric tables in a response locally, with labels, values and access to the original data. |
| 9 | Session board | Group conversations by live state with direct access to their tabs and background work. |
| 10 | Jump to attention | Reach a pending decision from the keyboard without searching tabs, including work in a closed tab. |
| 11 | Flexible conversation panes | Stack panes, swap their positions and zoom into one before restoring the pair. |
| 12 | Multi-chat drafts | Choose idle chats and prepare the same text in each. Protect existing drafts and require separate sends. |
| 13 | Activity and usage insights | Compare saved activity by day, model and project, distinguishing missing usage from reported counts. |
| 14 | Tool activity history | Search saved tool events across conversations by tool and outcome and reopen the source reply. |
| 15 | Chat references | Preview a concise extract from another saved conversation and insert it as removable context. |
| 16 | External session reader | Open a selected Claude Code or Codex JSONL session, search the conversation and reuse selected text without running a CLI. |

## Using the features

All sixteen features are implemented locally. They require no additional
service account. Follow the guide for each group.

- [Git review](git-review.md) covers 1–4, including the limits of partial staging.
- [Project file previews and answer charts](file-previews.md) covers 5–8.
- [Session board and conversation panes](session-board.md) covers 9–12.
- [Activity history](activity-history.md) covers 13–16, including how to inspect
  a local coding session before quoting it.

The Condr documentation and Vibex repository and releases provided the
references for those two products when their homepages were unavailable.
