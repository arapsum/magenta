# Desktop roadmap after repeatable tasks

Research and implementation plan · 22 December 2026

The [first nine milestones](feature-milestones.md) connect chat, project
work and saved results. This round addresses three recurring problems.
Where did I leave that answer? How can I try another version without losing
work? What data am I sharing or keeping?

The references below are first-party documentation. They describe useful
interactions, with no assumption of identical storage, pricing or permissions.
Each row is one feature. Each group gets a local verification pass before
the next begins.

## J · Find saved work

Keep common actions inside the existing tab strip, finder and notes panel.
A window pin, a saved message and an editable document have different
lifetimes. Keeping them separate avoids duplicate chats and copied answers.

| Feature | Reference | Acceptance check |
| --- | --- | --- |
| J1 · Pin and order open tabs | [VS Code pinned editors](https://code.visualstudio.com/docs/configure/custom-layout) | Keep selected tabs together at the front of the window. Reordering preserves drafts and running replies. Sidebar pins stay independent. |
| J2 · Find and reuse notes | [Open WebUI notes](https://docs.openwebui.com/features/notes/) | Search saved titles and current Markdown, then open a matching note as an editable draft. Keep the source, old revisions and existing draft intact. |
| J3 · Message bookmarks | [Msty conversation bookmarks](https://docs.msty.ai/studio/v3/conversations) | Save a link to a specific question or answer. Filter and return to it across pages and restarts. Deletion removes the link. Branches inherit no bookmarks. |

**Delivered** · [Window tabs](../README.md#conversation-tabs),
[working notes](../README.md#working-notes) and
[bookmarks](../README.md#message-bookmarks). Twenty desktop tests passed
for tabs, notes, bookmarks and the existing finder. Both storage adapters
passed the [bookmark checks](../crates/storage/test/bookmarks.rs),
including restore with reused message IDs. X11 kept a pinned draft at
the front while a third tab moved, recovered two bookmarks in one chat
and opened a note after restart by matching text inside a code block.
The copied draft matched the original Markdown byte for byte.

## K · Reuse and revise

Build on the same navigation, template and branch code. Every action below
is local and leaves the final send to the user.

| Feature | Reference | Acceptance check |
| --- | --- | --- |
| K1 · Action palette | [Msty keyboard commands](https://docs.msty.ai/studio/v3/settings/keyboard-shortcuts) | Find app actions by name, see shortcuts and run a choice from the keyboard. Escape restores focus. Keep commands that require confirmation behind their normal review screens. |
| K2 · Portable prompt libraries | [Open WebUI prompt import and export](https://docs.openwebui.com/features/prompts/) | Export named templates to versioned JSON. Preview and validate an import, handle duplicates explicitly and avoid overwriting other edits. Exclude filled values, credentials and run history. |
| K3 · Edit a question in a branch | [Msty edit as branch](https://docs.msty.ai/studio/v3/conversations/responses-and-branches) | Start with the earlier turns and the selected question as a draft. Preserve the original answer, detach the project and run no tools. Handle the first question and older pages. |

**Delivered** · [Action palette](../README.md#action-palette),
[portable templates](../README.md#move-prompt-templates-between-libraries)
and [branch editing](../README.md#branch-and-compare). The combined desktop
suite passed 29 tests, with another 11 for prompt validation and 13 for
storage and history. On X11, F1 opened the library. Import kept a conflicting
name and added the new template. Export produced a private JSON file with
the original placeholders. Editing the first question recovered its text
in a new draft without sending another request.

## L · Control context and retention

Leave the provider and defaults unchanged. Make usage inspectable before
introducing new ways to send and discard context.

| Feature | Reference | Acceptance check |
| --- | --- | --- |
| L1 · Reply details and usage | [Msty Nexus token split](https://docs.msty.ai/nexus/usage) | Inspect the saved model and provider-reported input and output counts. Explain missing data and avoid inferring a bill. Reopening a saved reply gives the same values. |
| L2 · Text file context | [Open WebUI file previews](https://docs.openwebui.com/features/chat/files-import-export/) and [Jan document context](https://docs.jan.ai/desktop/file-upload) | Choose a local UTF-8 file without granting folder access. Preview, limit and remove its contents before sending. Reject binary and oversized files. |
| L3 · Temporary chat | [ChatGPT temporary chat](https://help.openai.com/en/articles/8914046-temporary-chat-in-chatgpt) and [Open WebUI chat modes](https://docs.openwebui.com/features/chat/) | Have a text conversation in memory, cancel a reply or discard the session. Keep it out of history and recovery. Explain that the selected provider still receives messages. |

**Delivered** · [Reply details](../README.md#reply-details),
[text file insertion](../README.md#insert-a-text-file) and
[temporary chat](../README.md#temporary-chat). Ten combined desktop tests
passed, including the existing comparison and the new cancellation,
keyboard, narrow-window and sign-out cases. The application tests cover
file limits, protected paths, complete-turn selection and stream lifetime.
On X11, a saved reply reopened with 12 input and two output tokens from
the fixture. The native picker inserted the reviewed text, and one Undo
restored the original draft. Two temporary prompts sent only the expected
history to the local fixture. Both X11 and Wayland restored the original
draft on discard and showed zero saved messages after restart. The X11
check also verified formatted Markdown and code blocks.

## Verification

Use the repository's [local checks](../CONTRIBUTING.md#validate-a-change),
a disposable profile, and a scripted model. Cover keyboard navigation, narrow
layouts, switching tabs, errors and restart where applicable. Keep native
evidence separate from simulated provider tests and the
[Ubuntu release gates](../ROADMAP.md#alpha-exit-criteria).
