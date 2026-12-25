# Run a coding agent in Magenta

Choose **Coding agents** in the sidebar or on the
[Session board](session-board.md), or search for it with **F1**.
The **Coding agents…** action in a project opens the launcher in the
main workspace with that folder selected.
You can do this while signed out of Magenta. Install the CLI separately
and use its own account setup.

1. Choose a working folder. Check the full path, especially for a linked
   worktree.
2. Choose **Native** for messages, tool activity and decisions in Magenta.
   Choose **Terminal** for the program's interactive interface.
3. Select **Review…**. Read the executable path, arguments and folder.
   Choose **Trust and start** only if you trust the program and project.
   The CLI may read configuration, load plugins or connect to a service
   as soon as it starts.
4. In a native session, review the first message and choose **Send** or
   press **Ctrl+Enter** (**Cmd+Enter** on macOS). You can select a model
   or effort level when the CLI advertises those options. In a terminal,
   type directly or switch to **Chat** to review a draft before sending.

**A CLI runs with your operating system permissions.** It can read local
files, run commands, contact providers and edit your checkout directly.
Magenta's AgentFS review, built-in tool restrictions, chat sign-out and
temporary chat settings do not control that program. Prefer a separate
worktree for experiments. It keeps edits apart, without providing a
security boundary. See the [threat model](threat-model.md#user-launched-coding-agents).

## Choose a default in Configuration

Open **Configuration** from the sidebar or search for it with **F1**.
Under **Agents**, search by name, executable or connection type. For
example, `omp terminal` finds the interactive Oh My Pi profile. Use **↑**
and **↓** to select a result. On small screens, press **Enter** for details
and **Esc** to return to search.

![Configuration with Codex selected and its ACP executable, arguments and account visible](coding-agents/configuration.png)

- **Rescan agents** updates availability after a new install.
- **Set as default** remembers the exact profile and its connection type
  for future launchers. **Clear default** removes the preference. Opening
  a launcher still requires you to review and trust each launch.
- **Providers** shares the choice in **Settings → Providers**. The current
  chat provider remains active until restart. CLI accounts stay separate.
- **Prompts** opens the prompt library in place. Finish or discard a pending
  edit before leaving. **Back** returns to your earlier workspace.

## Installed programs

The launcher checks absolute directories on your desktop's search path and
common per-user install locations. Opening the list runs no probes or
installers. If a profile says **Missing**, check that the desktop can find
the listed executable, reopen the launcher or add a profile by absolute path.

| Native profile | Program and arguments | Connection |
| --- | --- | --- |
| [Codex](https://developers.openai.com/codex/app-server/) | `codex app-server` | Direct App Server with read-only sandbox and on-request approvals |
| [Codex ACP adapter](https://github.com/agentclientprotocol/codex-acp) | `codex-acp` | ACP with an initial read-only mode |
| [Oh My Pi](https://omp.sh/docs/acp) | `omp acp --approval-mode always-ask` | ACP |
| [OpenCode](https://opencode.ai/docs/acp/) | `opencode acp` | ACP |
| [Claude Agent](https://github.com/agentclientprotocol/claude-agent-acp) | `claude-agent-acp` | ACP adapter |
| [Gemini CLI](https://geminicli.com/docs/cli/acp-mode/) | `gemini --acp` | ACP |
| [Pi](https://github.com/svkozak/pi-acp) | `pi-acp` | ACP adapter |

The terminal list includes `codex`, `omp`, `claude`, `opencode`, `gemini`
and `pi`. The interactive program and an ACP adapter can be separate
installations. An installed binary may need another runtime or sign-in.
Magenta passes selected home, runtime and desktop settings to the child.
It does not forward the chat provider's credentials or arbitrary API key
environment variables. Use the CLI's own sign-in and credential storage.

Use **Add profile** in the appropriate tab for another ACP stdio server
or interactive program. Enter a unique name, an absolute executable path
and one literal argument per line. Spaces within one line stay in the same
argument. Magenta performs no shell expansion. Saving the same custom name
replaces its definition. **Keep secrets out of arguments** because profile
arguments are stored in plain text and can appear in process listings.

## Work across sessions

The window can hold eight sessions, including ended sessions awaiting
**Close**. **New session** starts another review in the current folder.
Choose a session in the sidebar to return to it. Hiding the agent restores
your chat while the CLI keeps running. The activity strip keeps pending
decisions visible even when a project panel fills the window. Select the
request or press **F8** from the workspace to return to it. **End** asks
before stopping the process. Ending a session leaves its edits on disk.

- **Native** shows streamed text, tool status and requests for decisions.
  Check the requested action before choosing **Allow once** or **Decline**.
  Only explicit, supported requests appear here. Magenta offers no permanent
  grants or ACP filesystem and terminal services. Unsupported requests
  are declined. **Stop** interrupts the current turn. **Esc** hides the agent.
- **Terminal** forwards keystrokes, including **Esc**, to the focused CLI.
  **Ctrl+Tab** moves focus to session controls. **Shift+Esc** hides the
  agent. Use **Ctrl+Shift+V** or **Cmd+V** to paste text. Multiline paste
  requires bracketed paste support in the program.
  Scroll to see up to 2,000 lines of earlier output. **Copy screen** copies
  visible text. The terminal supports basic VT screen and keyboard input.
  Mouse reporting, terminal-driven clipboard access and advanced keyboard
  protocols are unavailable.
- **Hand off…** prepares the latest available agent reply for another
  session. If an unfinished launch is waiting, choose **Keep draft** or
  **Replace draft**. Review the text and folder before sharing it. Previous
  messages, terminal output, credentials and permissions are excluded.

### Switch between Chat and Terminal

In a live terminal session, choose **Chat** or **Terminal**, or press
**Alt+G** (**Option+G** on macOS). Both views use the same running CLI.
Switching views sends no input. A native session keeps its own structured
conversation and permissions.

**Chat** shows the current terminal screen as plain text with a composer.
Check what the CLI is waiting for before you choose **Send to terminal**
or press **Ctrl+Enter** (**Cmd+Enter** on macOS). This sends the draft
followed by Enter, just like submitting a line at the prompt. Control
characters are rejected. Multiline input requires bracketed paste support.
Use **Terminal** for scrollback, full-screen interfaces and direct keys.

![Terminal session in Chat view with an unsent draft beside the project’s Kanban board](coding-agents/terminal.png)

## Delegate a project task

On an approved Kanban task, choose **Run with agent…** to prepare its
implementation brief in the project folder. For an isolated checkout, use
the **Build queue**, claim the work item, then choose **Run with agent…**
on that build. The launcher pins the folder and rechecks the claim and
branch at confirmation. If they changed, reopen the queue item.

Use **Review Git changes** in the session header to inspect the repository
root's staged and unstaged files and open a diff. The list includes existing
changes and edits by other tools. It shows up to 500 files. Refresh before
reviewing the final state. End the agent before submitting or reclaiming
the build in Magenta. Submission, merge, approval and task completion remain
separate owner actions.

## Recover after a restart

Closing the app stops its running CLI sessions. Under **Native → Resume a
session**, select a shortcut and check the program, folder and session ID.
Choose **Trust and resume** to request history from the CLI. Codex App
Server and ACP agents advertising session loading are eligible. Recovery
depends on the CLI retaining the session and accepting the same ID.
A missing CLI, changed path, stale ID or expired sign-in can prevent
recovery. Reinstall or sign in through the CLI, then retry. A failed resume
never silently creates a new conversation.

Magenta stores the default profile, up to 24 custom profiles and 32 recent
shortcuts in `coding-agents-v1.json` in its private data directory. A
shortcut contains the profile, resolved executable, folder and session
ID. It omits the transcript, terminal screen, unsent draft and approval
decisions. Magenta cannot resume terminal processes. **Forget** removes a
shortcut locally. Manage the CLI's saved history and credentials separately.
