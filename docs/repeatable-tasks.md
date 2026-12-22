# Repeatable tasks

For a weekly brief, save a template such as `Summarize {{topic}} for {{team}}.`
Open it from the [prompt library](../README.md#prompt-library), fill in the
fields and select **Run task…**. Review the destination, estimated input
tokens and expanded text. Choose **Run once** to start a fresh conversation.

Each run costs a separate model request. A project review may make additional
requests for tool results. The estimate covers the prompt text. Instructions,
retrieval, tool definitions and results also consume context. The normal
provider and context checks still apply.

## What a run can access

| Choice | What goes to the provider | Local effects |
| --- | --- | --- |
| Chat only (default) | Expanded text and normal provider instructions | A new conversation and its response |
| Project review | The text as a `/review` subject, read-only tools, project context and retrieved material | A new project conversation, the usual index and review bookkeeping. Protected reads require separate approval |

Project review is available with a registered project and a compatible
provider. The application checks the canonical folder against the project
catalog again on submission and replay. A review fails closed if the command
gains write access. Task variables cannot activate the `/remember` shortcut.
No task inherits messages, images, explicit excerpts, saved instruction
overrides, approvals or the previous tab's retry target.

A changed template, tab or model can invalidate an open confirmation.
Choose **Back** to inspect the fields. If the library changed in another
window, reopen it. Each confirmed run has its own **Task · name** entry.
The filled text lives in conversation history even if you later delete
the template. Use the [review inbox](../README.md#review-inbox) to find
an active run and stop it from its conversation. On restart, interrupted
generation is marked stopped. Repeating a task requires another confirmation.

## Scheduling decision

Keep execution manual. A reminder can safely point to the review screen.
Even a read-only scheduled run could disclose newly changed source files,
consume credit or wait for a protected read when nobody is present.
A timer must never double as approval.

Before trying unattended reads, store a durable occurrence identifier,
the exact template revision, destination and scope. A worker would need to
claim an occurrence once and record any uncertain outcome after a crash.
Revalidate account, model, grant and canonical path each time. Pause on
changes, missing permissions or an approval request. Show skipped and
interrupted runs in the inbox. Require an explicit decision before retrying
a request whose outcome is unknown. Keep unattended writes disabled.

## Isolation decision

| Approach | Conflicts and recovery | Cleanup |
| --- | --- | --- |
| Existing [AgentFS overlay](../crates/workspace/README.md#agentfs-review-and-command-sandbox) | Works on folders without Git. Verify the original directory, host and replacement digests before applying. An interrupted apply may already have touched the host and requires inspection. | Keep the overlay while a review is pending. Resolve it through Apply or Discard and retain failed sessions for recovery. |
| A separate Git worktree per future job | Starts at a known commit and excludes uncommitted work by default. Compare the base and current tree before merging. Surface conflicts for manual resolution. Git metadata remains shared, so a worktree alone cannot isolate commands. | Record the owned path, base and ref. Retain dirty or conflicted worktrees until the user resolves them. Remove only clean, verified job worktrees and their private refs. |

Keep the current review path. A separate checkout could help parallel Git
jobs later. It would add lifecycle and merge decisions without helping
manual read-only tasks. Desktop shell commands remain disabled pending
verification of the reviewed overlay inside Bubblewrap.
