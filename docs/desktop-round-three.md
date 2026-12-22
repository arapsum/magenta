# Working across chats and files

22 December 2026

This round extends the [previous desktop milestones](desktop-round-two.md).
[MonoCode](https://www.usemono.dev/) and [Ghostex](https://ghostex.dev/docs/basics/sessions)
both keep multiple sessions within reach. Magenta can use existing tabs,
the local finder and reviewed project access for the same tasks. Each
group below has a separate verification pass.

## M · Keep track of concurrent work

| Feature | First-party reference | Acceptance check |
| --- | --- | --- |
| Split conversations | [MonoCode sessions and panes](https://github.com/hardbeat920/monocode) and [Ghostex sessions](https://ghostex.dev/docs/basics/sessions) | Read two live chats, resize the panes, focus either composer and keep both drafts. Collapse to switchable headers on a narrow screen. |
| Unread replies | [Ghostex notifications](https://ghostex.dev/docs/workflows/notifications) | Show background outcomes and jump to the newest. Keep unfinished reviews visible and leave stopped replies out. |
| Search open tabs | [Ghostex Quick Access](https://ghostex.dev/docs/basics/quick-access) | Find a tab by title, project, model, draft text or activity. Keep unsent text out of saved history. |

**Verified** · 24 focused desktop tests passed, including reopening a
closed chat after a failed load. The built app on a 1280×800 X11 display
showed two live transcripts, found an unsent draft and jumped back to a
reply that arrived in the other pane. Native checks use an isolated
loopback model. See [tabs and shortcuts](../README.md#conversation-tabs).

## N · Ask follow-up questions

| Feature | First-party reference | Acceptance check |
| --- | --- | --- |
| Quote a reply | [VS Code side questions](https://code.visualstudio.com/docs/agents/run/sessions/manage-sessions) | Append a selected passage or reply as a Markdown quote. Preserve existing draft text and allow undo. |
| Ask on the side | [Ghostex side chats](https://ghostex.dev/docs/basics/chat-extras) | Review the included passage before sending. Keep the exchange separate and bring a chosen answer back as unsent text. |
| Jump between questions | [Zed agent panel](https://zed.dev/docs/ai/agent-panel) | Navigate a long conversation from the keyboard without replacing the draft or leaving the chat. |

**Verified** · The desktop tests cover mouse selection, undo, side-chat
request contents and navigation across page loads, including a failed
load followed by a retry. A native drag over one sentence produced
that sentence in the [quote](../README.md#quote-a-reply) and the
[side chat](../README.md#ask-on-the-side) preview. The captured local
request contained the selected passage and the new question.

## O · Work with project files

| Feature | First-party reference | Acceptance check |
| --- | --- | --- |
| Quick open | [VS Code Quick Open](https://code.visualstudio.com/docs/getstarted/tips-and-tricks) and [Ghostex Quick Access](https://ghostex.dev/docs/basics/quick-access) | Search paths within the attached project and open a result using existing file access checks. |
| Feedback on selected lines | [Ghostex file feedback](https://ghostex.dev/docs/views/files) | Turn selected file lines and a review request into a draft the user can inspect before sending. |
| Discuss changes | [MonoCode review](https://github.com/hardbeat920/monocode) and [Ghostex changes](https://ghostex.dev/docs/views/changes) | Ask a focused question from a diff without applying, staging or committing changes. |

**Verified** · Nineteen focused desktop and workspace tests passed for
file search, workbench handling and [diff discussion](../README.md#discuss-a-change).
The captured side request contained the second of three hunks, its label
and the question. Separate editor tests cover the selection, attachment,
draft and undo steps for [file feedback](../README.md#project-context).

## P · Manage a busy window

| Feature | First-party reference | Acceptance check |
| --- | --- | --- |
| Open beside | [MonoCode panes](https://github.com/hardbeat920/monocode) and [Ghostex Quick Access](https://ghostex.dev/docs/basics/quick-access) | Choose an exact partner from search and keep the focused pane, draft and displaced tab. |
| Review idle tabs | [Ghostex sidebar actions](https://ghostex.dev/docs/basics/sidebar) | Review and narrow the list before closing. Leave drafts, projects, pins, unread replies and open work alone. |
| Activity view | [Ghostex chat views](https://ghostex.dev/docs/basics/chat) | Change the amount of completed activity per tab. Keep live steps, failures and pending decisions visible. |

**Verified** · The desktop tests cover split focus, changing partners by
keyboard and pointer, idle filters and reopening saved chats. The activity
tests check all three [views](../README.md#activity-view), independent
tab settings and the exceptions to Quiet. The final focused run passed
28 checks covering the finder, tabs and conversation activity.

## Q · Return to a file location

| Feature | First-party reference | Acceptance check |
| --- | --- | --- |
| Open at line and column | [Ghostex Code](https://ghostex.dev/docs/views/code-and-browser) | Parse one-based positions in Quick Open, prefer literal file names and prevent late reads from taking focus. |
| Copy file location | [Ghostex file references](https://ghostex.dev/docs/views/code-and-browser) | Copy the relative path and cursor location in the same reusable format. Keep file content and the absolute project path off the clipboard. |
| Reopen closed file | [VS Code editor actions](https://code.visualstudio.com/docs/reference/default-keybindings) | Read the current file at the previous position. Forget closed paths when the attached project changes. |

**Verified** · The final focused run passed 34 desktop and two workspace
checks. Tests cover [Quick Open](../README.md#quick-open-a-project-file)
with Unicode columns, colon filenames, stale project results and delayed
reads. Closing the last file kept F1 available. Reopening a shortened
file placed the cursor on the updated line, within its new length.

## Final verification

On Ubuntu 26.04 with Rust 1.99.1 the [CI workflow](../.github/workflows/ci.yml)
commands passed locally. Formatting, module layout, all-target checks,
strict Clippy, documentation with warnings denied and the workspace build
passed. The workspace suite passed 524 tests with five ignored by default.
The private Linux keyring lifecycle passed separately. Run one copy at a
time because it binds the fixed callback port.

The X11 session opened a chosen partner from search and moved the composer
with F6. Its unsent draft stayed out of the idle list and the captured
requests. In the Wayland session a follow-up after switching panes included
the intended first question and excluded the question in the other pane.
Both checks used a disposable profile and a scripted provider inside a
loopback-only network namespace. The [Ubuntu 24.04 release checks](../docs/development.md#desktop-qualification)
remain separate.
