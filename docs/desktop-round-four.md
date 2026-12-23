# Compare, write, share and find

23 December 2026

The [previous desktop round](desktop-round-three.md) made it easier to move
between conversations and project files. This round follows what happens
after a useful answer arrives. The benchmark compares documented workflows
in other products with the capabilities Magenta had at the start of this
round. Each row describes a task that a user can verify.

## R · Compare answers

| # | Feature | Benchmark | Acceptance check |
| --- | --- | --- | --- |
| 1 | Blind comparison | [Arena battles](https://arena.ai/how-it-works) | Review the two destinations before sending. Hide and shuffle the answers until a local choice or reveal. Keep votes on this device. |
| 2 | Retry one side | [VS Code chat controls](https://code.visualstudio.com/docs/chat/chat-overview) and [TypingMind multi-model responses](https://docs.typingmind.com/feature-list) | Reuse the reviewed question with one configuration. Leave the other answer intact and issue one request. |
| 3 | Synthesis draft | [Open WebUI Merge Responses](https://docs.openwebui.com/features/chat/) | Bring the question and both complete answers into a separate editable prompt. Preserve the starting draft and wait for an explicit send. |

## S · Work with notes

| # | Feature | Benchmark | Acceptance check |
| --- | --- | --- | --- |
| 4 | Markdown preview | [Open WebUI Notes](https://docs.openwebui.com/features/notes/) | Preview unsaved headings, lists and code without fetching remote images or saving a revision. Return to the editor with changes intact. |
| 5 | Revision differences | [VS Code history](https://code.visualstudio.com/docs/sourcecontrol/history) | Distinguish inserted and removed lines between saved versions. Keep restore available even on a large note. |
| 6 | Quote a note | [Open WebUI note attachments](https://docs.openwebui.com/features/notes/) | Add an explicit copy of a saved note to the current draft. Preserve existing text and allow undo. Later edits to the note leave the quote unchanged. |

## T · Share selectively

| # | Feature | Benchmark | Acceptance check |
| --- | --- | --- | --- |
| 7 | Message selection | [ChatGPT response sharing](https://help.openai.com/en/articles/7925741-chatgpt-shared-links-faq) | Choose exactly which saved messages to share across pages. Prevent excluded text from reappearing through a generated title. |
| 8 | Export preview | [ChatGPT sharing preview](https://help.openai.com/en/articles/7925741-chatgpt-shared-links-faq) | Inspect the output before saving or copying. Both destinations receive the same reviewed content. |
| 9 | Offline HTML | [TypingMind export formats](https://docs.typingmind.com/feature-list) | Open the saved conversation in a browser offline. Treat message markup as data, with no executable content or remote resources. |

## U · Find past work

| # | Feature | Benchmark | Acceptance check |
| --- | --- | --- | --- |
| 10 | History filters | [Slack search modifiers](https://slack.com/help/articles/202528808-Search-in-Slack) | Combine a phrase with author, calendar date, code or image criteria. Require a single message to match the criteria and jump to it. |
| 11 | Archive search | [ChatGPT history search](https://help.openai.com/en/articles/10056348-finding-your-chats-projects-and-files-in-chatgpt) | Search the archive explicitly, see which results are archived and open a match without restoring it. Leave ordinary search scoped to active conversations. |
| 12 | Saved searches | [GitHub saved searches](https://docs.github.com/en/search-github/github-code-search/using-github-code-search) | Save a query by choice, reopen it after restart, rerun it against current history and remove it. Avoid automatically retaining search terms. |
