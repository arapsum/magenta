# Roadmap to Magenta 0.1.0 Alpha

This roadmap covers the experimental release. The
[product specification](docs/product-specification.md) defines the proposed
first stable experience and the longer-term goal for persistent collaboration.
The [stable release plan](docs/stable-release.md) lists the work and
evidence needed for that experience.
The feature comparisons below record how the current product evolved.

Magenta's first public Alpha will be an explicitly experimental GitHub
prerelease for technical Linux users. It will support Ubuntu 24.04 on Wayland
and X11, use OpenAI as its sole production provider, and establish extensible
contracts for future providers.

The Alpha is intended to turn the current prototype into an installable,
recoverable, and testable release without prematurely expanding provider or
platform support.

The [desktop feature milestones](docs/feature-milestones.md) compare
existing AI apps and sequence product work alongside these release gates.
The [second round](docs/desktop-round-two.md) adds three groups of features
for finding work, revising it and controlling context.
The [third round](docs/desktop-round-three.md) covers five groups of
three features for working across chats, drafts and files.
The [fourth round](docs/desktop-round-four.md) covers twelve additions to
model comparisons, notes, transcript sharing and local search.
The [Projects round](docs/desktop-projects.md) covers organizing folders,
finding project chats and reviewing work across Git branches.
The [second Projects round](docs/desktop-projects-two.md) adds project colors,
group focus, local code search, commit history and file navigation.

The [collaboration map](docs/workspace-collaboration.md) sequences twelve
features for human-owned tasks, direct agent handoffs and shared projects.

## Implementation status — December 24, 2026

- [Project tasks](README.md#plan-and-review-a-project-task) now support a
  local human owner, a planner, an independent reviewer and a versioned
  approval history. A confirmed pair can finish while you work in another
  tab. The owner can then add the approved plan to a project draft.

- Milestone 1 now has the Alpha candidate version, shared package metadata,
  contribution guide, changelog, issue forms, and [support/privacy contract](docs/alpha.md).
  Rust and direct dependencies have been updated to the current stable baseline,
  with the [documented Turso/AgentFS compatibility pin](docs/development.md#toolchain-and-linux-dependencies).
- Milestones 2 and 3 have working defaults and typed provider commands.
  One composer supports questions, images and optional project access.
  Attach and detach keep the same conversation. Response retries check the
  original project before accessing files.
- Milestone 4 includes setup guidance, response recovery and in-window file
  reviews. History now has exclusive ownership, verified migration backups
  and checks for newer schemas. File reviews check conflicts before applying
  edits and preserve existing permissions.
- Milestone 5 now includes [portable transcript export](README.md#export-a-conversation).
  Users can also reuse a message as an unsent draft in a new tab.
  The [prompt library](README.md#prompt-library) now supports local templates,
  search, variables and insertion previews. The desktop also offers
  [find and archive](README.md#find-and-archive), [branching and model
  comparisons](README.md#branch-and-compare), and [project context controls](README.md#project-context).
  The [review inbox](README.md#review-inbox) now brings pending requests,
  unsaved answers and recovered project edits together. [Working notes](README.md#working-notes)
  retain Markdown revisions separately from conversations.
- The [nine follow-up features](docs/desktop-round-two.md) are implemented.
  F1 opens the action palette. Tabs can be pinned and reordered, saved notes
  searched and individual messages bookmarked. Templates can move between
  libraries. Earlier questions can be edited in a separate branch. Users
  can inspect reply details, insert reviewed text and chat temporarily.
- The [third round](docs/desktop-round-three.md) is implemented. Open a
  pair of chats, find a draft or unread reply, and ask about a passage
  without leaving the original thread. Review idle tabs before closing
  them together. Use Quick Open to jump to a file location and start a
  question about selected lines or one change in a diff.
- [Provider previews](README.md#choose-a-provider) support Claude and
  local Ollama chat. Both remain outside Alpha release qualification.
  [Repeatable tasks](docs/repeatable-tasks.md) use manual confirmation
  and support chat or a read-only project review. Unattended execution and
  desktop shell commands remain disabled.
- Unfinished reviews now reopen on the original response after a crash.
  Users can preview verified edits and explicitly apply or discard them.
  Subprocess tests cover intact, externally edited and moved projects,
  plus a temporarily unavailable overlay.
- [Keyring checks](docs/development.md#verify-sign-in-and-keyring-recovery)
  cover a late Secret Service start, browser redirects, token refresh and
  sign-out across restarts. Live ChatGPT sign-in and model discovery passed
  on Ubuntu 26.04 with a disposable keyring. Isolated Ubuntu 24.04 Wayland
  and X11 desktop checks used synthetic credentials. Both recovered from a
  failed lookup and a failed disconnect, then launched signed out.
- **Next release priority** is an end-to-end [desktop qualification](docs/development.md#desktop-qualification)
  on Ubuntu 24.04 under both display backends. Combine live sign-in, restart,
  an approved project edit and disconnect in the same disposable profile.
- [About and diagnostics](README.md#accessibility-and-diagnostics) previews
  a local report. Reduced motion and keyboard navigation cover the file tree
  and inbox. See the [security policy](SECURITY.md), [threat model](docs/threat-model.md)
  and [package and release workflow](docs/releasing.md).
- Remaining release work includes a security review, broader accessibility
  and performance evidence, a full Ubuntu package rehearsal, rollback and
  feedback from real installations.

## Milestone 1: Define the Alpha contract

- Establish `0.1.0-alpha.1` as the first Alpha version.
- Add complete Cargo package metadata, including the MIT license, repository,
  description, Rust version, and publishing policy.
- Document the supported environment:
  - Ubuntu 24.04 on Wayland and X11.
  - ChatGPT browser authentication and Secret Service keyring integration.
  - Bubblewrap is optional for questions and file tools. Desktop commands
    remain disabled until they can run inside the reviewed overlay.
- Add a changelog, contribution guidance, issue templates, and an Alpha
  limitations and privacy document.
- Treat known data-loss, authentication, sandbox-escape, and crash-on-launch
  defects as release blockers.

## Milestone 2: Set defaults for new conversations

- Let users configure default models and reasoning efforts for new
  conversations with or without an attached project.
- Persist provider-aware generation preferences in the TOML settings file.
- Retain version-1 and version-2 compatibility, comments and unknown keys
  in version 3 of the settings schema.
- Add a **Models and defaults** page to Settings, populated from the live model
  catalog.
- Resolve a generation configuration in this order:
  1. Existing conversation or explicit retry configuration.
  2. The user's default for the current project selection.
  3. The provider-recommended model and effort.
  4. The first available catalog model and its default effort.
- If a saved model or effort is no longer available, use the provider fallback
  and show a non-blocking notice linking to Settings.
- Keep composer selections local to the current conversation; selecting a model
  in the composer must not silently replace the saved default.

The settings contract should use provider-neutral values equivalent to:

```rust
struct GenerationPreference {
    provider: ProviderId,
    model: ModelId,
    effort: EffortLevel,
}

struct GenerationSettings {
    chat: Option<GenerationPreference>,
    work: Option<GenerationPreference>,
}
```

## Milestone 3: Implement typed provider commands

- Introduce provider-neutral command identifiers, descriptors, project
  requirements, response instructions and agent tool policies.
- Add a command-catalog port implemented initially by the OpenAI provider.
  Future providers should be able to advertise different commands without
  adding provider checks to the UI.
- Extend turn and generation requests with an optional typed command selection.
  Persist the selection so retries and regeneration reproduce the same
  behavior.
- Open a searchable command palette when `/` is typed at the beginning of the
  composer. Support keyboard navigation, descriptions, availability states,
  and a removable selected-command chip.
- Apply a command to one submission only and clear it after submission.
- Let users select `/plan` and `/review` before attaching a project. Require a
  project to submit them. Inspect files to produce an implementation plan
  or a review of project changes.
- Make `/explain` available with or without a project.
- Enforce read-only commands by withholding mutation and command-execution
  tools in the application layer.
- Expose repository status and diff as read-only agent tools. Do not add branch
  operations or mutating Git tools.

## Milestone 4: Harden the public Alpha experience

- Add first-run guidance for sign-in, model availability, optional project
  access and Bubblewrap capability.
- Add an **About and diagnostics** surface showing the application version,
  supported platform, local data locations, and actions to open logs or
  settings and copy a sanitized diagnostic summary.
- Keep diagnostics local; do not add telemetry or automatic uploads.
- Distinguish offline, timeout, rate-limit, provider-service, account, and model
  access failures with relevant recovery actions.
- Honor provider retry guidance without retrying non-idempotent agent actions
  automatically.
- Recover cleanly from expired authentication, interrupted browser sign-in,
  empty or changing model catalogs, malformed settings, unavailable Bubblewrap,
  failed persistence, and interrupted agent runs.
- Preserve partial responses and make retry behavior explicit to the user.
- Test live model-catalog changes while Settings or an existing conversation is
  open.

## Milestone 5: Secure user data and agent boundaries

- Write a threat model covering browser authentication and its local callback,
  keyring storage, provider requests, workspace isolation, symlink and path
  escapes, prompt injection, tool approvals, Git access, and diagnostic output.
- Add `SECURITY.md` with the supported-version and private vulnerability-reporting
  policy.
- Verify that logs and diagnostic summaries never include access tokens,
  protected-file contents, environment secrets, or full prompts by default.
- Audit dependencies and generate a software bill of materials for every
  release artifact.
- Back up the conversation database before irreversible schema migrations and
  retain the original if a migration fails.
- Test abrupt shutdown during streaming, settings saves, attachment management,
  database migration, and agent mutations.
- Keep Markdown and JSON transcript export available before any local-data
  clearing workflow. Explain which data requires a full backup. Defer
  conversation import until after Alpha.
- Document local-data retention, backup, downgrade, and migration behavior.
- Provide a confirmed workflow for clearing Magenta's local data. Workspace
  files and provider credentials must remain untouched unless explicitly
  selected.

## Milestone 6: Set performance and accessibility baselines

- Record Alpha baselines against the proposed [quality budgets](docs/non-functional-requirements.md).
  Start with [Enter to visible acknowledgement](docs/performance-checks.md)
  in an empty folder, then small and medium projects. Measure startup,
  idle memory, streaming and composer input latency separately.
- Benchmark long Markdown and code responses, thousands of conversations,
  large repositories, large files and diffs, and extended agent sessions.
- Preserve bounded memory behavior in conversation history, tool output, file
  viewing, search, and diff rendering.
- Complete keyboard-only navigation and visible focus coverage for the composer,
  command palette, Settings, approvals, Files and Changes selectors, and
  dialogs.
- Give every interactive control an accessible name and verify screen-reader
  output for important state changes and errors.
- Test at 100%, 150%, and 200% display scaling, and validate high-contrast text
  and controls in light and dark themes.
- Respect reduced-motion preferences by disabling or simplifying animated
  background effects.
- Verify text selection, clipboard operations, IME input, and layouts containing
  long labels or translated text.

## Milestone 7: Package, release, and collect feedback

- Produce an Ubuntu 24.04 `.deb` containing the application icon, desktop entry,
  and declared native runtime dependencies.
- Treat Bubblewrap as an optional or recommended dependency and explain the
  resulting capability difference in the application.
- Ensure ordinary installation, upgrade, and uninstall operations preserve user
  data.
- Add a tag-driven GitHub release workflow that:
  - Runs formatting, workspace tests, strict Clippy, `cargo check`, and
    warning-free Rust documentation.
  - Builds the release binary and `.deb` on Ubuntu 24.04.
  - Publishes the package, SHA-256 checksum, software bill of materials,
    changelog excerpt, third-party notices, and known limitations.
- Display the exact application version in Settings or About.
- Use manual GitHub downloads for Alpha updates. Update notifications and
  automatic installation are deferred.
- Add an in-app **Report a problem** action that opens a prefilled GitHub issue
  without uploading data automatically.
- Let users inspect and copy the sanitized diagnostic summary before sharing
  it.
- Add issue templates for crashes, provider failures, agent behavior, and
  packaging problems, along with a documented triage policy.
- Document how a faulty release is withdrawn and rehearse restoring the previous
  `.deb` without losing settings, conversations, or attachments.
- Define the evidence required to leave Alpha, including stability feedback from
  real installations and no unresolved release-blocking defects.

## Alpha exit criteria

- Settings tests cover legacy migration, defaults with and without a project,
  unknown-key preservation, invalid efforts and missing-model fallback.
- Conversation tests cover project changes, draft isolation, reopening,
  image attachments and prevention of cross-project retries.
- Command tests cover parsing, keyboard selection, project requirements, one-turn
  clearing, persistence, retries, provider instructions, and read-only tool
  enforcement.
- Provider contract tests verify command catalogs and OpenAI wire requests
  without requiring live credentials.
- Security tests cover callback validation, credential redaction, protected
  paths, symlink escapes, prompt-injected tool requests, and read-only command
  enforcement.
- Migration tests cover successful upgrades, failed-migration rollback,
  database backups, abrupt shutdown recovery, and downgrade documentation.
- Performance checks record the agreed startup, memory, streaming, history,
  repository, and long-session baselines and flag material regressions.
- Accessibility checks cover keyboard-only operation, screen-reader labels,
  reduced motion, contrast, display scaling, clipboard use, and IME input.
- Release smoke tests cover clean `.deb` installation, launch, upgrade, and
  uninstall on Ubuntu 24.04, plus rollback to the preceding package.
- Manual Wayland and X11 checks cover authentication, streaming, cancellation,
  history recovery, image attachments, file tools, approvals, Git Changes,
  Settings, and environments both with and without Bubblewrap.
- Formatting, workspace tests, strict Clippy, `cargo check`, and documentation
  checks pass.
- No known critical or high-severity release blockers remain.

## After the Alpha

- Qualify Anthropic for production with live streaming, cancellation,
  model access, credential handling, limits, image and cost checks. Exercise
  the Ollama preview with an installed model on a disconnected machine.
- Add in-app update notifications before considering an automatic updater.
- Expand packaging based on tester feedback, beginning with AppImage or Flatpak
  and then additional Linux distributions.
- Evaluate conversation import, exact tokenization and context summarization,
  restored workbench sessions, and richer reasoning or citation events for the
  Beta roadmap.

## Alpha boundaries

- OpenAI remains the only production provider.
- Commands are typed Magenta capabilities advertised by providers, not raw
  slash-text passthrough.
- `/plan`, `/review`, and `/explain` apply to one submission.
- Ubuntu 24.04 is the only supported platform.
- Telemetry, automatic updates, network-enabled workspace commands, and
  production support for additional providers are out of scope.
