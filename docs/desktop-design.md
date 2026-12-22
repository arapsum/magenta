# Magenta desktop design

A chat can start with a question, grow into a project and open beside code.
The same three places should stay recognizable throughout that sequence.

- **Left edge** — Search, start a chat, review work and return to a project.
  The account and sidebar toggle stay visible as history scrolls.
- **Top edge** — Switch conversations on the left. Open a temporary chat,
  check notes or split the workspace on the right. On a crowded title bar,
  the first two shortcuts shrink to icons and then move into the tabs menu.
- **Reading column** — Type above the tools. The model, effort and send
  action keep their positions when typing begins. A starter fills a draft
  for review. Attaching a folder reveals its name, files and changes.

## References and decisions

The paired light and dark workspace references informed the serif greeting,
thin dividers and floating conversation. The following studies helped decide
which ideas fit a desktop app that also reads and edits files.

| Reference | Decision for Magenta |
| --- | --- |
| [MonoCode](https://www.usemono.dev/) and [Ghostex window tour](https://ghostex.dev/docs/basics/the-window) | Keep project navigation narrow. Give the active project an icon in its tab and leave more horizontal room for conversation and code together. |
| [T3 Code](https://t3.codes/) and its [welcome page](https://t3.codes/docs/welcome-page) | Give the editor its own row. Keep the provider, model and effort together at the point of sending. |
| [Linear’s design refresh](https://linear.app/now/behind-the-latest-design-refresh) | Align the two headers. Keep workspace actions in predictable positions and use a neutral selection fill with one accent cue. |
| [Minimal Agent Desktop UI on Dribbble](https://dribbble.com/shots/27160331-Minimal-Agent-Desktop-UI) and [Promptly on Behance](https://www.behance.net/gallery/227751367/Promptly-AI-Powered-Chatbot-UI-Design-%28Dark-Mode%29) | Give the first draft the most space on the start screen. Use small suggestions and carry the same hierarchy through both themes. |
| [NeuroNest on Behance](https://www.behance.net/gallery/230621009/NeuroNest-Startup-LLM-AI-SaaS-Tool-Dashboard-Design) | Float temporary conversations on the right when there is room to see the original workspace. Keep the provider and retention notice visible. |
| [Pinterest’s guide to chat themes](https://guide.pinterest.com/design/messenger-theme-ai-ideas/) | Check everyday messages, code, controls and longer replies together. Reserve saturated color for identity, focus and meaningful states. |

## Checking a change

Use the [native preview exporter](../crates/ui/README.md#interface-previews)
to compare both themes with the same sample data. Check the
[dark start](../assets/magenta-start-dark.png), [light start](../assets/magenta-start-light.png),
[conversation](../assets/magenta-conversation.png), temporary chat in
[dark](../assets/magenta-temporary.png) and [light](../assets/magenta-temporary-light.png)
and [workbench](../assets/magenta-code-workbench.png).

Check a narrow window with several tabs, then a split chat with a long
model name. With an empty draft, type a single character and then paste a
multiline example. Check that the picker remains reachable, that focus
returns after closing an overlay and that no draft is submitted by a
starter or lost during a resize.
