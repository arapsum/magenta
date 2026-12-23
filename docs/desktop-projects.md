# Projects in Magenta

23 December 2026

Magenta already lets you register a folder, attach it to a chat, browse
files and review staged and unstaged changes. These twelve additions start
with the Projects section of the sidebar. They connect an existing folder
to its conversations and to the Git checkout used for a particular task.

[Organize your projects](../README.md#organize-projects) ·
[Switch and search](../README.md#switch-projects-and-search-their-chats) ·
[Open a worktree](../README.md#work-in-a-separate-checkout) ·
[Review changes](../README.md#review-project-changes)

## Native previews

These views use local sample data. The two folders named `web` in the
switcher have different display names and separate chat histories.

| Find a project | Inspect a checkout |
| --- | --- |
| [![Pinned project and grouped folders](../assets/magenta-projects.png)](../assets/magenta-projects.png) | [![Linked worktrees with branch and folder](../assets/magenta-worktrees.png)](../assets/magenta-worktrees.png) |
| [![Switch between project folders](../assets/magenta-project-switcher.png)](../assets/magenta-project-switcher.png) | [![Committed changes from the merge base](../assets/magenta-branch-review.png)](../assets/magenta-branch-review.png) |
| [Search within Magenta in light mode](../assets/magenta-project-history.png) | [Confirm a worktree in a compact window](../assets/magenta-worktree-review.png) |

## Organize folders

| # | Feature | Reference | Acceptance check |
| --- | --- | --- | --- |
| 1 | Pinned projects | [ChatGPT desktop](https://learn.chatgpt.com/docs/projects?surface=app) | Pin a folder above recent projects. Open another folder, restart and check that the pin remains. |
| 2 | Local display names | [ChatGPT project names](https://help.openai.com/en/articles/10169521-projects-in-chatgpt) | Distinguish two folders named `app`. Revert to the original name without moving either folder or losing chats. |
| 3 | Project groups | [Ghostex groups](https://ghostex.dev/docs/basics/projects) | Organize several folders under a name, collapse the group and move a project out again. |

## Find and start work

| # | Feature | Reference | Acceptance check |
| --- | --- | --- | --- |
| 4 | Project switcher | [Ghostex Quick Access](https://ghostex.dev/docs/basics/quick-access) | Find a folder by name, group or path with the keyboard. See the destination before opening it. |
| 5 | New chat in a project | [Codex and ChatGPT projects](https://learn.chatgpt.com/docs/projects?surface=app) | Start a project draft from the sidebar and preserve the prior draft and folder. Return to an unused draft for the same project. |
| 6 | Project history | [Ghostex session search](https://ghostex.dev/docs/basics/quick-access) | Find messages in one folder, combine the scope with history filters and search its archive without restoring a conversation. |
| 7 | Project activity | [Zeron session status](https://zeron.sh/) | Collapse a project and still see when a conversation needs review, is running or has an unread reply. |

## Work with Git

| # | Feature | Reference | Acceptance check |
| --- | --- | --- | --- |
| 8 | Checkout summary | [Ghostex Git](https://ghostex.dev/docs/workflows/git) | See the active branch and number of changed files in the sidebar and open Changes directly. Keep ordinary folders usable. |
| 9 | Open a linked worktree | [Ghostex worktrees](https://ghostex.dev/docs/workflows/git) and [MonoCode](https://github.com/hardbeat920/monocode) | Check branch and path, then open a chosen existing checkout in its own project chat. |
| 10 | Create an isolated worktree | [Codex worktrees](https://learn.chatgpt.com/docs/environments/git-worktrees) and [MonoCode](https://github.com/hardbeat920/monocode) | Review a new branch and destination before creating a separate checkout. Leave local edits in the original folder. |
| 11 | Compare with a base branch | [Codex code review](https://learn.chatgpt.com/docs/code-review?surface=app) | Review committed changes from the common ancestor to HEAD, inspect individual diffs and return to local changes without switching branches. |
| 12 | Filter changed files | [Zeron Changes](https://zeron.sh/) | Narrow a long list by path and status. Clear the filters without changing the files or staging anything. |

The reference products demonstrate the underlying workflows. Magenta
keeps project identity tied to the local folder. Display names and groups
are for navigation. Creating a worktree is a separate user action from
selecting an existing one.
