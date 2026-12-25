# magenta-agents

Local coding agent discovery, sessions and controlling terminals. This crate
has no dependencies on Magenta's chat, storage, provider or workspace layers.
The desktop UI owns session controls and the decision to launch.

- [catalog](src/catalog.rs) checks paths and builds a concrete launch review.
  Discovery does no version probing or installation. A launch is always
  explicit. The child receives an allowlisted environment and separate arguments.
- [session](src/session.rs) connects the child to bounded queues and a worker
  that owns shutdown. A JSON frame is limited to 1 MiB. Stderr is discarded.
- [protocol](src/protocol/mod.rs) negotiates ACP v1 or Codex app-server v2,
  matches responses to requests and limits a connection to one active turn.
  [decisions](src/protocol/decisions.rs) maps agent requests to local serial
  numbers. Unrecognized client requests fail closed.
- [terminal](src/terminal.rs) provides PTY input, output and resize. A VT
  screen is rendered by the UI. Terminal text has no protocol authority.
- [library](src/library.rs) uses private atomic replacements and detects
  concurrent updates to the local profile and recovery library.

## Checks

Run `cargo test --locked -p magenta-agents` for the protocol, persistence,
process and terminal tests. Unix integration tests use Python 3, a disposable
folder, and the host's PTY implementation. The ignored installed-agent tests
expect an isolated home and an explicitly chosen built-in index. They open
a native session or wait for terminal output without sending a prompt.
The CLI can still contact its provider.

See [Coding agents](../../docs/coding-agents.md) for the owner workflow
and [the threat model](../../docs/threat-model.md) for the trust boundary.
