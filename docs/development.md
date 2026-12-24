# Development guide

Run commands below from the repository root. For component ownership and
current product behavior, start with the [project README](../README.md).

## Toolchain and Linux dependencies

[CI](../.github/workflows/ci.yml) uses Rust **1.99.1** on Ubuntu 24.04, matching
[`rust-toolchain.toml`](../rust-toolchain.toml) and the workspace Rust requirement.
All crates use edition 2024. Keep
`Cargo.lock` and use `--locked` to reproduce the dependency graph.

Direct dependencies track current stable releases, with one compatibility
exception: **Turso remains pinned to 0.4.4**. The latest published AgentFS SDK,
0.6.4, still requires that engine, including in its
[upstream manifest](https://github.com/tursodatabase/agentfs/blob/main/sdk/rust/Cargo.toml).
Turso 0.8.3 and 0.4.4 export colliding native symbols and cannot link into the
desktop binary together. Upgrade the application store and SDK together when
a compatible stable SDK is available; do not bypass duplicate-symbol errors.
GPUI Kit 0.9.0 and its `gpui-pre-*` HTTP adapters are kept on matching versions.

GPUI Kit is pinned in the [workspace manifest](../Cargo.toml). Its native
graphics stack requires system development libraries. The Ubuntu packages used
by CI are:

```bash
sudo apt-get update
sudo apt-get install --yes \
  build-essential clang cmake libasound2-dev libdbus-1-dev \
  libfontconfig-dev libgit2-dev libglib2.0-dev libsqlite3-dev libssl-dev \
  libva-dev libvulkan1 libwayland-dev libx11-xcb-dev libxkbcommon-x11-dev \
  libzstd-dev lld pkg-config dbus-daemon git gnome-keyring libglib2.0-bin
```

Package names differ across distributions. Running the app also needs a usable
Wayland or X11 desktop and graphics drivers. On Linux, ChatGPT credentials use
the desktop Secret Service through the `zbus` keyring store. A working, unlocked
service is needed for sign-in persistence. The Test job also uses
`dbus-run-session`, `gnome-keyring-daemon` and `gdbus`. Repository tests
invoke the Git executable to stage, diff and commit in a temporary project.

Bubblewrap is optional for building and chatting. Install `bubblewrap` and
enable the necessary user namespaces to exercise the sandbox adapter's tests.
Desktop startup reports probe readiness, but commands remain disabled until
the reviewed AgentFS overlay can be mounted inside the sandbox. Project file
tools remain available. See [workspace documentation](../crates/workspace/README.md)
and the [Alpha contract](alpha.md).

## Run and inspect

```bash
cargo run --locked -p magenta-desktop
```

The binary is named `magenta`. Normal launches use real local history and
settings; there is no default demo history or mock account. `DemoProvider` is
available to tests and other callers, but is not selected by a desktop CLI flag.

For more local diagnostics:

```bash
RUST_LOG=magenta=debug,magenta_ui=debug,magenta_providers=debug,gpui=info cargo run --locked
```

Logs are written to stderr and the platform-local `magenta/logs` directory,
with daily rotation and seven retained files. If file logging fails, stderr is
the fallback. Review logs before sharing them: technical source errors may
contain local details. See [error handling](error-handling.md).

The optional [bacon configuration](../bacon.toml) supports `bacon` for checking
and `bacon run-long` for launch/restart. Its default jobs generally target the
default package; use the commands below for workspace-wide verification.

## Automated checks

```bash
cargo fmt --all -- --check
bash scripts/check-rust-module-lines.sh
cargo check --workspace --locked --all-targets --all-features
cargo test --workspace --locked --all-features
cargo clippy --workspace --locked --all-targets --all-features -- \
  -D warnings -W clippy::pedantic -W clippy::nursery -W rust-2018-idioms
```

`default-members = ["crates/desktop"]` means an unqualified `cargo test`, even
with `--all-targets`, selects the desktop package's tests. Use `--workspace` for
all packages, or `-p magenta-storage` (for example) for a focused check. CI runs
workspace tests, checks, Clippy, and warning-free documentation. The commands
above explicitly include all workspace targets, including library test targets.

The crate READMEs list focused tests. GPUI tests use the kit's test-support
feature. Real command-isolation tests in `magenta-workspace` return early when
Bubblewrap or its isolation probe is unavailable; a passing run on such a host
does not establish that command execution works there.

## Verify sign-in and keyring recovery

The Ubuntu Test job runs the following additional check after the regular
workspace suite. It requires a free loopback port 1455. Run one copy at
a time on a given host to avoid callback listener conflicts. The test starts
four processes with separate private D-Bus sessions and a shared temporary home.
Each process first checks the failure with no Secret Service and then starts
a disposable GNOME Keyring. The browser callback uses a real loopback socket.
The token and model endpoints return scripted responses.

```bash
cargo test --workspace --locked --all-features --lib linux_keyring_lifecycle -- --ignored --nocapture
```

This covers a stale browser tab, sign-in, restart, forced refresh after an HTTP
401, persistence of the replacement credential and a late callback after
disconnect. The last process verifies that the saved entry is gone.

### Optional live account check

Run this separately on a desktop with `xdg-open`, a browser and access to
ChatGPT. Finish authorization in the newest tab within five minutes. Keep the
browser URL and authorization codes private.

```bash
MAGENTA_LIVE_AUTH=1 cargo test --locked -p magenta-providers --lib linux_live_sign_in -- --ignored --nocapture
```

The live check uses the same isolated keyring harness and real provider HTTP
requests. It fetches models twice, once after sign-in and once after restarting,
then disconnects and verifies an empty fourth launch. It sends no conversation
or project content. Disconnect removes the temporary Magenta entry. Your
browser session and any existing Magenta sign-in are separate. This check is
excluded from CI.

### Desktop qualification

Repeat these checks on both Wayland and X11 with a disposable OS user or VM.
Changing `HOME` alone can still reach the user's normal Secret Service.

1. Start Magenta with Secret Service unavailable. Start and unlock the service,
   then select **Retry keyring**. Check for a saved account or a connect action.
2. Sign in, verify model discovery, close the app and reopen it. Confirm that
   the same account loads without browser authorization.
3. In a temporary project, request a small edit. Inspect the staged diff,
   approve it and verify the file. Reopen the conversation after restart.
4. Make Secret Service unavailable and choose **Disconnect**. Confirm that the
   model list clears and a warning appears. Restore access and choose
   **Retry disconnect**. Verify that the next launch stays signed out.

## Documentation

```bash
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --locked --all-features --no-deps
```

Generated pages are under `target/doc/`, including
`target/doc/magenta_core/index.html` and `target/doc/magenta/index.html` for the
desktop binary. Do not commit the generated output.

When changing a public contract, update its Rust doc comments and its crate
README. When changing user behavior or defaults, update the project README.
Keep command examples, limits, schema versions, and dependency ownership tied
to the source rather than listing planned features as implemented.

## Manual UI review

The [UI preview exporter](../crates/ui/README.md#interface-previews) renders
isolated example screens in both themes before a real-window review.

Exercise the states affected by the change, including:

- Open [Session board](session-board.md) in a disposable profile. Switch
  panes, resize through the stacking threshold and restore from zoom. Use
  F8 to revisit a closed tab with a pending decision. Prepare two drafts
  and verify that neither starts a request.
- In [Changes](git-review.md), stage one of two separate hunks and compare
  the index with the working file. Refresh a changed, reviewed file. Open
  [a Markdown plan and a CSV](file-previews.md) in both themes.
- Open [Activity history](activity-history.md), search for a failed tool
  and return to its reply. Preview a synthetic coding session. Check that
  Escape returns to the list and Enter reopens the first result. Verify
  the original draft and folder before and after quoting an excerpt.
- Ask a question, attach a disposable project for a follow-up, then detach
  and ask about the earlier answer. Reopen the thread and verify the full
  exchange. Check that Retry cannot give the first question access to files.
- Expand a sidebar project while a plain chat is open. Visit a project
  conversation and return to the original tab. Check that only the
  project tab has a folder marker and the plain composer still offers
  **Attach project**. Repeat with a draft and a newly registered folder.
- Open several conversation tabs. Check title updates, overflow selection,
  closing a background tab, reopening a draft and deleting a saved chat.
  Switch during a reply and check that its text and file changes appear
  only in the originating tab. Verify file shortcuts with the editor focused.
- Search open tabs for a phrase in an unsent draft. Use Alt+Enter to
  open that tab beside the current chat, then F6 to switch panes. Check
  the draft and request history on both sides. Start a reply and switch
  tabs before it finishes. Check the unread jump and idle tab exclusions.
- Select one sentence in an answer and open **Ask on the side**. Inspect
  the first request with a local test provider. Check that the selection
  and question are present and that unrelated messages are absent. Add
  the answer to the draft once, discard the side chat and undo the quote.
- In a disposable project, copy a Unicode file location, paste it into
  Quick Open and check the cursor. Reopen after shortening the file.
  Switch projects and check that closed paths are forgotten. Preview a
  middle diff hunk and verify its neighbors stay out of the side request.
- Reuse a user message from an earlier project page. Verify the fresh tab
  contains only editable text and sends nothing. Return to the source tab
  and check the page, draft and project are intact.
- In a disposable profile open **Prompt library** with Ctrl+Shift+P or
  Cmd+Shift+P. Save the example and restart. Search for a word found only
  in the prompt body. Fill in both variables. Check that the repeated value
  updates in both places, insertion replaces the selection, and undo restores
  it. Verify `prompts.json` still contains the placeholders and no filled values.
  Repeat in a narrow window via **+**, then check a new tab and confirmed deletion.
- In a long chat, find a term across pages with Ctrl+F or Cmd+F.
  Try Enter, Shift+Enter, Escape and Return to latest. Verify the open
  workbench and draft. Archive, restart and restore. Check that global
  search hides the archived chat and recovered reviews remain reachable.
- Branch through an older reply with an image. Verify the copy starts
  detached, View source selects the saved turn and deleting either copy
  leaves the other readable. Compare a question using a scripted provider.
  Count zero requests before confirmation, two after it. Stop one side.
- With a disposable project and scripted models, create a task, run the pair
  in the background and type in a different tab. Stop during review, reopen
  and retry just the reviewer. Request changes, verify earlier revisions,
  approve and add to a draft. Check the project, existing text and request
  count. [Task integration tests](../crates/ui/test/app/project_tasks.rs)
  exercise these controls without a live account.
- Copy a handoff, preview it in a second project and cancel. Import it once,
  then reject a duplicate. Start a loopback room using a temporary profile.
  Check invite reuse, message recipients, publication previews, following
  a long diff and revoking access. The [native room tests](../crates/ui/test/app/project_rooms.rs)
  use two local windows and scripted model responses.
- Add dependent items to an approved plan in a throwaway Git project.
  Claim one, create its worktree and commit the change. Check that the next
  item stays blocked until a passing test result, approval and a verified
  project commit. Try a conflicting change and confirm the project stays
  intact. Use **Review inbox** to answer an owner question while another
  tab is focused. Verify a second reply cannot resume the same request.
- Attach a selection from Files and inspect the line numbers, preview and
  estimate. Modify the file externally and confirm sending fails safely.
  Try another project and check that the old attachment is gone. Save a
  project instruction, restart, skip a turn and check that defaults return.
- Open **Review inbox** with Ctrl+Shift+I. Check a closed conversation
  with edits to review, a failed save and a running chat. See the
  [two-project GPUI fixture](../crates/ui/test/app/review_inbox.rs) for
  stale permissions and retrying persistence after Apply.
- Use **Create note** on a saved reply with a fenced block. Choose that
  block, save two revisions and restart. Open Ctrl+Shift+N, compare,
  restore, export a new file and check the link back to the source.
- With a disposable profile, select **Ollama** under **Providers** and
  restart. Use a loopback-only network namespace and a test server with
  cloud features disabled. Check streaming, cancellation and failure
  without a second destination. A server with cloud features enabled
  must receive only the status check. Verify that model defaults survive
  switching providers. Use synthetic prompts and no credentials for CI.
  [Preview tests](../crates/providers/test/ollama.rs) require permission
  to bind an ephemeral loopback socket.
- Export from the sidebar and the tab menu. Use Ctrl+Shift+S on Linux or
  Cmd+Shift+S on macOS. Check focus, arrow selection, Tab and Escape.
  Compare copied and saved text with older pages, partial replies and an
  image. Try cancel, an existing name, lost focus and an unsaved response.
- Switch conversations with an unsent image and command. Check that unrelated
  threads open without them and the original draft returns with the same
  folder, model and effort. Check long conversations with paged history.
- Expanded/collapsed sidebar, narrow window, and open/closed code workbench.
  The titlebar must stay within the main panel, beside the full-height sidebar.
- File tabs, duplicate filenames, explorer collapse, diff/file switching,
  hunk navigation, file-load failure, and conversation switches.
- Streaming, Stop, failed response recovery, failed-save retry, and tool
  approval/denial. The unified Thinking timeline should show provider summaries
  and observable tool steps while active, keep command details bounded, and
  respect manual open/closed choices after completion.
- Cancel the project picker, select a folder in the sidebar and switch folders
  from the composer. Only the attached folder should appear in Files and
  Changes. The controls should stay below the editor. Type a single line,
  then five lines. Check that the first keystroke leaves the controls in
  place and that the editor grows for longer drafts.
- On a wide window, open Temporary chat and Notes from the title bar.
  Check dismissal and focus return. Open more tabs and verify that the
  shortcuts collapse into the tab menu and split view stays reachable.
- Stop after staging edits. Check that the sidebar still leads to the review
  and that closing waits for Apply or Discard. Test a nested file, an
  executable script and an external edit between approval and Apply.
- Run `cargo test --locked -p magenta-application --test recovery` for
  subprocess tests using temporary projects and a scripted provider. The
  harness runs the ignored staging helper in a child process that exits
  while the session and storage connections are still open.
  For a desktop check, interrupt a disposable run after staging, reopen the
  marked conversation and preview each diff. Verify the files stay unchanged
  until Apply. Repeat with Discard and check the next launch has no review.
- Keyboard navigation, visible focus, light/dark/system themes, and typography.
  Check long text and dense code, not only the empty screen.
- The separate Settings window: open/close/minimize, reload valid and invalid
  TOML, and restore defaults. Use disposable configuration data for destructive
  reset or deletion checks.

## Contribution boundaries

Keep workflows in `application`, contracts in `core`, provider wire formats in
`providers`, persistence in `storage`, filesystem/process policy in `workspace`,
and view state in `ui`. `desktop` composes those pieces. Add focused behavioral
tests for changed contracts and failure paths. Avoid making the UI depend on
concrete storage or provider implementations.
