# Compare, write, share and find

23 December 2026

The [previous desktop round](desktop-round-three.md) made it easier to move
between conversations and project files. This round follows what happens
after a useful answer arrives. The benchmark compares documented workflows
in other products with the capabilities Magenta had at the start of this
round. Each row describes a task that a user can verify.

[Open WebUI](https://docs.openwebui.com/features/chat/) can regenerate
a reply in a single-model conversation and
[TypingMind](https://docs.typingmind.com/feature-list) can show several
models side by side. Magenta lets you rerun one model and keep the
other answer in view. A synthesis starts in a fresh draft so you can check
the receiving model and edit the material it will see.

## R · Compare answers

| # | Feature | Benchmark | Acceptance check |
| --- | --- | --- | --- |
| 1 | Blind comparison | [Arena battles](https://arena.ai/how-it-works) | Review the two destinations before sending. Shuffle the replies and hide their identities until a vote or reveal. Keep votes on this device. |
| 2 | Retry one side | [Open WebUI Regenerate](https://docs.openwebui.com/features/chat/) and [TypingMind multi-model responses](https://docs.typingmind.com/feature-list) | Reuse the reviewed question with one configuration. Leave the other answer intact and issue one request. |
| 3 | Synthesis draft | [Open WebUI Merge Responses](https://docs.openwebui.com/features/chat/) | Bring the question and both complete answers into a separate editable prompt. Preserve the starting draft and wait for an explicit send. |

In [blind comparison](../assets/magenta-blind-comparison.png), the vote
lasts only for this comparison. [Rerunning a reply](../README.md#branch-and-compare)
uses the original model and effort and clears a previous vote. The
[comparison tests](../crates/ui/test/app/compare.rs) check the request
count, a retry while the other reply streams, and the two drafts after
choosing **Draft synthesis**.

## S · Work with notes

| # | Feature | Benchmark | Acceptance check |
| --- | --- | --- | --- |
| 4 | Markdown preview | [Open WebUI Notes](https://docs.openwebui.com/features/notes/) | Preview unsaved headings, lists and code without fetching remote images or saving a revision. Return to the editor with changes intact. |
| 5 | Revision differences | [VS Code history](https://code.visualstudio.com/docs/sourcecontrol/history) | Distinguish inserted and removed lines between saved versions. Keep restore available even on a large note. |
| 6 | Quote a note | [Open WebUI note attachments](https://docs.openwebui.com/features/notes/) | Add an explicit copy of a saved note to the current draft. Preserve existing text and allow undo. Later edits to the note leave the quote unchanged. |

Use [Preview](../assets/magenta-note-preview.png) while editing and
[Compare revisions](../assets/magenta-note-diff.png) after saving.
You can still restore a revision when the two versions exceed 512 KiB
or 8,000 lines combined. To keep the interface responsive, the line view
also skips comparisons that would require more than a million cells in
the [diff algorithm](../crates/ui/src/app/notes/compare.rs). The
[notes tests](../crates/ui/test/app/notes.rs) cover preview, restore,
undo and switching tabs before inserting a quote.

## T · Share selectively

| # | Feature | Benchmark | Acceptance check |
| --- | --- | --- | --- |
| 7 | Message selection | [ChatGPT response sharing](https://help.openai.com/en/articles/7925741-sharing-conversations-and-scheduled-tasks-in-chatgpt) | Choose exactly which saved messages to share across pages. Prevent excluded text from reappearing through a generated title. |
| 8 | Export preview | [ChatGPT sharing preview](https://help.openai.com/en/articles/7925741-sharing-conversations-and-scheduled-tasks-in-chatgpt) | Inspect the output before saving or copying. Both destinations receive the same reviewed content. |
| 9 | Offline HTML | [TypingMind export formats](https://docs.typingmind.com/feature-list) | Open the saved conversation in a browser offline. Treat message markup as data, with no executable content or remote resources. |

[Choose messages](../assets/magenta-export-selection.png) to give an
excerpt a generic title and filename. [Review export](../assets/magenta-export-preview.png)
displays the actual file contents, including the source for HTML.
The [export tests](../crates/ui/test/app/export.rs) check messages outside
the visible chat page, compare the saved bytes with the preview and keep
the attachment notice above the footer in a [344 × 360 window](../assets/magenta-compact-export.png).

## U · Find past work

| # | Feature | Benchmark | Acceptance check |
| --- | --- | --- | --- |
| 10 | History filters | [Slack search modifiers](https://slack.com/help/articles/202528808-Search-in-Slack) | Combine a phrase with author, calendar date, code or image criteria. Require a single message to match the criteria and jump to it. |
| 11 | Archive search | [ChatGPT history search](https://help.openai.com/en/articles/10056348-finding-your-chats-projects-and-files-in-chatgpt) | Search the archive explicitly, see which results are archived and open a match without restoring it. Leave ordinary search scoped to active conversations. |
| 12 | Saved searches | [GitHub saved searches](https://docs.github.com/en/search-github/github-code-search/using-github-code-search) | Save a query by choice, reopen it after restart, rerun it against current history and remove it. Avoid automatically retaining search terms. |

Try [`from:assistant has:code layout`](../assets/magenta-history-filters.png)
to find replies that contain both a fenced block and the word “layout”.
The [Saved searches list](../assets/magenta-saved-searches.png) keeps up to
24 queries of 512 characters each as local plain text. The
[finder tests](../crates/ui/test/app/history_search.rs) exercise filters
and archive navigation. Storage tests cover [matching on SQLite and Turso](../crates/storage/test/filtered_search.rs)
and [reopening the query library](../crates/storage/test/saved_searches.rs).

## Verification

On Ubuntu 26.04 with Rust 1.99.1, the [CI commands](../.github/workflows/ci.yml)
passed locally, including formatting, module layout, all-target checks,
strict Clippy and documentation with warnings denied. The workspace build
passed. The workspace test run passed 580 tests with 16 ignored by default.
The private Linux keyring lifecycle passed separately.

All 13 [native preview suites](../crates/ui/README.md#interface-previews)
passed and rendered 93 views with sample data. The
[desktop gallery](desktop-design.md#native-previews) includes selected
screens in both themes and compact layouts. An exported HTML excerpt
opened offline in Firefox with the original title excluded, literal
script and image tags visible as text, and the stopped reply labeled.
