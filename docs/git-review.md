# Git review

Open a Git repository root as a project in Magenta, then open **Changes**.
**Working tree** shows staged and unstaged files. **Branch** compares the
current commit to the merge base with a selected local base branch.

## Stage or unstage a hunk

1. Select a staged or unstaged file in **Working tree**.
2. Use the previous and next hunk controls or Shift+F7 and F7 to select a hunk.
3. Choose **Stage hunk** for an unstaged diff or **Unstage hunk** for a staged
   diff. The selected hunk moves into or out of the index. The working file
   stays as it was.

Magenta checks the displayed patch against Git again before changing the
index. If the patch changed, review the updated diff before trying again.
Hunk actions are available for textual edits to tracked regular files with
the same Git mode. Use whole-file actions for additions, deletions, mode
changes, binaries and renames. Diff previews are bounded to 1 MiB. Files
configured to use external Git filters are unavailable for hunk staging.

## Collect feedback and track progress

Choose **Mark reviewed** after inspecting a diff. **Changes** tracks progress
over all changed files in the selected view, including those hidden by a
filter. A file with both staged and unstaged changes counts as reviewed once
both diffs are marked. Magenta checks reviewed working changes during refresh
and clears marks when the patch changes. Branch marks are tied to the
committed comparison and clear when it changes.

Use **Comment** to add a note about the selected hunk or file. In a committed
diff, place the cursor in a hunk to include its ranges. The **Comments** list
lets you inspect or remove saved notes. **Draft feedback** appends all the
saved notes and their locations to the active chat composer. You can edit that
draft and send it separately. Comments and marks stay in the current
workbench session.

## Prepare a pull request handoff

Select a local base in **Branch** and choose **PR handoff**. The Markdown
preview lists up to 40 commits and 100 changed files from the committed
merge-base-to-HEAD comparison. The testing section gives you a place to add
the commands you ran and their results. Use **Copy Markdown** to take the
summary to your pull request.
