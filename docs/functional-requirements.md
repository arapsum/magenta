# Magenta functional requirements

Magenta is a desktop workspace for developing software with teammates and AI
agents. A developer can ask a question, bring in a local project, agree on a
plan, delegate work and review the resulting changes in one place.

A question can end with an answer. When the work continues, the project
connects conversations, files, tasks, people and agent sessions. A developer
can also start directly with a folder, a task or an installed coding agent.

This document defines observable behavior in the current Alpha source.
Use the [product specification](product-specification.md) for the proposed
stable release and the [non-functional requirements](non-functional-requirements.md)
for its timing, reliability, privacy and usability criteria. The [Alpha guide](alpha.md)
covers support and privacy. The [roadmap](../ROADMAP.md) tracks Alpha
qualification.

## Who makes decisions

- **The developer** chooses the project, context and tools. As task owner,
  they accept or return a plan and decide what to integrate.
- **Teammates** participate through a project room or an imported handoff.
  The room owner grants and revokes access. Each recipient controls their
  own checkout and local approvals.
- **Agents** can propose plans, critique another agent's work, ask questions
  and implement changes. Their access depends on how they run. Magenta
  controls its built-in tools. An external CLI runs with the user's operating
  system permissions and can edit files directly.

## What users must be able to do

Each requirement pairs a user action with an observable result. Planning,
team review and Git are optional for ordinary conversations.

### Start a conversation or open a project

| ID | Required behavior |
| --- | --- |
| FR-01 | Connect or disconnect a ChatGPT account. Choose a provider, model and supported effort level. Show the active destination before sending. If a request fails, keep it with that provider. |
| FR-02 | Ask a question without a project, see the response as it arrives, stop it or retry. Preserve the draft if setup fails and show how to recover from an interrupted response. |
| FR-03 | Register a local folder, including an empty folder without Git. Attach, switch or detach it in an existing chat while keeping the draft. Show which folder the next turn will use. |
| FR-04 | Browse and search files, preview a file or line range, and attach or remove excerpts and project instructions. Switching folders clears the previous excerpts. Detaching ends further built-in file access while earlier messages remain in the conversation. |
| FR-05 | Work across tabs or split panes, branch a conversation and compare two answers with independently selected models and effort. A comparison sends only the reviewed question to each model. |

### Plan and delegate

| ID | Required behavior |
| --- | --- |
| FR-06 | Save a task brief with a goal, constraints and acceptance checks. The project's Kanban board shows the last saved stage. Creating or opening a card starts no agent work. |
| FR-07 | Request a plan and a separate critique. Give the reviewer the brief and saved plan in a fresh context. Let the owner inspect revisions, request changes or approve a particular plan. Approval alone changes no files. |
| FR-08 | Turn an approved task into an editable project draft or prepare it for a coding agent. Show the target folder and brief before the user starts work. |
| FR-09 | Divide an approved plan into work items with prerequisites. Reject dependency cycles and duplicate claims. Give each claimed item a separate Git branch and worktree. Let the owner reclaim stalled work without deleting its files. |
| FR-10 | Discover installed coding agents such as Codex and Oh My Pi without running them. Show the executable, arguments and folder for confirmation before launch. Allow CLI use independently of Magenta chat sign-in. |
| FR-11 | In a native session, follow tool activity, answer supported permission requests and stop a turn. In a terminal session, switch between Chat and Terminal on the same live process without sending input. |
| FR-12 | Prepare an agent's latest reply for handoff to another agent. Let the user inspect the text and destination and keep or replace an existing draft. Exclude prior permissions and the rest of the session. |

### Supervise and review work

| ID | Required behavior |
| --- | --- |
| FR-13 | Find running sessions, questions, permission requests and failed saves across the workspace. Return to the originating task or conversation. Opening a request grants no permission. Answering a pending question resumes only that request. |
| FR-14 | Authorize ordinary built-in edits individually or for one run. Restrict file tools to the selected folder, require separate approval for protected reads and reject protected writes. Let the user inspect, apply or discard staged edits. Recheck the original files before applying. |
| FR-15 | Inspect local Git history, branch differences and staged or unstaged changes. Comment on a change, stage or unstage eligible hunks and confirm a commit of the staged set. |
| FR-16 | Review a submitted build at a specific commit, record test results and check for overlapping changes. Require a passing recorded check and owner approval before applying the patch. Verify the project commit before unblocking dependent work. |

### Collaborate and return to work

| ID | Required behavior |
| --- | --- |
| FR-17 | Invite viewers, reviewers and contributors to a project room. Share selected task revisions and diffs, discuss specific lines and resolve or reopen findings according to role. Room decisions leave local files untouched. |
| FR-18 | Preview a portable task handoff before importing it. Bring over the brief and revision history without inheriting approval, execution rights or build claims. Importing starts no agent. |
| FR-19 | Search, archive, export and delete saved conversations. Bookmark messages and keep revisioned notes linked to replies. Deleting a chat leaves project files and saved notes intact. |
| FR-20 | Reopen saved chats, tasks and pending built-in edits after a restart. Retry a failed review save without repeating the underlying action. Ask before resuming a supported native CLI session and report a failed resume. |
| FR-21 | Start a temporary conversation without project tools. Discarding it or quitting keeps it out of local history and recovery. The selected provider still receives the messages. |
| FR-22 | Save named prompt templates, find them by name or text, fill in variables and preview the result. Inserting a prompt leaves it unsent. A one-time run requires separate confirmation. |

## Acceptance scenarios

| Starting point | Expected outcome |
| --- | --- |
| A developer attaches an empty folder and asks for a small API. | The request can start without Git. The developer can inspect the built-in agent's proposed files and discard them, leaving the folder empty. (FR-03, FR-14) |
| A reviewer fails after the planner saves a plan. | The card stays in **Plan review**. The owner can retry just the critique, compare revisions and approve the reviewed plan without starting implementation. (FR-06, FR-07) |
| Two agents implement independent items and a third item depends on both. | Each implementation has its own checkout. Even if both agents report success, the dependent item waits for both integrations to be confirmed in the project. (FR-09, FR-16) |
| A teammate shares a reviewed task and a developer imports it. | The developer can read the history and make a local decision. The sender's approval cannot authorize a launch or a file change. (FR-17, FR-18) |
| Magenta closes with unapplied built-in edits. | The next session offers the recovered diff for review. Recovery neither reruns tools nor applies changes automatically. (FR-14, FR-20) |

## Scope of the current Alpha

- **Providers.** OpenAI through ChatGPT supports built-in project tools.
  Anthropic and local Ollama are opt-in chat previews. Attaching a folder
  can supply relevant project context in addition to explicit excerpts.
- **Execution.** Built-in desktop shell commands are disabled. An external
  [coding agent](coding-agents.md) uses its own policies. A worktree separates
  edits but does not restrict a program's access to the machine.
- **Collaboration.** [Project rooms](workspace-collaboration.md) require a
  running host and a loopback connection or private port forward. Build test
  results are entered by the owner. Remote Git operations remain external.
- **Continuity.** Open tabs, unsent drafts and live terminal processes belong
  to the current session. Native agent recovery depends on the CLI retaining
  the session. Local history does not determine provider retention.
