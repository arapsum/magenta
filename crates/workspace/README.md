# magenta-workspace

Filesystem and process adapters for a selected workspace. This crate implements
core ports without depending on the UI, provider, or storage crates. Approval
orchestration belongs to `magenta-application`; callers of these adapters must
enforce their own authorization before committing mutations or running commands.
[Workspace overview](../../README.md).

## Public API

- `LocalWorkspace` implements `WorkspaceAccess` for prepared reads/mutations
  and `WorkspaceBrowser` for project canonicalization, direct-child directory
  listings, local file search and bounded UTF-8 document reads.
  [Quick Open](src/quick_open.rs) returns project-relative names. It skips
  ignored, hidden, protected and linked files. A partial scan sets
  `WorkspaceFiles::incomplete`. Opening a result uses the normal document
  reader. See the [path inventory tests](test/quick_open.rs).
- [Project search](src/project_search.rs) applies include and exclude patterns
  to the same traversal, then opens candidate files through the checked
  document reader. A scan processes up to 64 MiB. Results carry zero-based Unicode
  positions and UTF-8 byte ranges for highlights. The [tests](test/project_search.rs)
  cover traversal, limits, filters and cancellation.
- `BubblewrapCommandRunner::new()` discovers `bwrap` and performs an isolation
  probe. The desktop reports availability and leaves command execution disabled
  even when the probe succeeds. Project file tools work without Bubblewrap.
- `AgentFsWorkspace` stages approved writes in a per-run AgentFS overlay and
  can reopen an unfinished review after restart. Before applying, it verifies
  host file digests and the directories needed by the staged changes. Apply
  preserves existing file permissions and reports incomplete rollback if the
  host changes during recovery. Discard closes an open review even if the
  project has moved. Project files stay read-only without a session.
- `WorkspaceCodeIndexer` respects ignore rules when scanning Rust, JavaScript,
  TypeScript and Python sources. It stores bounded chunks and records
  symbol names. Text search works while the embedding model loads. The next
  refresh can fill in missing vectors for unchanged files without rewriting
  files that already have them.

Exports are in [src/lib.rs](src/lib.rs). File work runs on blocking workers;
commands stream start, stdout/stderr chunks, and terminal results.

## Local Git projects

[`LocalRepository`](src/repository.rs) runs Git on blocking workers. The
[status reader](src/repository/passive_status.rs) uses a temporary Git
directory with the original object store and index. It keeps status from
launching a repository filesystem monitor or clean filter on folder
selection. Tracked files with configured external filters can make status
unavailable. Check dirty submodule worktrees separately.

[Hunk staging](src/repository/working_diff.rs) validates the literal file
path and the complete displayed patch against the selected index area.
It holds the checkout's index lock, applies the selected hunk to an isolated
index copy with hooks and external filters disabled, and publishes the copy
after rechecking the source. [Tests](test/repository_hunks.rs) cover stale
and injected diffs, split indexes and linked worktrees.

[Branch review](src/repository/branches.rs) resolves a local base and HEAD
to commit IDs. The change list starts at their merge base. A per-file diff
uses those same revisions and literal paths, including the source of a
rename. The handoff reads commit subjects from the same pinned range.

[Commit history](src/repository/history.rs) pins the current commit and
reads local objects through an isolated Git directory. File history uses
rename following. [Tests](test/repository_history.rs) cover shallow roots,
merge parents, type changes and paths containing unusual bytes. Patch
inspection reads an immutable pair of revisions and leaves HEAD alone.

[Worktrees](src/repository/worktrees/mod.rs) validates the registered root,
existing entries, branch name, source commit and unused destination.
Only the create operation adds a branch. A separate checkout step skips
repository hooks and external filters. If a later step fails, the adapter
leaves Git state and files for inspection. Project registration and starting
a chat are independent of checkout creation.

[Worktree tests](test/worktrees.rs) and [comparison tests](test/repository_branches.rs)
use temporary local repositories.

## File access and previews

[`read_context_document`](src/context.rs) checks files selected for a
project prompt separately from ordinary previews. It rejects protected
paths, symlinks, special files, invalid UTF-8 and sources over 1 MiB.
On Unix it opens each component relative to the previous directory with
symlink following disabled. See [attachment checks](test/excerpt_files.rs).

[path.rs](src/path.rs) canonicalizes roots and validates relative paths. Absolute
paths, parent traversal, `.git` components, and resolved paths outside the root
are rejected. Creating a missing path also validates its nearest existing
parent. Use `.` for the root in agent file/command tools.

[operations.rs](src/operations.rs) implements listing, literal search, reads,
new-file creation, and patch preparation. Agent reads of protected files require
the caller's explicit `allow_protected` decision. Protected names include `.env`
variants, package credential files, SSH private-key names, and common key/cert
extensions. Both file adapters reject mutations of protected paths, including
credentials reached through aliases or protected parent directories. Read approval
applies only to the requested read. The human-facing
`WorkspaceBrowser` is a separate read-only path, without the agent approval
flow; it still enforces root confinement, UTF-8, and the document size bound.

`prepare` returns a `WorkspacePreview` and, when appropriate, a mutation with
replacement bytes and an expected digest. `commit` revalidates the destination
and the prior content digest before writing. New files must not already exist.
[patch.rs](src/patch.rs) applies the supported unified patch format to one file;
it is not a shell invocation or a repository-wide Git patch operation.

Both workspace adapters use the file limits defined in `path.rs`.

| Operation | Limit |
| --- | --- |
| File reads, browser documents, new/replacement content | 1 MiB |
| Agent read response | 256 KiB |
| Input patch | 256 KiB |
| Agent file listing | 500 entries |
| Text search | 100 matches or 128 KiB of output |

The 500-entry cap belongs to the agent listing operation; it is not a cap on the
project explorer's direct-child listings. Listings/search use `ignore` walking
and their configured filters; browse and agent policies are deliberately
implemented separately.

## AgentFS review and command sandbox

Each session database stores a versioned approval record with its original
project and directory identities, original host file digests, and approved
replacement digests. Restart recovery verifies the existing database and delta
before reopening it for Apply or Discard. A file preview checks the original
host digest and staged replacement again before it builds the diff. A missing,
replaced, or inconsistent database requires recovery through the application.
Legacy overlays with staged edits lack the original approvals and cannot reopen.
An interrupted Apply may have changed project files, so its session cannot be
replayed after restart.

Desktop command tools are currently disabled. They can be re-enabled once an
AgentFS FUSE mount is bound into bubblewrap at `/workspace`; binding the host
root would bypass final review.

[command/mod.rs](src/command/mod.rs) passes an executable and argument vector
directly to Bubblewrap. It does not implicitly interpolate a shell command.
The sandbox binds the selected workspace writable at `/workspace`, exposes
read-only system/discovered toolchain mounts, masks protected workspace files
and Git metadata, clears the inherited environment, and creates a temporary
home. It has no network and no stdin. Host home access is limited to selected
toolchain/cache mounts rather than mounting the entire home directory.

Command arguments are limited to 64 entries and 32 KiB combined. A zero timeout
uses 120 seconds; the maximum is 600 seconds. Captured output keeps bounded
head/tail content (32 KiB per stdout/stderr capture) and UI streaming is capped
at 128 KiB per output reader. Results distinguish exit, timeout and cancellation;
validation or sandbox setup can fail before the command starts. Dropping the
consumer stream triggers process cancellation through the output receiver.

Rust/Node/pnpm discovery is performed when constructing the runner. pnpm uses
offline mode, a disposable writable store index, and read-only cached package
content when available. A host-installed executable or cached dependency is not
guaranteed to be discoverable in the sandbox. There is no unrestricted fallback
or network-enabled command policy.

## Verify

From the repository root:

```bash
cargo test --locked -p magenta-workspace
cargo doc --locked -p magenta-workspace --no-deps
```

Tests cover file operations, patch behavior and sandbox preparation.
[Command integration tests](test/command/mod.rs) require Linux, Bubblewrap and
working namespaces; they return early if the isolation probe fails. Exercise
real command execution on a supported host to verify those paths. Use
disposable workspaces for mutation tests.
