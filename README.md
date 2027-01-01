# Magenta

Magenta is a desktop workspace where developers, teammates and AI agents
work together on software. Start with a question, attach a project when
you need its files, and take a task from a first idea through planning,
implementation and code review.

- [Product specification](docs/product-specification.md) describes the
  proposed first stable release.
- [Non-functional requirements](docs/non-functional-requirements.md)
  define the proposed quality thresholds. The [measurement protocol](docs/performance-checks.md)
  separates the wait after Enter from project preparation and model response time.
- [Desktop screen review](docs/design-language/screens/README.md) maps the
  proposed screens to the requirements. Open the [offline gallery](docs/design-language/screens.html)
  or [walk through one task](docs/design-language/screens.html?tour=1#welcome) locally.
- [Desktop design language](docs/design-language/README.md) sets out the
  proposed visual and interaction rules. Open the [live guide](docs/design-language/index.html)
  or [compare three workspaces](docs/design-language/compare.html) locally.
  The [owner walkthrough](docs/design-language/studies.md) includes screenshots.
- [Milestone 0 wireframes](docs/wireframes/README.md) compare three layouts.
  Open the [interactive prototype](docs/wireframes/workspace.html) locally
  in a browser or follow the [static walkthrough](docs/delegation-walkthrough.html).
- [Architecture](ARCHITECTURE.md) maps that workflow to the current code
  and explains how local work could move to a persistent host.
  [AR-01](ARCHITECTURE.md#ar-01-extensibility) requires extensibility
  through ports and adapters. The [extension study](docs/extension-study.md)
  explains which integrations can use those boundaries.
- [Stable release plan](docs/stable-release.md) orders the proposed work
  and identifies what each step must demonstrate.
- [Functional requirements](docs/functional-requirements.md) describe
  what the current Alpha supports.

The first Alpha candidate is **`0.1.0-alpha.1`** and is not yet released. Its
support target is Ubuntu 24.04 on Wayland and X11. Read
[Alpha limitations and privacy](docs/alpha.md), [release notes](CHANGELOG.md),
and [contribution guidance](CONTRIBUTING.md) alongside the [Alpha roadmap](ROADMAP.md)
and the [desktop feature milestones](docs/feature-milestones.md).
The [second round](docs/desktop-round-two.md) covers nine more features.
The [third round](docs/desktop-round-three.md) focuses on working across
chats and files.

![Magenta conversation with structured Markdown, code, and the two-row composer](assets/magenta-conversation.png)

Magenta is experimental native Linux software written in Rust with GPUI
through [GPUI Kit](https://github.com/longbridge/gpui-kit), pinned to
`0.9.0`. The production provider is OpenAI
through ChatGPT browser sign-in. [Provider settings](#choose-a-provider) also
offer experimental chat with Claude or a local Ollama model.

## Start here

Use Rust **1.99.1**, selected by [rust-toolchain.toml](rust-toolchain.toml) and
used by [CI](.github/workflows/ci.yml), and install
the native Linux dependencies in the [development guide](docs/development.md).
Then run from the repository root:

```bash
cargo run --locked
```

Use **Chat setup** in your first conversation to connect your ChatGPT account
and confirm a usable model. **Ready** means you can chat. Expand **Project
tools** to check file access, commands and sandbox support when you need them.
You can revisit these checks in **Settings → Setup & readiness**.
Finish sign-in in the newest browser tab within five minutes. If your keyring
is unavailable, unlock it and choose **Retry keyring**. If **Disconnect**
fails, choose **Retry disconnect** after unlocking it. The saved account
may otherwise return when you restart.

Start with a question or an image. For one document,
[insert a text file](#insert-a-text-file). To give the agent access
to a folder, choose **Attach project** in the composer or **… → Attach to
current chat** beside the project. **Files** opens the explorer and **Changes**
shows Git changes. Use the folder name in the composer to switch projects or
**Detach project** (×) to continue without file tools. Your prompt, images,
selected command, and explicit model and effort choices stay in place.

Press **Enter** to send or **Shift+Enter** to add a line. **Preparing
project…** means Magenta accepted your message and is setting up the turn.
Your draft stays visible until the turn starts. If setup fails, you can
edit it and try again. A new empty folder works without a Git repository
or a download of the local search model.

Magenta saves the conversation's project when you send the next message.
Attaching a folder can include relevant project context even in a general
question. Detaching it stops further access to the folder. Earlier messages,
including any project details they contain, stay in context. Choose **New chat**
to start with separate history.

On the start screen, hover over a suggestion to read the prompt or use
**Show other suggestions** to cycle through ideas. Pick one to fill the
draft for review. You decide when to send it.
As you type, the model and send controls stay below the text. For a longer
message, the editor grows above them. In a narrow pane the folder icon
attaches a project and the **+** menu includes the prompt library.

Open the model picker below the draft and search by name or model ID.
Use ↑ and ↓ to highlight a result. Press Enter to preview the choice.
Check the context window, maximum output and description when available,
then pick a supported effort. Confirm with **Ctrl+Enter** or the button
at the bottom. **Escape** cancels the change and leaves the draft intact.

On larger windows, the start screen shows up to three recent chats below
an empty draft. Attach a project to see chats from that folder. With no
project attached, only chats without a project appear. Choose **Search all
chats** to look beyond that list.

### Choose a provider

**Settings → Providers** shows the current destination. Select a provider
and restart Magenta to switch. The composer shows the active destination
while a change is pending. A failed request stays with the chosen provider.
To continue a chat saved with a different provider, switch back and restart.
To send just one question elsewhere, use [Reuse prompt](#reuse-a-prompt)
and review the new draft before sending.

| Destination | Setup and capabilities |
| --- | --- |
| OpenAI · ChatGPT | The default. Connect in the browser for chat, images and project tools. |
| Anthropic · Cloud | Preview. Make `ANTHROPIC_API_KEY` available to Magenta at launch. Messages and supported images go to Anthropic. [API access](https://platform.claude.com/docs/en/api/getting-started) can incur charges. |
| Ollama · Local | Preview. Install a chat model and [disable Ollama cloud features](https://docs.ollama.com/faq#how-do-i-disable-ollamas-cloud-features) with `OLLAMA_NO_CLOUD=1` on the **server**. Magenta accepts text models only at `127.0.0.1:11434` and requires the server to confirm local-only mode. |

Both previews support streaming, cancellation, comparisons and `/explain`.
Built-in project agents require OpenAI. Existing project reviews remain available
in the inbox. Use **Reload models** after starting Ollama or installing a
model. See [what leaves the device](docs/alpha.md#network-and-diagnostics)
before using previews with sensitive data.

### Run a coding CLI

Choose **Coding agents** in the sidebar or press **F1** and search for it.
Select the working folder and review an installed CLI. Native sessions can
stream text, show tool requests and resume supported histories. In a
**Terminal** session, use **Alt+G** (**Option+G** on macOS) to switch between
direct keyboard input and a chat composer connected to the same process.
Magenta's chat account is optional.

Open [Configuration](docs/coding-agents.md#choose-a-default-in-configuration)
from the sidebar or search for it with **F1**. Find installed and missing
agent profiles, pick a default, select a chat provider or edit prompt
templates. **Back** returns to your chat or agent. Switching views keeps
running sessions and unsent drafts in place.

These programs run with your local permissions and can edit files directly.
Check the executable, arguments and working folder before you start.
See [Coding agents](docs/coding-agents.md) for supported profiles, task
delegation, Git review and the limits of recovery.

### Conversation tabs

Use **+**, **New chat** or **Ctrl+T** (**Cmd+T** on macOS) to focus the
blank chat in this window. If there isn’t one, Magenta opens one. A tab
with a draft, attachment, command or project keeps its own place.

Pick a saved chat in the sidebar or search to focus its tab. If it needs
a new tab, Magenta uses the current one when it is still empty.
The arrow beside **+** lists
open conversations and actions for the selected chat. Saved tabs show the
model family’s logo or the provider’s icon. Hover over a tab title for the
saved model ID. A blue pen marks unsent drafts. A count beside the arrow
tells you how many tabs are hidden.

Magenta uses the opening words as a temporary title. If naming is
interrupted, Magenta tries again after a successful reply. To name the
chat without sending another message, connect its original provider,
open **…** beside the chat in the sidebar and choose **Generate title**.
The action appears only for chats awaiting a name outside the archive.
**Rename** sets your own title and ends automatic naming for that chat.

Click a date heading in the sidebar to fold that group for this window.
Its count shows how many chats are hidden. Ongoing work and pending reviews
stay visible. Search still finds chats in folded groups.

| Action | Linux | macOS |
| --- | --- | --- |
| New tab | Ctrl+T | Cmd+T |
| Next or previous tab | Ctrl+Tab or Ctrl+Shift+Tab | Ctrl+Tab or Ctrl+Shift+Tab |
| Move within the pinned or unpinned tabs | Ctrl+Shift+Page Up / Page Down | Cmd+Shift+Page Up / Page Down |
| Toggle split view | Ctrl+Alt+S | Cmd+Alt+S |
| Focus the other pane | F6 | F6 |
| Open Session board | Ctrl+Alt+B | Cmd+Alt+B |
| Jump to attention | F8 | F8 |
| Search open tabs | Ctrl+Shift+A | Cmd+Shift+A |
| Switch projects | Ctrl+Shift+O | Cmd+Shift+O |
| Go to latest unread reply | Ctrl+Shift+U | Cmd+Shift+U |
| Open the action palette | F1 | F1 |
| Temporary chat | Ctrl+Shift+M | Cmd+Shift+M |
| Open message bookmarks | Ctrl+Shift+B | Cmd+Shift+B |
| Close tab | Ctrl+W | Cmd+W |
| Reopen closed tab | Ctrl+Shift+T | Cmd+Shift+T |
| Previous or next question | Alt+Page Up / Page Down | Option+Page Up / Page Down |
| Find in conversation | Ctrl+F | Cmd+F |
| Quick open a project file | Ctrl+P | Cmd+P |
| Search project contents | Ctrl+Shift+F | Cmd+Shift+F |
| Back and forward in files | Alt+Left / Right | Cmd+[ / Cmd+] |
| Open prompt library | Ctrl+Shift+P | Cmd+Shift+P |
| Export saved conversation | Ctrl+Shift+S | Cmd+Shift+S |

Choose **Pin tab** from the arrow menu to keep that tab in the first group.
Move it left or right within its group. **Unpin tab** brings it back to
the other tabs. Reopening a closed tab restores the draft without the pin.
Sidebar pins still control
which saved chats stay at the top of history.

When the workbench has focus, next, previous and close act on file tabs.
You can also close a conversation with its **×** or a middle click. Closing
keeps the chat in history and lets a running reply finish. Closing the last
tab leaves an empty chat. Reopen a closed draft from the arrow menu or
with the shortcut before you close the window.

A green dot marks a reply that finished in another tab. A failed reply
also appears in the unread list. Press **Ctrl+Shift+U** (**Cmd+Shift+U**
on macOS) repeatedly to visit them, newest first. Closing a running tab
keeps the alert in the sidebar. Opening the chat clears its alert.
Unsaved replies and reviews keep their warnings until resolved. These
read markers last for the current window.

### Search open tabs

Press **Ctrl+Shift+A** (**Cmd+Shift+A** on macOS) or choose **Tabs**
in the finder. Search a title, project name, model or words anywhere in
an unsent draft. Use ↑ and ↓, then Enter to focus a result. The tab
number and **Current** label distinguish tabs with the same name.

Try `is:draft budget` or combine `is:pinned` with `is:unread`. Other
filters include `is:active`, `is:running`, `is:review` and `is:failed`.
Draft search stays in this window. It skips closed tabs, saved history
and file contents.

Press **F1 → Review idle tabs** or type `is:idle` in the tab search.
Narrow the list by title, review the count, then click **Close … tabs**.
The current chat, the other split pane, pinned tabs, drafts, attached
projects, active runs, unread replies and unresolved reviews stay open.
Closing a tab keeps saved chats in history. **Ctrl+Shift+T** reopens the
most recently closed saved chat.

### Split view

Choose **Split conversations** in the title bar to read the previous tab
alongside the focused chat. With only a blank chat open, start a draft
or open a saved conversation to enable Split. With a single conversation,
Split opens a blank chat on the right. Drag the divider to resize the
panes. Each side keeps its own draft and continues to receive replies.

To choose the other pane, search open tabs with **Ctrl+Shift+A** and
select **Open beside current chat** or press **Alt+Enter**. On macOS
use **Cmd+Shift+A** and **Option+Enter**. The focused chat stays on its
side. The previously displayed chat remains open in the tab strip.

Click the other header or press **F6** to write there. You can scroll
and copy on the reading side. Focus that side to send, edit or review a
tool request. Selecting a third tab replaces the focused side. Use the
focused header to stack panes, swap them or zoom in and restore the pair.
Narrow windows and open workbenches stack the chats when space permits.
Short windows keep both headers visible for switching. **Exit split view**
keeps both tabs open.

### Session board

Open **Session board** in the title bar or press **Ctrl+Alt+B**. Find open
chats and background work grouped by state. **F8** cycles through decisions
that need you, including pending work from closed tabs.

Use **Prepare drafts…** to place a shared instruction in selected idle chats
with empty composers. Open each chat to edit and send its copy separately.
See [Session board and conversation panes](docs/session-board.md).

### Activity history

Choose the chart icon in **Search chats** or use **F1** to open a view.

- **Activity insights** shows saved replies, failures and reported usage
  for the past 7 or 30 days, grouped by model and project.
- **Tool activity history** finds tool events across chats and opens the
  original reply. Choose **Issues** to narrow the results.
- **Reference another chat** previews a short excerpt from a saved chat.
- **Open external session** reads a Claude Code or Codex JSONL file you choose.

Both readers can add a removable quote to your draft. Review the text before
sending it. See [Activity history](docs/activity-history.md) for file limits,
privacy, and how Magenta counts usage.

### Activity view

Open the tab menu and choose **Activity view**, or search for the view
with **F1**. Each open tab has its own setting.

- **Standard** folds completed timelines into a summary line.
- **Quiet** hides successful steps when there is a final answer. Live
  work, failed steps, outstanding reviews and approvals remain visible.
- **Expanded** opens completed timelines. You can still collapse an
  individual timeline or inspect the details of a step.

Changing views keeps conversation history and model requests intact.

### Action palette

Press **F1** or open **Search chats → Actions**. Type a name, shortcut or
keyword, use ↑ and ↓ to select an action and press Enter. Try `template`
to open the prompt library, `approval` for the inbox or `JSON` for
conversation export. Export and Find appear when a saved chat is ready.
Escape returns to the previous control. Actions that send text or write
files still require a separate choice in the screen they open.

### Find and archive

Scroll the chat or move the pointer to the middle of its right edge.
One short line appears for each prompt on the current page. Hover a
line to preview the question, then click to jump. From the keyboard,
Tab to the prompt list and use **↑** and **↓** to preview or **Home**
and **End** to reach either end. Press **Enter** to jump or **Escape**
to leave. For a section inside a reply, open **More reply actions →
Jump to heading**.

When a page has multiple questions, open **Questions on this page** in
the tab menu to jump to one by its opening words. Wide title bars also
show a speech bubble for this list. For questions on other pages, use
the keyboard shortcuts or Find.

Use **Alt+Page Up** to jump to the latest question on the current page.
Repeat to move backward, or use **Alt+Page Down** to move forward.
On macOS use **Option**. The same actions appear under **F1**.
Magenta marks the selected question, skips answers and loads adjacent
pages as needed. Moving past the last question returns to the bottom.

With a saved conversation focused, press **Ctrl+F** (**Cmd+F** on macOS).
Find searches the whole thread, ignoring case and counting each matching
message once. Use **Enter** or **Shift+Enter** to move forward or back.
The bar shows your position, the author and a matching snippet.
The conversation highlights the message.
Press **Escape** to close Find. Choose **Return to latest** to continue
writing if you're viewing an older page. Your draft and file views stay open.

Choose **Archive** in the sidebar **…** or tab menu to hide a conversation
from recents and ordinary chat searches. Select **Archived** in the sidebar to browse
it and **Restore** to resume sending. Archiving keeps messages, images and
open tabs. Finish pending replies, saves and reviews before archiving.
A recovered review in an archived chat also appears under **Needs attention**.

### Filter and save searches

Open **Search chats** with **Ctrl+K** (**Cmd+K** on macOS). Choose a filter
or type it alongside a phrase. For example, `from:assistant has:code layout`
finds replies containing both “layout” and a fenced code block. The finder
shows the newest matching message in each chat. Press **Enter** to jump to it.

| Filter | Searches |
| --- | --- |
| `from:me` or `from:assistant` | Your messages or the model’s replies |
| `has:code` or `has:image` | Fenced code blocks or attached images |
| `since:week` | Today and the preceding six local calendar days |
| `since:2026-12-01 before:2027-01-01` | December 2026, by local message date |
| `is:archived` | Archived chats only. Opening a result keeps it archived. |

Use the bookmark next to the search field to save a query locally.
Open **Saved**, select a query with ↑ or ↓ and press **Enter** to run it
again. A second **Enter** opens the selected result. Use **×** beside a
saved query to remove it. Magenta keeps up to 24 queries of 512 characters
each. Only queries you save are written to this library.

### Message bookmarks

Choose the star under a saved question or answer. Open **Search chats →
Bookmarks** or press **Ctrl+Shift+B** (**Cmd+Shift+B** on macOS). Filter by
chat title or message text. Use ↑ and ↓ to select, then Enter to jump to
the saved message. The finder shows the 50 most recent matches. Narrow
the search to find older results.

Select a starred message's star again to remove its bookmark. Archiving
a chat hides its results until restored. Deleting the chat removes its
bookmarks. A branch starts with its own bookmarks.

### Quote a reply

Select a passage in a completed answer, then choose **Quote in draft**
under it. With no selection, Magenta uses the whole reply. The formatted
passage appears above the input. A small **Quote** marker at the end of
your draft shows where it will go. You can type on either side of the
marker. Existing text stays intact even if you had selected it.

Choose **Edit source** (the pencil in a narrow window) to change the
Markdown in your copy, then **Apply** or **Cancel**. Click a marker or use
the arrows to review multiple quotes. The **×** removes the displayed
quote. Undo works for adding, editing and removing quotes.

After sending, use **Show more** to expand a long passage and **Show less**
to collapse it. Copying a quote gives you its Markdown. Copying the full
message includes the blockquote markers and your question.

### Ask on the side

Select text in a completed answer and choose **Ask on the side**. Without
a selection, the side chat quotes the full reply. Check the formatted
passage and model, type your question and choose **Send** or press
**Ctrl+Enter** (**Cmd+Enter** on macOS). Only the displayed passage and
your question go into the first request. The original conversation can
keep running.

Follow-ups use the same [context and retention rules](#temporary-chat) as a
temporary chat. If the first exchange was stopped or failed, Magenta
includes the passage with the next question. **Add to draft** appends a
completed answer as a quote in the original tab when its draft is available.
Discarding the side chat keeps those quotes. Review your draft before
sending it in the main chat.

### Branch and compare

- **Continue from an earlier answer.** Choose **… → Branch in new chat**
  under a completed reply. The new tab has its own history through that reply and
  its own copies of managed images. It starts with the project detached.
  Branching runs no commands or tools. **View source** returns to the
  original turn while it exists. Deleting either chat leaves the other intact.
- **Revise an earlier question.** Choose the pencil under your question.
  **Edit in new branch** keeps the earlier conversation and opens the
  selected text as an unsent draft. Its attachments and command stay with
  the original question. Add any files again and check the model before
  sending. Editing the first question opens a blank chat with the text
  prefilled. The original answer and draft stay intact.
- **Compare two replies.** Choose **+ → Compare models** in the composer,
  the two-column icon below a question or **F1 → Compare models**.

### Compare models and effort levels

1. Review the question and choose a model and **Effort** for each side.
   Search by model name or ID. **A** starts with your chat settings when
   available. **B** can use another model or the same model at a different
   effort. Switching models keeps the selected effort when supported.
   Otherwise, check the new level before sending. **Fixed by model** means
   there is only one choice.
2. To hide model details, enable **Blind comparison**. Check each input
   estimate before choosing **Send to both**. The provider
   receives only the displayed question in two separate requests. Both
   can consume quota or incur charges. Chat history, images, commands,
   project tools and saved instructions stay out of the requests.
3. In blind mode, Magenta shuffles A and B and hides their details. After both
   finish, choose **A**, **B** or **Tie** under **Prefer** to reveal them.
   **Reveal models** skips the vote. The choice lasts for this comparison
   and stays on your device.
4. Scroll either reply independently. Expand the question, copy Markdown
   or a code block, or stop either response. Choose **A** or **B** to read
   one reply at full width. **Both** shows them side by side when there is
   enough room.
5. Use **Retry** or **Rerun** on one side to request a replacement from
   the same model at the same effort. This uses one additional request
   and keeps the other reply.
6. After both answers finish, **Draft synthesis** opens a separate draft
   with the original question and both replies. Review the text and the
   receiving model before sending. The original draft stays in its tab.
7. **Edit comparison** keeps your question and selections for another run.
   Copy any results you need first. Editing clears both replies. Closing
   cancels pending requests and discards the results. Signing out stops
   both streams. Your chat draft and model settings stay unchanged.

### Reply details

In saved replies, the header on a multiline code block shows its line
count. Use the chevron to fold blocks of eight lines or more. **Copy**
still copies the whole block when folded.

The reply header shows the original model and effort when recorded. Changing
the picker for your next question leaves earlier replies unchanged. Choose
the **ⓘ** button below a saved reply for the provider, model and stop reason.
Input and output token counts appear when the provider reports them.
The counts cover the final request. A project run may have used
additional requests. Magenta leaves missing counts unavailable and does
not calculate a bill.

### Insert a text file

Choose **+ → Text file** in the composer. Select a regular UTF-8 file up
to 32 KiB. Check the entire preview for secrets. **Insert as text** places
the reviewed contents and file name at your cursor or replaces the selection.
One Undo restores the draft. Use **Cancel** to leave it untouched.

This grants no folder access. You can edit or remove the text before
sending. Once sent, it goes to the selected provider and becomes part of
saved conversation history. You can still attach a project separately.
Magenta rejects binary files, symlinks and common credential paths. These
checks cannot identify every secret.

### Temporary chat

Choose **Temporary chat** in the title bar or the tab menu, or press
**Ctrl+Shift+M** (**Cmd+Shift+M** on macOS). On wider windows the dialog
opens on the right with the selected model. Your current draft and project
stay in place. Check the provider
at the top, then click **Send** or press **Ctrl+Enter** (**Cmd+Enter** on
macOS). Enter adds a line break. No project tools or commands run.

The provider receives your message and the most recent completed turns
that fit. An estimate shows when earlier messages will be omitted. **Stop**
keeps a partial answer visible and excludes that exchange from future
requests. A session accepts 32 questions. Each reply is limited to 1 MiB.

Completed replies display selectable Markdown. Embedded images are
blocked. Copy a reply to keep its original Markdown.

Choose **Close** or press Escape, then confirm
**Discard chat** to return to your draft. Closing the app also drops the
session. Temporary chats stay out of history, reopened tabs and restart
recovery. Your provider's retention policy and any clipboard history still
apply.

### Organize projects

Use **+** beside **Projects** to register a folder and open a project draft.
Select a project name to expand or collapse its chats. For a project with
no chats, this opens a project draft. **… → New chat in project** reuses
an empty draft for that folder or creates one. Browsing projects preserves
your other chats and drafts.
To give an existing chat access to a folder, use **… → Attach to current chat**
or **Attach project** in the composer.

Use **…** on a project to pin it above recent folders, change its display
name or move it to a group. **Reset display name** restores the folder name.
Create a group from **Move to group → New group** or the folder-plus button
beside **Projects**. Collapse a group to hide its projects. Activity indicators
still show running replies, pending reviews, failed replies, unsaved work
and unread replies. Hover for details. Names, pins, memberships and group
collapse state are saved locally. Removing a group keeps its projects.
Choose **… → Project color** to mark a folder in the sidebar, tab strip,
project switcher and scoped chat search. Choose **No color** to reset it.
Use **… → Focus group** on a group to see just its projects, including
its pins. **All projects** returns to the previous grouping. Focus lasts
in the current window. Active work can still appear outside the group.

For an inactive folder, use **… → Hide from sidebar**. Open **Hidden
projects → Restore** to bring it back with its name, color, pins, group
and bookmarks intact. Hidden folders remain available in the switcher.
Forgetting a project removes its shortcut, preferences and file bookmarks.
It leaves the folder, Git branches, worktrees, project tasks and saved
conversations in place.

### Plan and review a project task

Attach a folder, then choose **Kanban** alongside **Files**, **Changes**
and **Notes** in the project panel. You can also choose **Tasks** in the
project toolbar or search for **Kanban** with **F1**. Use **List** to read
a brief beside the task list, or **Board** to see the whole project.
In a narrow window, switch layouts from the **Tasks** or **Board** menu.
Magenta remembers your choice for each folder while the window stays open.

The [Kanban board](docs/project-kanban.md) groups briefs by their last saved
step. **To plan** includes new briefs and requested changes. **Plan review**
holds saved plans awaiting a critique. **Your decision** holds reviewed
plans. **Approved** shows build progress when a plan has work items.
Approving the plan leaves the work of integrating changes to the Build queue.

Click a card or use the arrow keys and **Enter** to open it. Use **Back to
board** or **Esc** to return, then **Esc** to close. If space is tight,
expand or collapse each group by its heading. Cards move when you save a
step. Browsing the board never sends a request or approves work.

1. Write a brief with a goal, constraints and acceptance checks. **Create task**
   saves it locally. You stay the owner.
2. Choose a model and effort for **Planner** and **Reviewer**. **Plan & review**
   authorizes up to two requests. The planner gets the brief. After the plan
   saves, the reviewer gets the brief and that plan in a fresh context.
   The same model can take both roles. Neither gets file access, tools,
   chat history or your current draft.
3. Read the plan and critique. **Request changes** saves your feedback.
   **Revise & review** sends the previous plan and critique to the planner
   with the brief and feedback, then asks the reviewer about the new plan.
   Use the revision arrows to revisit earlier versions.
4. **Approve plan** records your decision. **Add to project draft** appends
   the brief, requested changes and approved plan to the current draft.
   Edit it before sending. Normal project tools and approval rules apply
   only once you send the project message.

Choose **Run in background** to keep working in another tab. A status strip
shows the project and current stage. **View task** returns to the original
project tab if it is still available. One agent pair can run on the board
at a time. If you closed that tab, reopen the project and its task board
to add the plan to a draft.

**Stop** cancels the active request. Reopen the board to resume from the last
saved step. **Run review** retries the review without regenerating the plan.
Use the copy button for a Markdown summary. **Handoff → Copy packet** puts
a versioned text packet on the clipboard after you review it. In another
project, choose **Import** and preview the new task or steps before saving.
A local approval, build queue and model settings stay on the sender’s machine.
Imports never run agents. **Delete task** asks before removing local history.
Active claims must be resolved first.

![A project chat beside a plan, reviewer feedback and the owner's approval controls](assets/magenta-project-tasks.png)

### Build an approved plan

Open **Build queue** on an approved task, then **Add item** for each piece
of work. Select its prerequisites. Each **Claim** reserves a separate Git
branch and worktree. Check the base commit and location before creating it.
**Open build chat** prepares an editable request in that checkout. Review
the draft and send when ready. You can keep multiple builds open.

Review any AgentFS changes and commit the work in the worktree. **Submit for
review** pins that commit. Inspect the diff, **Record test result** for the
check you ran and **Compare tests** across items. Passing results are
owner-entered. Check overlap warnings before approval.

**Review integration → Approve and apply patch** changes the original
checkout. Review, stage and commit the changes there. Use **Confirm project
commit** to verify the integration and unblock dependent items. **Reclaim**
releases a stalled claim and leaves its files and branch available.

![A build queue with one ready item and one waiting on it](assets/magenta-build-queue.png)

### Collaborate in a project room

Open **Project tasks → Project room**. Use **Start hosting**, then **People**
to copy a single-use invitation for a viewer, reviewer or contributor.
Share it privately. A teammate opens a local project, enters a display name
and chooses **Join from clipboard**. Rooms use a loopback listener. For
separate computers, use a private port forward to the address shown by the
host. Keep the host window open while collaborating.

- **Share task** publishes only the reviewed text. **Preview import** brings
  a shared revision onto the local task board.
- **Messages** addresses a person, planner or reviewer on one task. Reviewing
  a model prompt, running it once and posting the answer are separate steps.
- **Review** lets contributors preview a single Git diff before sharing it.
  Select a line and Shift-click another to discuss a range. Reviewers can
  add findings, reply, resolve and reopen threads.
- In **People**, opt in with **Share my activity** or **Follow** a teammate
  or agent in a separate pane. Starting a message ends following.

The host stores shared content, including addressed messages. Read the
[collaboration guide](docs/workspace-collaboration.md) for access levels,
retention, reconnecting and recovery.

![A teammate’s review thread on a shared Git diff](assets/magenta-project-room.png)

### Switch projects and search their chats

Press **Ctrl+Shift+O** (**Cmd+Shift+O** on macOS) or choose **F1 → Switch
projects**. Type any combination of words from a name, group and path. The
path distinguishes folders with the same name. Hover to see it in full.

- Press **Enter** to return to an open tab for the folder or start a
  project chat. Use the new-chat button on a result to start a separate
  draft even when a saved conversation is open.
- Press **Alt+Enter** (**Option+Enter** on macOS) or choose **… → Search
  project chats** in the sidebar to look through that folder’s saved
  conversations. Searching leaves your current draft and folder untouched.
  With a provider that lacks project tools, a project without an open tab
  goes straight to its history.
- Filter by author, date, code or images and choose **Archived** to include
  only archived conversations. **All projects** removes the folder filter
  and keeps your query. Saved searches store text only. You can run one
  within a project, then remove the folder filter to save a new query.

### Work in a separate checkout

Open **… → Linked worktrees** on a Git repository root. Check the branch and
path, then choose **Open chat** to register an existing checkout as its own
project. Browsing the list leaves the other folders alone.

For a separate branch, choose **New worktree**. Enter a new branch name and
check the proposed sibling folder or enter an unused absolute path with an
existing parent outside other checkouts. Choose **Review worktree**, check
the source commit and destination, then **Create and open chat**. The new
checkout starts at the reviewed commit. Staged, unstaged and untracked
changes stay in the original folder. Each checkout has its own project
history, instructions and context.

Creation skips checkout hooks and external filters. Repositories using Git
LFS may show pointer files until you complete their setup outside Magenta.
If checkout fails, inspect the destination and Git worktree list before
trying again. Magenta leaves any partially created branch or files in place.

### Review project changes

Click the active project’s branch and file count to open **Changes**.
Magenta checks the active checkout again when you return to the tab or
window. **Changes** also refreshes while open.
**Working tree** shows staged and unstaged files. **Branch** compares
committed work from the common ancestor of the selected local base and
HEAD to the current commit. Select a file to read its unified diff. This
leaves your branch, index and local edits in place.

Filter either list by path and status. Paths match case-insensitively,
including a renamed file’s earlier name. **Clear change filters** restores the
list. Bulk stage and unstage actions disappear when a group is partly
hidden. A commit still includes the full staged set. Check the staged count
and review all staged files before confirming.

Use **F7** or **Shift+F7** to select a hunk of a tracked text edit and
choose **Stage hunk** or **Unstage hunk**. **Mark reviewed** tracks the
version you saw. Use **Comment** on several changes and **Draft feedback**
to collect them into one editable message. **Branch → PR handoff** prepares
a Markdown summary you can copy. See [Git review](docs/git-review.md) for
the checks and limits.

For folders with tracked files that need configured external clean filters,
working-tree status can be unavailable. Open **Changes → Branch** to review
committed work. Check uncommitted work inside submodules separately.

### Browse commit history

With a Git project attached, use **F1 → View commit history** or the
commit icon in the workbench header. Type words from an author, email,
message or commit ID to filter the 100 most recent commits reachable
from the current checkout. In a file’s **…** menu choose **View file
history** to follow changes to that path across renames.

Pick a commit, then a changed file to inspect its patch. Use the arrow
keys and Enter to select, and Escape to go back a level. A merge is
compared to its first parent. The review reads local Git objects and
leaves the active branch, index and working files untouched.

### Search project contents

Press **Ctrl+Shift+F** (**Cmd+Shift+F** on macOS) or choose **F1 → Search
in project**. Select code in an open file first to search for the exact
selection. You can also use **… → Search selection in project**. Pick a
match to open the file at its line and column.

For example, search for `dispatch`, enable **Whole word**, enter
`*.rs, *.toml` in **Include files** and `tests/**` in **Exclude files**.
Turn on **Match case** to omit `Dispatch`. Search text is literal. Only
the file filters accept patterns.

Search runs locally over Quick Open’s eligible files. The query can use
up to 4 KiB. Each scan processes up to 64 MiB in total, skips files over
1 MiB and returns at most 100 matches or 128 KiB of paths and previews.
If the results are partial, narrow the search with file filters. Opening
a match reads the current file. Close a review tab for that path first
if it is displaying a proposed edit.

### Quick open a project file

With a project attached, press **Ctrl+P** (**Cmd+P** on macOS) or open
**Search chats → Files**. Type a name, a partial path or an abbreviation
such as `srclib` for `src/lib.rs`. Use the arrow keys and Enter to open
the file in the project workbench. Escape returns to your previous input.

To jump directly to a location, append a line or line and column, as in
`src/main.rs:42` or `src/main.rs:42:8`. Both start at one. A matching
literal filename takes precedence. **Copy file location** in the file
toolbar copies the relative path and current coordinates for Quick Open.

With no file open, use **Quick Open**, **Search in project**, the Git
changes shortcut or a root README when available. Recently closed files
reopen at their saved positions. The project header shows the current Git
branch when available. Click it to open **Changes**.

The **Files** tree marks the active file separately from keyboard focus.
Use the arrow keys to browse and Enter to open. Click a path segment above
the editor to reveal that folder or file. The explorer toolbar can reveal
the active file, collapse all folders or refresh files and Git status
without reloading the open editors.

A dot beside a folder means it contains changes. File markers show added
**A**, modified **M**, deleted **D**, renamed **R**, untracked **?** or
conflicted **!** paths. For a partially staged file the staged marker
comes first, followed by the working tree marker. Each path counts once.

The active tab is underlined. Hover for its full path. The footer shows
the language and current line and column. **Wrap** toggles long lines for
just that file. On wide windows, **Expand code view** hides the chat and
**Restore chat and code** brings back the same draft and editor.

After closing a regular file, choose **Reopen file** in the workbench or
**F1 → Reopen closed file**. Magenta remembers the last 16 paths and
cursor positions in that tab and reads each file again when reopened.
Changing projects clears the list. Diff previews stay out of it.

The picker lists local names on demand. It skips hidden and ignored files,
common build folders, credential paths and symlinks. It shows up to 60
matches and reports incomplete listings. The scan stops at 8,192 files,
32,768 visited entries or 2 MiB of paths. Closing the picker drops its
list. Opening a file leaves it out of the prompt.

### Preview plans and data

In a Markdown file, choose **Preview**, select a passage and choose
**Annotate selection**. Open **Annotations → Add to draft** to collect
feedback with its file path and line numbers. In a CSV or TSV file,
choose **Table** to page through the data and copy individual cells.
**Source** takes you back to your editor position.

In a completed chat reply, choose **View chart** below a compatible
numeric table. Pick a numeric column to compare values. The original table
stays visible. See [Project file previews and answer charts](docs/file-previews.md).

### Return to a line

Open **File bookmarks** in the workbench header. Give the current line
a name of up to 80 characters and press Enter. The same button shows
saved locations even with no file open. Select a bookmark to jump to it,
or use its pencil and trash buttons to rename or remove it. Saving again
at the same line updates its label and column.

Up to 256 bookmarks per project survive restarts. Magenta stores the
relative path, line, column and name locally. Coordinates stay fixed if
a file moves or edits shift its contents.

Use **Back** and **Forward** in the workbench to retrace the last 64
jumps, including moves within one file. A new jump clears forward
history. Open the file’s **… → Pin file** to keep it at the front of the
tab strip. **Close other unpinned files** keeps the active file, pinned
files and review tabs. These pins and navigation history last for the
current workbench. Changing projects clears them.

See the [first twelve project workflows](docs/desktop-projects.md) and
[second twelve](docs/desktop-projects-two.md), plus the
[workbench design and verification guide](docs/project-workbench.md).

### Project context

1. With a project attached, open **Files**, open a file and optionally
   select text. Check the line range on the attach button, such as
   **Attach L4–9**. With no selection, **Attach file** includes the whole
   file. Attaching code restores a hidden chat. Review the source, text
   and estimated input cost in the composer. Click the source to toggle
   its preview or **×** to remove it. In the preview, **Explain**, **Review**
   and **Suggest tests** append an editable question about that source and
   line range to the draft. The code stays in the removable attachment.
   Undo removes the question. Check the text before sending.
2. Attach up to four excerpts to a turn. Each must fit in 8 KiB including
   the encoded source label and text. Use regular, unprotected UTF-8 files
   up to 1 MiB. If a file changes, reopen it and attach the new version.
   Switching or detaching the project clears the excerpts.
3. Choose **Instructions** beside the project controls. **Save for project**
   stores up to 8 KiB of plain text locally for future messages in that
   folder. Save an empty value to clear it. **Use once** and **Skip this turn**
   change only the next message. **Use saved** cancels an override.

The agent receives attached excerpts as data alongside your question.
Automatic project retrieval can still supply additional context. Excerpts
and project instructions apply to new messages only. Retry and Regenerate
check the original project and omit these additions. Earlier answers may
still quote the text. Avoid including secrets.

### Discuss a change

If a project review and its diff fit together with the sidebar hidden,
Magenta folds the sidebar when opening the change. Use **Toggle sidebar**
from **F1** to restore it. On smaller screens use **Close code view** to
return to the review controls.

In the workbench **Diff** view, use the previous and next change arrows
to select a hunk. Choose **Ask about this change** to preview its path,
position and patch in a [side chat](#ask-on-the-side). Check the quoted
lines and type a question before sending. This keeps other hunks and
project context out of the request and leaves the working tree untouched.
Protected paths, binary changes and passages over 8 KiB are unavailable.

### Review inbox

Choose **Review inbox** in the sidebar or press **Ctrl+Shift+I**
(**Cmd+Shift+I** on macOS). A wide inbox lets you preview a request
beside the list. Use **Tab** and **Enter** to change the preview, then
open the original message when ready. A compact inbox opens it directly.
Project labels include enough of the path to distinguish folders with
the same name. Recovered reviews can reopen a closed chat. **Needs attention** groups
owner questions, permission requests, failed saves and staged edits. **In progress** shows
running responses. Resolve each request in the conversation. Opening an
item grants no permissions.

When an agent asks a question, read the remaining round and tool limits
before replying. No monetary budget is enforced. Your answer resumes the
waiting run once. Closing the conversation tab leaves it in the inbox.
Stopping the run or quitting the app ends the question. On restart, review
any recovered edits before starting new work.

If a decision failed to save, retry it there. Magenta retries the record
of the decision without applying the change twice. Later reviews for the
same chat wait until the current decision is saved.

### Working notes

Choose **… → Create note** on a saved reply. Keep the whole answer or use
**Choose code block…** to start from a fenced block. Edit the title and
Markdown, then choose **Save revision** or press **Ctrl+Enter**. The note
keeps a link to that reply. Editing a note leaves the transcript and
project files alone.

Choose **Notes** in the title bar or project panel, **Working notes** in
the tab menu, or press **Ctrl+Shift+N**. Notes opens beside the conversation
when there is room. Switch to another panel and back to keep editing.
The list shows the revision count and an excerpt
from the latest version. Type to search titles and the current Markdown.
Press ↑ or ↓ to select a note, Enter to edit, or **Ctrl+Enter** to open
the saved body as a fresh draft. The draft starts without project access
or attachments. In the editor, save changes before choosing **Open as draft**.

Choose **Preview** to read unsaved Markdown with formatting. Switch back
to **Edit** to keep writing. **Quote in draft** appends the saved body to
the draft in the tab where you opened Notes. You can edit or remove that
copy before sending it. Later note revisions leave it unchanged.

Use **Compare revisions** to see added and removed lines from an earlier
version. Large comparisons may omit the line view while keeping the
earlier revision available for restore. **Restore earlier revision**
makes a new saved copy and keeps both versions.
**View source** opens the saved reply if it still exists.
**Save Markdown as…** exports the saved body to a new file. Use **Cmd**
in place of **Ctrl** on macOS.

### Reuse a prompt

Choose **… → Reuse prompt in new tab** under one of your messages.
Magenta puts the text in a fresh, editable draft and waits for you to send it.
The original chat and its draft stay in place. The new tab starts without
history, images, a project, a selected command or a retry target. As with
other tab switches, switching away cancels a pending model retry.

### Prompt library

Choose **Prompts** beside **+** in the composer or press **Ctrl+Shift+P**
(**Cmd+Shift+P** on macOS). In narrow windows choose **+ → Prompt library**.
For a full workspace view, open **Configuration → Prompts**. You can use
the library while signed out.

1. Choose **New prompt** or **Save current draft** in the library. You can
   also choose **… → Save to prompt library** under a question you sent. Only
   the text is copied. Give the template a unique name of up to 100 characters.
2. Write a prompt such as `Explain {{topic}} to {{audience}}. Give one example of {{topic}}.`
   Choose **Save and preview**. Fill in each field once and check the result
   as you type. To get started with an empty library, choose **Try an example**.
3. Choose **Insert at cursor** or **Replace selection** to update your draft
   in one undoable edit. **Open in new tab** starts a separate text-only
   draft. Review the draft and send it when ready.

Search matches words across names and prompt text, ignoring case. Each row
shows **Ready** or the number of distinct fields to fill in. Use ↑ and ↓
to choose a result and Enter to preview it. The preview also offers **Edit**,
**Duplicate** and **Delete**. Escape goes back. **Ctrl+Enter** (**Cmd+Enter**
on macOS) saves in the editor and inserts in the preview.

Variable names are case-sensitive. They can contain letters, numbers, spaces,
underscores and hyphens. Repeated names share a value. Write `\{{topic}}` to
insert the literal text `{{topic}}`. Values are plain text and must contain
at least one non-space character. A prompt supports up to 32 distinct variables
and 1 MiB of expanded UTF-8 text.

Templates are stored locally in plain text. Avoid saving secrets. Filling in
a preview leaves the template unchanged. Deleting a template leaves existing
drafts and messages intact.

### Move prompt templates between libraries

In a narrow window, use the down arrow beside search for **Import JSON…**
and the up arrow for **Export JSON…**.

Choose **Export JSON…** to save all names and bodies
to a new file. This plain-text file can contain sensitive text. It excludes
filled variables, project access and chat history.

Choose **Import JSON…** and select a Magenta prompt library. Inspect the
template bodies and review the counts. **Import new prompts** adds only
new names. Matching and conflicting names are skipped. If another window
changed the library, choose **Reload and review** before confirming again.
Version 1 accepts up to 1,000 templates in a file up to 4 MiB, with unique
names and the usual template limits.

### Run a saved task

Fill in a saved template and choose **Run task…** (**Run…** on narrow
screens). Check the expanded text, provider, model and estimated input.
**Chat only** starts a fresh conversation without attachments or tools.
With a registered project and a compatible provider, choose **Project
review** to allow read-only access to the displayed folder for this run.

Select **Run once**. Follow the response from the [review inbox](#review-inbox)
or stop it from the conversation. Each run appears under **Task · name**.
The original draft stays in its tab. Runs require confirmation each time,
including after an interruption. See [task permissions and scheduling](docs/repeatable-tasks.md).

### Export a conversation

Open **…** beside a saved chat in the sidebar, or use the arrow beside **+**
for the current chat. Choose **Export conversation…**. The initial selection
includes the title and all saved messages across pages.

1. Choose **Markdown**, [**JSON**](crates/application/README.md#transcript-format)
   or **HTML**. The HTML file opens offline in a browser. Code and markup
   in messages appear as text.
2. To share an excerpt, use **Choose messages**. Check the messages you
   want to share or move with ↑ and ↓ and press **Space** to toggle one.
   The excerpt keeps the original message order and uses a generic title
   and filename.
3. Use **Preview export** to inspect the exact output, including HTML source
   for a web page. **Back** lets you adjust the format or selection.
   **Copy** puts the reviewed text on the clipboard. **Save as…** writes
   it to a new file and leaves existing files untouched.

The export labels stopped and failed replies and counts omitted images.
Finish or stop any active reply and retry a failed save first. You can still
export another saved chat while that reply is running.

Drafts, image files, project settings and tool activity stay out of the
export. **Review the title and messages before sharing.** They can still
contain private details, code or paths. Deleting the chat leaves exported
files and clipboard copies in place. See the [backup guide](docs/alpha.md#local-data)
for preserving images and other app data.

## Current features

- Streaming chat with cancellation, Markdown, syntax-highlighted code, inline
  code, copy actions, and inline/display math rendered with RaTeX.
- Up to four local image attachments per message, with validation and
  managed copies so moving the original file does not break history.
- Local Turso history with pins, rename, confirmed deletion, generated titles,
  [find and archive](#find-and-archive), and navigation to matched messages. Pages contain up to
  50 messages. The conversation view retains at most 150 rendered messages.
- Model-aware context budgeting that selects recent whole turns independently
  of the visible page and indicates when older context was omitted.
- Conversation tabs with independent drafts, optional project access, model
  and effort choices, and indicators for running replies, reviews and failed saves.
- A [searchable prompt library](#prompt-library) with named templates,
  reusable variables and live insertion previews.
- [Filtered history and saved searches](#filter-and-save-searches) across active or archived chats.
- [Message bookmarks](#message-bookmarks) for questions and answers across chats.
- [Conversation branches and temporary model comparisons](#branch-and-compare).
- [Explicit file excerpts and project instructions](#project-context).
- A [review inbox](#review-inbox) across chats and projects.
- [Working notes](#working-notes) with search, reuse, Markdown export and revision history.
- [Provider selection](#choose-a-provider) with separate model defaults.
- [Project groups and pins](#organize-projects), [project search](#switch-projects-and-search-their-chats),
  [linked worktrees](#work-in-a-separate-checkout) and a read-only code workbench
  with a collapsible explorer, independent file tabs, breadcrumbs, search, and
  folding. Each open conversation keeps its own workbench when you switch tabs.
- File and unified-diff view modes for agent changes, change status, hunk
  navigation, and a per-tab view selection. Review diffs in the read-only
  workbench and approve changes in the conversation.
- A [Changes panel](#review-project-changes) with branch comparison, status and
  path filters, unified diffs, stage and unstage actions, and confirmed commits.
- Workspace listing, literal/semantic search, bounded reads, file and directory
  creation, and patch previews. Approved edits are staged in AgentFS for a final
  Apply or Discard decision. Ordinary edits can be approved individually or for
  the current run. Protected reads still need individual approval.
- An animated pixel-grid loader and an expandable activity rail with Steps,
  Reasoning, Search, and Tools views, bounded details, real project search
  matches, and automatic collapse when the response reaches its final answer.
- Persistent, categorized response failures with relevant recovery actions,
  preserved partial output, and copyable, allowlisted diagnostic details.
- Provider-advertised `/plan`, `/review`, and `/explain` commands with a
  searchable, keyboard-accessible palette, one-turn command persistence, and
  read-only project tools for planning and review.
- Near-black and white themes, restrained magenta accents, and
  separate UI, code, and math typography preferences in a TOML-backed settings
  window.

The sidebar header stays visible as history scrolls. As tabs fill the
title bar, the notes and temporary chat shortcuts switch to icons and
then give way to tabs. Both commands stay in the tab menu.

[Dark start screen](assets/magenta-start-dark.png) ·
[Light start screen](assets/magenta-start-light.png) ·
[Project attached](assets/magenta-start-project.png) ·
[Temporary chat in dark](assets/magenta-temporary.png) or [light](assets/magenta-temporary-light.png) ·
[Activity timeline](assets/magenta-activity.png)

![A pending change beside its conversation and draft](assets/magenta-code-workbench.png)

These interface previews use in-memory example conversations and account data.
See the [twelve latest improvements](docs/desktop-design.md#twelve-more-desktop-improvements),
[full gallery](docs/desktop-design.md#native-previews) and
[preview instructions](crates/ui/README.md#interface-previews) to regenerate them.

## Documentation and crate ownership

Each crate has a guide to its responsibilities, public API, source layout, and
verification commands. The package names below are also the names accepted by
`cargo -p`.

| Crate | Responsibility | Direct internal runtime dependencies |
| --- | --- | --- |
| [magenta-core](crates/core/README.md) | Domain values, ports, stream contracts, context budgeting | None |
| [magenta-application](crates/application/README.md) | Sending, regeneration, retry, agent orchestration, history and project workflows | core |
| [magenta-providers](crates/providers/README.md) | ChatGPT authentication, Claude and Ollama previews, model discovery, streaming and deterministic tests | core |
| [magenta-storage](crates/storage/README.md) | Turso history and agent data, legacy SQLite, embeddings, attachments, TOML settings | core |
| [magenta-workspace](crates/workspace/README.md) | Workspace access, AgentFS review, code indexing, repository operations, Bubblewrap commands | core |
| [magenta-agents](crates/agents/README.md) | CLI discovery, ACP and Codex connections, terminals and recovery metadata | None |
| [magenta-ui](crates/ui/README.md) | GPUI conversations, composer, workbench, Changes panel, themes and settings | agents, application, core |
| [magenta-desktop](crates/desktop/README.md) | `magenta` executable, adapter wiring, assets, windows and diagnostics | application, core, providers, storage, ui, workspace |

The [workspace feature map](docs/workspace-round-two.md) links the ten
reference products to sixteen features and their acceptance checks.

See also the [development guide](docs/development.md),
[error-handling guide](docs/error-handling.md),
[threat model](docs/threat-model.md) and [release guide](docs/releasing.md). Generate the API reference with:

```bash
cargo doc --workspace --locked --all-features --no-deps
```

Cargo's default workspace member is `magenta-desktop`. Use `--workspace` when
you intend to document or test every crate; `--all-targets` alone does not select
all workspace packages.

## How a conversation runs

The desktop crate constructs concrete providers and stores and injects their
core traits into the application and UI. Core does not depend on GPUI, HTTP, or
SQLite. Application code uses ports rather than concrete adapters.

1. A workflow validates the request and asks storage to prepare a durable turn.
2. Storage selects budgeted context and commits the user message and a streaming
   assistant placeholder before provider work starts.
3. The UI consumes the returned stream, batches visual updates, and owns its
   cancellation lifetime. Agent runs additionally process tools and approvals.
4. Completion, cancellation, or failure saves the terminal message. Reasoning
   summaries and observable tool transitions are grouped into the assistant's
   Thinking timeline; individual text deltas do not write to SQLite.

Retry appends a new assistant attempt while retaining the failed response and
excluding its partial text from request context. Regeneration replaces the
addressed assistant response. Both require the same project access as the
original response. After changing projects, send a new message instead.
**Prepare continuation** fills a draft for you to review before sending.

## Local data and settings

| Data | Location |
| --- | --- |
| Conversations, projects, assistant traces | `<platform-local-data>/magenta/magenta.db` |
| History upgrade backups | `<platform-local-data>/magenta/app-db-backup-*/` |
| Managed image copies | `<platform-local-data>/magenta/attachments/` |
| Project memory, code index, cache and session records | `<platform-local-data>/magenta/projects/<root-hash>/agent.db` |
| Project instructions | `<platform-local-data>/magenta/projects/<root-hash>/instructions.txt` |
| AgentFS review overlays | `<platform-local-data>/magenta/agentfs/` |
| Cached embedding models | `<platform-local-data>/magenta/models/` |
| Prompt templates | `<platform-local-data>/magenta/prompts.json` |
| Saved searches and writer lock | `<platform-local-data>/magenta/saved-searches.json` and `<platform-local-data>/magenta/saved-searches.json.lock` |
| Hosted room history, private keys and per-project membership | `<platform-local-data>/magenta/rooms/` and `<platform-local-data>/magenta/room-access/` |
| Project tasks and writer lock | `<platform-local-data>/magenta/project-tasks.json` and `<platform-local-data>/magenta/project-tasks.json.lock` |
| Working notes and writer lock | `<platform-local-data>/magenta/notes.json` and `<platform-local-data>/magenta/notes.json.lock` |
| Daily rotating logs | `<platform-local-data>/magenta/logs/` |
| User preferences | `<platform-config>/magenta/settings.toml` |
| ChatGPT credentials | Operating system keyring |
| Anthropic API key | Launch environment only |

On Linux, local data normally lives under `~/.local/share` and configuration
under `~/.config`; `XDG_DATA_HOME` and `XDG_CONFIG_HOME` are respected. History,
attachments, and activity records are local and unencrypted. Selected message
context, attached images, and agent tool results are sent to the connected
provider to perform the requested work. Diagnostics have no built-in upload.

Only one instance can own a history database at a time. Before upgrading
history, Magenta saves a verified copy, including database sidecars. Older
SQLite history is retained separately. See the
[Alpha data and backup contract](docs/alpha.md#local-data).

On normal close, Magenta waits for pending saves and project reviews. After
an abrupt exit, interrupted responses reopen as stopped and unsaved output
may be lost. A failed save keeps the response visible for retry. Resolve it
before sending again in that conversation.

If Magenta closed with staged project edits, open the conversation marked
with a shield in the sidebar. **Recovered project edits** lists the saved
paths. Select a file to preview its diff, then choose **Apply to project**
or **Discard changes**. Recovery never reruns tools or writes to the project
automatically. See [review recovery](docs/alpha.md#recovering-project-edits)
if the project moved, a file changed, or Magenta closed during Apply.

Deleting a conversation removes its live records and managed image copies.
Original files, project files, working notes and earlier backups remain.
Forgetting a project removes its sidebar shortcut and keeps the folder and
conversations.

Magenta saves settings across windows. The provider choice takes effect at
restart. An OpenAI configuration can look like this.

```toml
version = 3
chat_backend = "openai"

[appearance]
theme = "dark"

[typography]
ui_font = "system-ui"
ui_size = 15
monospace_font = "system-monospace"
monospace_size = 13
math_font = "default"
inline_math_size = 13
display_math_size = 16

[generation.chat]
provider = "openai"
model = "gpt-5.4"
effort = "medium"

[generation.work]
provider = "openai"
model = "gpt-5.6-codex"
effort = "high"

[onboarding]
setup_acknowledged = false
```

The optional `generation.chat` and `generation.work` tables correspond to
**Without a project** and **With a project** in Settings. They seed new
conversations. Omitting a table selects **Automatic**, which uses the
highest-priority live model and its provider-defined default effort.
Attaching or detaching a project preserves an explicit choice or an existing
conversation's saved configuration. Supported effort strings are `none`,
`minimal`, `low`, `medium`, `high`, `xhigh`, and `max`. Non-empty provider-specific
strings are also retained as custom effort values.

The optional top-level `chat_backend` accepts `openai` (the default),
`anthropic` or `ollama`. An invalid destination disables generation.
**Settings → Models and defaults** edits the active provider's preset.
The two chat previews use separate `[generation.anthropic]` and
`[generation.ollama]` tables with the same keys as `[generation.chat]`
and effort `none`. Choosing **Automatic** clears just that preset.

If a configured model or effort is unavailable for a new chat, Magenta keeps
the TOML value, uses an available model from the same provider and shows a warning
once per change to the requested or effective value. An incomplete generation
table is treated as Automatic, retained in the source file, and reported to
diagnostics. Version-1 settings load with both generation preferences unset;
version-2 settings retain those preferences. Both load with setup unacknowledged
and are upgraded to version 3 only on a subsequent explicit save. The
`onboarding.setup_acknowledged` preference records dismissal or completion of
first-run setup; live readiness remains available in Settings.

Appearance accepts `system`, `light`, or `dark`; math styles accept `default`,
`roman`, `sans-serif`, or `typewriter`. The UI labels those math choices as KaTeX
styles. Font sizes accept values from 8 through 72, with invalid sizes falling
back to defaults. Component-specific text sizes also contribute to the visual
hierarchy; the UI size setting is not a global zoom control.

System font choices resolve to preferred installed families, starting with
Manrope for UI text and Google Sans Code for code, with platform fallbacks.
These fonts are not bundled or downloaded. A named family can be selected in
Settings. Existing saved preferences remain in effect after an update.

TOML saves preserve comments and unknown keys. **Reload from disk** applies a
successfully parsed file. **Restore defaults** backs up an existing file to a
`settings.toml.bak-*` sibling, retains the selected provider and resets
model presets. Repair malformed TOML before trying to reset. Credentials are never
stored in this file.

### Typed commands

Type `/` at the start of the composer to search the provider's command catalog.
Claude and Ollama offer `/explain` for text questions. The table covers the
OpenAI provider.

Select a command with Enter, Tab, or the mouse. You can select a project
command before attaching a folder. Send becomes available once its
requirements are met.

| Command | Project | Subject |
| --- | --- | --- |
| `/explain` | Optional | Text or an image |
| `/plan` | Required | Text or an image |
| `/review` | Required | Optional. Defaults to reviewing the current changes. |

Each command applies to one submission. Retries and regenerations reuse the
saved command and report when the provider no longer offers it. With a project
attached these commands can use only read-only tools (`list_files`,
`search_text`, `search_code`, `read_file`, `repository_status`, `repository_diff`).

Unknown slash-prefixed text remains a normal prompt. With a project attached,
an ordinary prompt beginning with `/remember ` also saves the following text
as active project memory. Command subjects and tasks skip this shortcut.

## Agent behavior and limits

The limits below govern Magenta’s built-in workspace agent. [External CLIs](docs/coding-agents.md) run with their own tool policies.

File tools resolve paths beneath the selected canonical workspace root. Use
relative paths and `.` for the root. Parent traversal, paths escaping through
symlinks, and `.git` access are rejected. Protected reads such as `.env` files
need approval; protected file creation and patching are disallowed.

**Approve workspace edits for this run** covers eligible file creation and
patches only. It expires when the run ends and does not authorize protected
reads or commands. Every file mutation still goes through a preview and commit
check, including checking that an existing file has not changed since preview.

The desktop build checks Bubblewrap availability and keeps commands disabled
until the reviewed AgentFS overlay can be mounted inside the sandbox. File
tools remain available.

When command execution is enabled, Linux commands run through Bubblewrap with a
writable workspace, read-only system/toolchain mounts, an isolated temporary
home, no network, and no stdin.
The host home is not mounted wholesale; protected workspace paths and Git
metadata are masked. Approval is for the displayed command and its arguments,
not a per-file authorization for everything that command might change.

Discovered Rust, Node.js, and pnpm toolchains can be exposed to the sandbox.
pnpm uses offline mode and can reuse discovered cached packages through a
temporary store index. A package absent from the local cache cannot be fetched
inside the current sandbox.

The current guard permits up to **64 tool rounds and 256 tool calls per run**.
It stops before executing a third consecutive identical tool batch, comparing
tool names and normalized arguments. These are fixed guards, not user settings.
See the [application guide](crates/application/README.md) for orchestration and
the [workspace guide](crates/workspace/README.md) for file and command limits.

## Accessibility and diagnostics

In **Settings → Appearance**, choose **System**, **Light** or **Dark**
from the theme previews. Use the live samples to compare interface text
and code as you adjust each font family and size.

Turn on **Reduce motion** to skip transitions and keep the progress
indicator still. Magenta also follows the desktop motion preference
where available. In the workbench, press Tab to reach the
file tree. Use the arrow keys to navigate and press Enter to open a file
or toggle a folder.

**Settings → About** shows the version and local storage locations.
Inspect the diagnostic preview before copying it. **Report a problem**
opens the GitHub issue chooser. You decide what to share. Follow the
[security policy](SECURITY.md) for private reports.

## Development

```bash
cargo fmt --all -- --check
cargo test --workspace --locked --all-features
cargo clippy --workspace --locked --all-targets --all-features -- \
  -D warnings -W clippy::pedantic -W clippy::nursery -W rust-2018-idioms
```

UI changes also need a real-window check. The
[development guide](docs/development.md) covers setup, focused crate checks,
documentation builds, and the manual review checklist.

## Current boundaries

Provider previews have no project tools. Non-image attachments, remote image
URLs, clipboard image capture and rich citation events are unavailable.
The Thinking timeline shows provider-authored reasoning summaries and observable
execution steps only; it never renders encrypted or private reasoning content.
The workbench does not provide direct editing, side-by-side diffs, remote
Git operations or branch deletion. Use Git outside Magenta to merge branches
or remove worktrees. Closing a conversation tab releases its
file views and diff previews. Open tabs and unsent drafts last only for the
current window. Saved conversations remain available after restart.

Context selection uses conservative estimates, not an exact provider tokenizer
or conversation summarization. Budgeting is applied when preparing a turn or
retry; provider-specific tool continuations are not automatically compacted.
Network-enabled or interactive workspace commands are not supported.

The original visual direction drew inspiration from the
[Mogonta AI Chat Workspace design](https://dribbble.com/shots/27203662-Mogonta-AI-Chat-Workspace-UI-Design).
Magenta is an independent implementation and is not affiliated with the designer.
