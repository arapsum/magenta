# Would extensions make Magenta more useful?

**Architecture study · 1 January 2027 · Decision open**

**Recommendation.** Keep the application independent of individual agents
and services through ports and adapters. Try a project task template in
the brief editor. Defer a public plugin API, executable package loader
and marketplace. The first stable workflow should work with every
optional integration disabled.

The developer benefits when their team can reuse a good brief, bring
in an issue or choose another agent without leaving the workspace.
The question is which of those needs requires installing code.

## Three different decisions

| Decision | Who benefits | Cost and recommendation |
| --- | --- | --- |
| Can Magenta replace an implementation behind an application interface? | Maintainers can swap a model provider or use a fake worker in recovery tests. | **Yes.** Keep internal interfaces small and specific to a use case. Ship adapters with the app. |
| Can a team add content or connect an existing program without rebuilding Magenta? | A team can share check suggestions or use its preferred coding agent. | **Selectively.** Try data-only templates and reuse existing agent protocols. Validate inputs and preserve the normal review path. |
| Can an independent author distribute executable code that changes Magenta at runtime? | Authors could support specialised workflows on their own release schedule. | **Defer.** This creates ongoing obligations for compatibility, permissions, revocation, incident response, crash recovery and support. We have no demonstrated need for that independence yet. |

[Hexagonal architecture](https://alistair.cockburn.us/hexagonal-architecture/)
describes the boundary between application behaviour and external
technology. Loading code at runtime is a separate packaging and trust
decision. A plugin host could sit outside the same application boundary
later. For now, keeping the interfaces internal lets us change them
alongside the implementation while the product is still evolving.

## What already works

- [The desktop](../crates/desktop/src/main.rs) supplies implementations
  for conversations, workspaces, indexing and storage. The
  [provider bindings](../crates/desktop/src/backends.rs) also coordinate
  authentication, model discovery, commands and tool support. Adding a
  provider affects what data leaves the machine. Keep those bindings
  under product review.
- [Custom profiles](coding-agents.md#installed-programs) already allow a
  new Agent Client Protocol (ACP) agent or terminal program. A new agent
  that speaks the supported protocol needs no Magenta SDK. The
  [ACP client](../crates/agents/src/protocol/acp.rs)
  currently supplies an empty MCP server list. A direct CLI still runs
  with the user's OS permissions.
- [Prompt templates](repeatable-tasks.md) already reuse text and variables.
  [Kanban](project-kanban.md) saves the brief locally. Structured, editable
  check suggestions belong to [stable scenario S1](product-specification.md#proposed-acceptance-criteria-for-the-local-release).
  This is the natural place to test whether shared templates add value.
- The [tool list](../crates/application/src/agent/tool/definition.rs)
  depends on the current run's policy. Giving extensions access to register
  arbitrary tools here could widen the authority of a read-only review.

## What other products teach us

| Evidence | Implication for Magenta |
| --- | --- |
| [GitHub issue forms](https://docs.github.com/en/communities/using-templates-to-encourage-useful-issues-and-pull-requests/syntax-for-issue-forms) let maintainers define fields and validation. [IntelliJ](https://plugins.jetbrains.com/docs/intellij/plugin-extension-points.html) distinguishes contributions made with data from those requiring code. | A team can change what a brief asks without taking over its UI. Let Magenta render the fields, keyboard behaviour and errors. |
| [Zed external agents](https://zed.dev/docs/ai/external-agents) use the [Agent Client Protocol](https://agentclientprotocol.com/protocol/v1/initialization) to connect separate runtimes and negotiate capabilities. | Use ACP for sessions. Qualification for managed execution still requires separate isolation and recovery tests. |
| [Ghostex connectors](https://ghostex.dev/docs/customize/connectors) can reuse connections across agents and start on demand. | Reuse account setup, then choose which project, agent and action may use it. Never extend a grant to all agents just because the account is connected. |
| [VS Code activation events](https://code.visualstudio.com/api/references/activation-events) defer work until a command or view needs it. Its [extension host](https://code.visualstudio.com/docs/configure/extensions/extension-runtime-security) has the application's permissions. | Activate optional integrations only on a relevant user action. A separate process can contain a crash while retaining broad access to the user's machine. |
| [Zed extensions](https://zed.dev/docs/extensions/developing-extensions) use WebAssembly for code and [capabilities](https://zed.dev/docs/extensions/capabilities) for operations such as invoking processes and downloading files. | If a need for third-party logic emerges, evaluate a small set of permitted host calls and strict resource limits. Keep decisions about privileges in Magenta. |

These examples establish feasibility. They do not establish that Magenta
users would install extensions or that a runtime would meet our latency
requirements.

## A small experiment before committing

Consider two teams adding `limit` to `GET /tasks`. One rejects zero with
HTTP 400. The other treats zero as an empty result. A global default
would quietly impose one team's rule on the other.

In **New task**, offer **Use template → API parameter**. Show the local
template's source and version. Ask for the endpoint, parameter and
expected response to invalid input. Suggest the unchanged default,
`limit=2` and `limit=0` cases in the ordinary check editor. Distinguish
suggestions from tests actually found in the project. A developer can
edit or remove each one. A missing test stays unmapped until resolved.

Start with one bundled example in the design study. Compare it against
the same task using the existing prompt library and a blank brief. If
reused across projects, try explicitly importing a small, versioned file
of fields and expected outcomes. No scripts, executable checks, automatic
repository activation, remote resources or hidden prompt additions.
Reject unknown schema versions and unsupported fields. Treat imported
text as untrusted, even when it comes from the team.

### Where an integration would fit

The arrows below show calls and data flow. Magenta defines the interfaces
used by each adapter. A static template can stay a local data file.

```mermaid
flowchart LR
    UI[Native brief editor] --> A[Prepare draft]
    A -->|Use template| T[Local template]
    A -->|Import issue| I[Future issue reader]
    T --> D[Validate draft suggestions]
    I --> D
    D --> UI
    UI -->|Owner confirms| V[Validate and save revision]
    V --> S[Task history]
```

Keep the two operations separate. Reading an issue needs an account and
an explicit destination. Filling a local template needs neither. Give
each adapter only the input for its operation. A networked adapter should
receive the selected issue reference and scoped access, never the rest
of the chat. The [application](../ARCHITECTURE.md#how-this-fits-the-existing-code)
validates contributions against the active project and draft version.
The saved revision contains the accepted content and its origin. Removing
or updating the template cannot change an approved revision or prevent
recovery. The [delegation contract](delegation-contract.md) still controls
launch, check execution, evidence, correction and integration. No extension
gets a task store, a UI handle or the ability to declare a check passed.

## If more flexibility is needed

| Need | Smallest viable option | When to reconsider |
| --- | --- | --- |
| Bring a GitHub or Linear issue into a task | First try pasting selected text. If that loses context, add one explicitly invoked read-only adapter with a preview. | A second tracker needs the same operation. Compare both before publishing a contract. |
| Let an agent query a team service | Evaluate the [Model Context Protocol (MCP)](https://modelcontextprotocol.io/docs/learn/architecture) for a specific tool. Keep credentials in a trusted adapter. Verify the operation and destination independently of [tool annotations](https://modelcontextprotocol.io/specification/latest/server/tools). | Teams need the same tool across agents. Require explicit project and run scope, cancellation and audit before enabling it. A local server also needs a separate launch trust decision. |
| Add domain-specific logic that data cannot express | Prototype a bounded transformation of selected input into suggestions. Evaluate [WebAssembly](https://docs.wasmtime.dev/security.html) with no ambient file or network grants, or an isolated process with a versioned message protocol. | Independent authors actually need to ship updates outside Magenta releases. Measure startup, memory, failure isolation and maintenance cost before selecting a runtime. |
| Add arbitrary panels, send hooks or approval buttons | Keep the native workspace and its decision controls under product ownership. Avoid loading native Rust libraries into the desktop. The [Rust ABI](https://doc.rust-lang.org/reference/items/external-blocks.html) has no stability guarantee. | Require a specific workflow that existing native controls cannot express and a separate design and trust review. |

## Decision criteria

1. **Value.** Have five developers prepare comparable changes with and
   without the template, alternating the order. Compare time to a correct
   brief, missed edge cases and edits. Keep it only if it saves time or
   prevents omissions without introducing wrong expectations. If plain
   templates do as well, keep the simpler option.
2. **Responsiveness.** Repeat the [desktop measurements](performance-checks.md)
   with zero and 100 installed but unused templates. No activation, file
   scan or connector request on Enter. Keep NFR-01's 100 ms p95 receipt
   and 250 ms ceiling. A stalled optional source must leave manual editing,
   ordinary chat and Stop usable.
3. **Authority and continuity.** Switch projects while suggestions are
   pending, replay a stale reply, remove a template and reopen an approved
   task. Verify zero cross-project content, new permissions, duplicate
   launches or changes to confirmed checks. A future host must validate
   requests at its own boundary.
4. **Ecosystem cost.** Before accepting executable packages, identify
   independent maintainers who need to ship on their own schedule.
   Demonstrate compatibility checks, permission review on update, limits
   on time and output, crash isolation, revocation and rollback. A public
   catalog adds publisher verification and incident handling.

This investigation proposes a design trial. The [release sequence](stable-release.md)
and existing execution rights remain unchanged.
