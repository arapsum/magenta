# Magenta design language · 0.1

**Proposed standard for the next desktop interface.** The primary user is
a developer coordinating agents and inviting teammates to review a change.
The test is whether that developer can leave a session, come back to a
failed check or an open finding, and make the right decision.

The [product specification](../product-specification.md) defines who may do
what. This document defines how the interface communicates it. Use
[tokens.css](tokens.css) as the source of values for new studies. The
[Alpha](../desktop-design.md) documents the shipping interface separately.

## Inspect the standard

Start with the [desktop screen gallery](screens.html) to see the proposed
interface across nine areas. The [21-step walkthrough](screens.html?tour=1#welcome)
follows a change from first launch to verified commit. The [screen map](screens/README.md)
links the designs to the requirements and identifies the proposed behavior.

Open the [interactive guide](index.html) from a local checkout. It needs
no server or build. The navigation above the window and the example
switches below it belong to the guide. The workspace illustrates one
layout for the next design review. The angular mark is provisional.

Use the [workspace comparison](compare.html) to try **Session**, **Review**
and **Board** with one task. The [owner walkthrough](studies.md) includes
screenshots, the trade-offs and four short trials.

| Page | Try it |
| --- | --- |
| [Workspace](index.html#workspace) | Open `src/app.test.js`, then follow Maya’s link to line 17. Use Escape to return. Compare the [failed check](index.html?case=correction) and [interrupted run](index.html?case=recovery). |
| [Foundations](index.html#foundations) | Switch themes to compare the actual colour values. Inspect the local type scale, gaps and corners. |
| [Components](index.html#components) | Compare action emphasis, focus, selected rows, status labels and icon shapes. These are state samples. |
| [Behaviour](index.html#behaviour) | Try the confirmation by keyboard and replay motion with and without reduced motion. |

The specimen uses synthetic sessions and the same [two-file patch](../wireframes/patch.js)
as the [earlier review study](../wireframes/direction.md). It holds drafts
in memory. Reset or reload clears them. The log is read-only. Approvals
are simulated. The page never contacts a provider, invokes Git or edits files.
Native resizing, persistence and response times still need product tests.

![Light workspace showing the project rail, sessions, agent reply, changes and Maya’s open finding](workspace-light.png)

[View the dark preview](workspace-dark.png) or [open in dark mode](index.html?theme=dark).

## Why would a developer choose this interface?

Ask this at every design review. Name one frequent task, show how the
developer handles it today and say what they should find easier in Magenta.
Judge first impressions separately from repeated use. A beautiful screen
can earn a trial. The [return-to-work exercise](studies.md#returning-to-work)
tests whether the developer would choose it again.

## Decisions that carry across screens

1. **Give the work the most space.** Keep a conversation, terminal or diff
   in view. A toolbar is quieter than the content it controls.
2. **Keep a stable place for each job.** Global commands live on the rail,
   sessions under projects, active work in the centre and related tools on
   the right. Changing tools leaves the session intact.
3. **Make authority visible.** Put the scope and effect beside the decision.
   A check belongs to a candidate. A finding belongs to its author and
   revision. Only the task owner can apply a change.
4. **Acknowledge input immediately.** On Enter, show the pending prompt
   in the conversation with the selected project and Stop. Preserve the
   user's draft and place on failure. [NFR-01–06](../non-functional-requirements.md#1-sending-a-prompt)
   define what counts as visible feedback in the native app.
5. **Reveal detail on demand.** Lead with the last reliable result. Expand
   to see the evidence. Keep consequential actions visible while folding
   routine output.
6. **Make a session recognisable on return.** Lead with its saved model
   mark and title. Keep pins and time secondary. Show the model name on
   hover, keyboard focus and in the accessible name. Use a neutral bubble
   for mixed or unknown models. Changing the composer default leaves
   earlier sessions alone.
7. **Say what needs attention.** Give a delegated task one extra line for
   the reason to return, such as **1 open finding** or **Check worker**.
   Carry the reason into the folded project header. Keep ordinary chats
   on one line. A model mark identifies a chat. It conveys no permissions
   or progress.

[Ghostex Classic](https://ghostex.dev/docs/basics/the-window) is the spatial
reference. Its session stays beside a project view. The design borrows the
attention to alignment across panes in [Linear’s redesign](https://linear.app/now/how-we-redesigned-the-linear-ui)
and the [GNOME keyboard guidance](https://developer.gnome.org/hig/guidelines/keyboard.html)
for focus order. The dimensions below are Magenta proposals.

## Composition

Measure the usable window inside system decorations. The numbers below are
logical pixels at the default text scale. Size regions with the type scale.
Keep a real drag region and let the host system own window controls.

| Region | Default | Behaviour |
| --- | --- | --- |
| Utility rail | 44 wide | Global navigation, search and the sidebar switch. Keep infrequent tools out of the primary path. |
| Project sidebar | 224 wide | One level of project grouping. Sessions carry a short title, state and time. Selecting a session sets context. Expanding a group never changes it. |
| Session | At least 400 when paired | Project and session identity above the thread. Cap prose at 672. Anchor the draft below. The terminal uses the entire available width. |
| Context | 40% of the workspace, 400–672 by default | One selected tool, such as Changes, Checks, Files or Kanban. Allow expansion, dismissal and a return to the session. |
| Shared toolbar | 44 high | Align headings, tabs and controls across panes. Keep project actions near the project and file actions near the file. |

Allow the rail, sidebar and both panes when at least **1068** units fit
(44 + 224 + 400 + 400). Collapse the sidebar first. Below **844**, show
one content pane with an explicit return. Below **560**, move rail actions
into the header or navigation view. Re-evaluate when text grows. A narrow
window can scroll in one direction and still exposes pending decisions.
Code may scroll horizontally in a wide panel. Wrap long lines on a small
screen and keep the new line number.

When production resizing is available, clamp the divider to the two pane
minimums, support arrow keys and double-click to restore the default.
Remember the user's split per project. A temporary shortage of space must
not overwrite that preference. Save the selected session, context tab, file,
scroll anchors, drafts and caret independently.

## Surfaces and colour

Start with neutral ink, cool paper and a restrained blue accent. Exclude
magenta, pink and violet from the interface, including the mark, focus
ring, syntax, selection, avatar and failure states. The product name stays.
Use the same roles in light and dark themes.

| Role | Use |
| --- | --- |
| `canvas`, `chrome`, `surface`, `raised` | Desk, navigation, work and foreground controls. Prefer aligned edges and space over nested containers. |
| `sky`, `sea` | Optional cool wash behind the workspace. Keep it static. Use opaque surfaces for code, menus and text inputs. |
| `ink`, `text`, `muted` | Headings and active values, reading text, secondary information. Reserve muted text for details the user can skip. |
| `line`, `edge`, `boundary` | Hairline dividers, decorative edges and required control boundaries respectively. A hairline alone cannot identify an input. |
| `hover`, `selected`, `accent`, `focus` | Pointer feedback, current destination, links and keyboard position. Also use a marker, weight or underline for selection. |
| `primary`, `primary-hover`, `on-primary` | One filled action per decision. Label it with a verb and object. Give other actions less emphasis. |
| `positive`, `caution`, `negative` | Green for measured success or additions, ochre for waiting, rust for failure or removal. Pair with a glyph and words or a diff sign. |

Use the named status surfaces for local emphasis. A green check beside
**3 checks passed** says nothing about integration. Keep an open finding
visible even after the owner applies a patch. Distinguish **Unavailable**
(no observation) from **Failed** (observed mismatch).

Target at least 4.5∶1 contrast for text and 3∶1 for focus and required
control boundaries. Check the actual composite when layering surfaces.
Use solid colours when transparency is reduced. Keep native high-contrast
colours and a visible focus outline in forced-colour mode.

## Type and spacing

Use Inter for the interface and JetBrains Mono for source, commands,
identifiers and measured values. Use the system sans and monospace families
when unavailable. Never require a font download. Use sentence case, tabular
figures for changing counts and plain language for action labels.

| Token | Size / line | Weight | Sample |
| --- | --- | --- | --- |
| `title` | 22 / 28 | 650 | A page title in configuration |
| `heading` | 17 / 24 | 620 | Review changes |
| `prose` | 15 / 24 | 400 | An agent reply or reviewer comment |
| `row` | 14 / 20 | 450 | Limit task results |
| `control` | 13 / 18 | 500 | Request changes |
| `meta` | 12 / 16 | 500 | Attempt 2 · 3 minutes ago |
| `code` | 13 / 20 | 400 | `GET /tasks?limit=0` |

- Use **4, 8, 12, 16, 20, 24, 32** for gaps and insets. Use 4 for
  inseparable items, 8 for related controls, 12–16 within a pane and
  20–32 between groups. A 1–2 px adjustment is for optical alignment.
- Round small marks at 5, controls at 8, the composer at 12 and the
  outer study window at 16. Keep adjoining panes square. Use pills for
  switches or short counts only.
- Draw symbols on a 24-unit grid at 16 px with a 1.65-unit stroke and
  rounded joins. Centre them in targets at least 28 × 28, usually 32 high.
  Every icon button has an accessible name and a visible hint on hover
  or focus. Use one symbol per action across views.
- Reserve the shallow shadow for a raised control or floating menu and
  the deeper one for a window. A selected item gets a fill and marker.
  Hover never moves its neighbours.

## Interaction contract

| Situation | Required response |
| --- | --- |
| Pointer, keyboard and focus | Distinguish idle, hover, pressed, selected, focused, unavailable and busy states. Draw a 2 px focus ring. Keep a reason visible for unavailable actions. A busy button retains its width and rejects repeats. |
| Navigation | Tab follows reading order. Arrow keys move within a tab set. Enter or Space activates. Escape goes back one level and restores the trigger. F8 finds the next decision even with a folded panel. Never steal focus for background work. |
| Draft and terminal | Input belongs to its session. A terminal owns ordinary typing and Tab. Ctrl+Tab moves to its controls and Shift+Esc hides it. Switching views never sends input or starts a process. |
| Long operation | Show local receipt in the next paint. Use **Preparing project** during local setup and **Starting** before a runner acknowledges work. Explain a prolonged wait and keep a stop or safe return route. |
| Feedback | A transient confirmation may fade. A failure, question or permission request persists in context and the inbox. Supply a route to the original work. Preserve last known data and label it when offline. |
| Recovery | Distinguish empty, loading, unreadable and interrupted. Name the last saved step and checkout. Inspect first when a writer might still exist. Prevent a duplicate launch. |
| Decisions | Prefer inline confirmation. Show audience before sharing and candidate, target, checks, findings and file count before applying. Default focus to Cancel. Esc never commits, publishes or delegates. Use a modal only when continuing elsewhere would be unsafe. |

Use **90 ms** for colour feedback, **150 ms** for an inline disclosure
and **180 ms** for a pane transition. Ease out once. Let the next input
interrupt. Focus, typing and live output update immediately. With reduced
motion, remove transitions and smooth scrolling. Never rely on animation
to communicate state.

### Authority in the Hono example

1. **Approved brief.** The agent may edit and check its own checkout.
   A direct terminal has separate permissions.
2. **Correcting · 1 of 1.** The runner saw HTTP 200 instead of 400.
   Keep the candidate, mismatch and limit together. A second failure
   pauses for a human decision.
3. **Ready for review.** The rerun passed. Maya can see the shared
   excerpt. The owner may act with her documentation request still open.
4. **Waiting for commit.** Applying changes local files. Commit and
   verification are separate steps. A moved target invalidates approval.

## Acceptance before adoption

Run `node docs/design-language/check.cjs` to check role references,
theme parity and foreground/background pairs without dependencies. This
checks the values. Exercise the interaction separately.

| Trial | Pass condition |
| --- | --- |
| 1440, 1068, 844 and 360 wide, then reverse | The active subject and pending decision remain reachable. Closing context restores the draft, caret and reading position. |
| Short window, longer titles and enlarged type | The active project and branch can be distinguished. Actions remain reachable without clipped labels. |
| Light, dark, reduced motion and keyboard alone | Status remains legible without colour. Focus is visible, predictable and reversible. No motion is required to follow a change. |
| A failed or unavailable check | A developer can name the candidate, observed result, remaining allowance and safest next action. Applying is impossible. |
| A shared review | The owner can state what Maya sees, what stays open, who can apply and whether a commit exists. |

Record wrong turns in the [owner review](../wireframes/README.md#review-record).
A change to a role should be checked across both themes, a quiet chat and
a dense review. Revise this standard and its examples together. The owner
still needs to choose a workspace layout and validate these design values
before native adoption.
