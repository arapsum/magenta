# magenta-desktop

The executable and composition root for Magenta. The Cargo package is
`magenta-desktop`; its binary is **`magenta`**. It is the workspace's default
member. Every package inherits edition 2024, Rust 1.99.1, and the
`0.1.0-alpha.1` candidate version. [Workspace overview](../../README.md).

## Startup and service wiring

[src/main.rs](src/main.rs) initializes diagnostics before fallible application
setup, creates the GPUI Kit application and asset source, initializes settings
and themes, and opens the main window.

It constructs and injects:

| Adapter/workflow | Used for |
| --- | --- |
| `OpenAiProvider` | Shared chat, agent, authentication and model-catalog ports |
| `AnthropicProvider`, `OllamaProvider` | Opt-in chat previews with provider-specific catalogs and limits |
| `TursoAppStore` | Conversation history, assistant traces, and project registration |
| `TursoAgentDatabase`, `LocalEmbeddingProvider` | Project instructions, memory, indexed code, content cache, sessions and local embeddings |
| `TomlSettingsStore` | Persistent appearance, typography, generation, and onboarding preferences |
| `JsonNoteStore` | Working notes, source links and revisions in `notes.json` |
| `JsonPromptStore` | Named templates in `prompts.json` under the local Magenta data directory |
| `LocalWorkspace`, `AgentFsWorkspace`, `WorkspaceCodeIndexer` | Read-only browsing, staged workspace tools, final review, and code indexing |
| `BubblewrapCommandRunner` readiness probe | Reports local sandbox availability; commands remain disabled in the current desktop build |
| `SendMessage`, `RegenerateMessage`, `RunWorkspaceAgent`, `ConversationHistory`, `ProjectCatalog` | Workflows passed into the UI |

[Provider wiring](src/backends.rs) reads the selected destination before
creating clients. A session uses one chat provider, including for titles
and retries. Missing configuration disables the affected preview. Chat-only
sessions retain local review recovery. [Boundary tests](test/backends.rs)
reject even same-named models across providers.

The startup paths are selected here using platform data/config directories.
The UI performs asynchronous account/history/settings loading after composition.
Attaching a project enables file tools. Desktop commands stay disabled even
when the Bubblewrap probe succeeds. Failure to create the main window exits
with a failing status. Recoverable theme or diagnostics failures can use
fallbacks and present a warning once the window exists.

## Platform, assets, and diagnostics

Linux window options configure the custom client-side chrome. Internal layout,
including the rule that the titlebar stays beside the full-height sidebar,
belongs to [magenta-ui](../ui/README.md).

`MagentaAssets` embeds custom icons from [assets/icons](assets/icons) and the
workspace [assets/icons](../../assets/icons), then falls back to GPUI Kit's
assets. Theme JSON is embedded by `magenta-ui`. Asset registration must include
both loading and listing when adding application-owned icons.

[src/diagnostics.rs](src/diagnostics.rs) configures tracing, stderr output, daily
file rotation and seven retained log files. The process keeps the non-blocking
writer guard alive until shutdown. A panic hook records diagnostics and then
delegates to the prior panic handler. There is no built-in telemetry upload.

## Run and verify

From the repository root:

```bash
cargo run --locked -p magenta-desktop
cargo test --locked -p magenta-desktop
cargo doc --locked -p magenta-desktop --no-deps
```

The current unit tests check diagnostics configuration. They do not launch a
real GUI or test every library crate. The
[development guide](../../docs/development.md) lists workspace test commands,
Linux dependencies, and manual window checks. Launching the binary uses the user's normal local
database/settings and can restore their provider account.

Keep this crate focused on startup and wiring. New persistence/provider logic
belongs in its adapter crate, workflows in `application`, and interaction or
layout changes in `ui`.
