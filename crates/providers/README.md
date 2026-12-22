# magenta-providers

Provider adapters implementing the contracts in `magenta-core`. This crate
owns HTTP, authentication, wire serialization, and stream decoding. It does not
render UI, persist conversations, or execute workspace tools.
[Workspace overview](../../README.md).

## Public API

[src/lib.rs](src/lib.rs) exports the following adapters.

- `OpenAiProvider::new()` implements `ChatProvider`, `AgentProvider`,
  `ModelCatalog`, and `ProviderAuthenticator`. Clones share its authentication
  and HTTP state, allowing desktop composition to inject the same account into
  chat, agent, and model-discovery workflows.
- `AnthropicProvider::new(key)` and `OllamaProvider::new()` implement
  chat, model discovery and a chat-only `/explain` catalog. The desktop
  selects one at startup. Neither implements project agents.
- `DemoProvider::new(initial_delay, chunk_delay)` implements `ChatProvider` with
  deterministic local responses. Zero durations are useful in tests. It does
  not implement account login, model discovery, or workspace-agent tools.

The current OpenAI adapter uses ChatGPT OAuth and the Codex backend endpoint
configured in [openai/mod.rs](src/openai/mod.rs). It is not an API-key-configured
adapter for the public OpenAI API.

Model choices come from the signed-in account's live catalog; Magenta does not
maintain a fixed list of GPT generations. The Codex compatibility version is
`0.167.0`, independent of Magenta's package version. Older compatibility values
can hide new models: GPT-6.1 Terra requires `0.159.0` or later, as described in
the [current model documentation](https://learn.chatgpt.com/docs/models#choose-a-model).
This baseline exposes GPT-6.1 Sol, GPT-6.1 Terra, GPT-6 Sol, and GPT-6 Luna when
the account advertises them. The picker scrolls to keep longer catalogs
reachable. Restart Magenta after upgrading to refresh the model list.

## Chat previews

[Anthropic](src/anthropic/mod.rs) reads the
[model catalog](https://platform.claude.com/docs/en/api/models/list)
and rechecks the selected model's limits and image capability before
sending the Messages request. [Stream decoding](src/anthropic/stream.rs)
handles [Claude streaming events](https://platform.claude.com/docs/en/build-with-claude/streaming).
[Fixture tests](test/anthropic.rs) use synthetic credentials and payloads.

[Ollama](src/ollama/mod.rs) accepts installed text chat models on the
fixed IPv4 loopback endpoint. It checks the server's cloud status before
discovery and sending, inspects model capabilities and caps the context
window at 8,192 tokens. [Loopback tests](test/ollama.rs) exercise the
[chat stream](https://docs.ollama.com/api/chat), a disconnect on
cancellation and refusal to follow a redirect.

The [shared HTTP client](src/preview.rs) disables proxies and redirects.
It enters the existing HTTP runtime for each body poll. Dropping the
stream releases the connection without a detached reader.

## Source map

| Module | Responsibility |
| --- | --- |
| [openai/mod.rs](src/openai/mod.rs) | Model catalog, chat streaming, request headers, HTTP error classification |
| [openai/auth/mod.rs](src/openai/auth/mod.rs) | Browser login, loopback callback, credential restore, refresh and sign-out |
| [openai/auth/claims.rs](src/openai/auth/claims.rs) | Account metadata extraction from authentication claims |
| [openai/wire/mod.rs](src/openai/wire/mod.rs) | Request/response payloads, model metadata, attachments and continuation serialization |
| [openai/sse.rs](src/openai/sse.rs) | Server-sent-event framing and decoding |
| [openai/agent/mod.rs](src/openai/agent/mod.rs) | Tool-call streams and provider-specific start/resume handling |
| [openai/http.rs](src/openai/http.rs) | HTTP construction, sending and bounded body reads |
| [demo/mod.rs](src/demo/mod.rs), [contract.rs](test/contract.rs) | Deterministic provider and test contract helpers |

## Authentication and streaming

`begin_login` returns an `AuthorizationSession`: the UI opens its browser URL
and waits for its completion future. The adapter uses PKCE and validates the
callback state. The current loopback callback uses port 1455 and a five-minute
deadline. A stale callback gets an HTTP 400 and leaves the current sign-in
pending. The browser acknowledges receipt. Magenta reports success only after
exchanging the code and saving the credential.

Credentials use the OS keyring under service `dev.magenta.desktop` and account
`openai-codex`. Linux opens a fresh Secret Service session per operation so a
failed first connection can recover. Account changes share a lock through the
blocking save or delete, including when the requesting UI task is canceled.
A revision check rejects callbacks that arrive after disconnect.

The adapter restores accounts, refreshes expiring credentials, and retries an
unauthorized responses request once after forced refresh. Wire and transport
failures map to `ProviderErrorKind`; only allowlisted HTTP diagnostics may be
persisted as `MessageFailure`. Raw response bodies stay outside user-facing
failure payloads.

Chat streams emit start, text deltas, and one terminal outcome, or a typed
failure. Agent streams additionally return tool calls and opaque continuation
payloads. The application executes the tools and supplies their results on
`resume`; the adapter does not grant approvals or access the workspace itself.
Both paths encode managed image attachments on a blocking worker. With a
project attached the provider can answer directly or request available tools.
Attaching a project does not force a tool call.

## Verify and extend

From the repository root:

```bash
cargo test --locked -p magenta-providers
cargo doc --locked -p magenta-providers --no-deps
```

Tests cover deterministic stream contracts, SSE parsing, authentication,
wire payloads and failure classification. The [Linux keyring checks](../../docs/development.md#verify-sign-in-and-keyring-recovery)
use a private D-Bus, a temporary home and the separate service name
`dev.magenta.desktop.test`. CI runs the scripted provider check. The opt-in
interactive test verifies real sign-in and model discovery across restarts.
Streaming requires a separate connected-account check.

A new provider should implement the needed core ports, map its failures and
completion metadata, and add stream/wire tests. Wire it in the desktop crate;
do not introduce provider-specific JSON into UI or application workflows.
See [error handling](../../docs/error-handling.md).
