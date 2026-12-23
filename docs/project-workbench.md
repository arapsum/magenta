# Project workbench design

23 December 2026

The test case is a small JavaScript project with a README, package manifest,
server, application and tests. Start with the explorer open, choose a file,
switch among all five tabs, then hide the explorer. Repeat in a light theme
and in a narrow window. The chat, its draft and any pending review should
survive each layout change.

## Twelve improvements

| # | Design decision | Benchmark | How to check it in Magenta |
| --- | --- | --- | --- |
| 1 | Keep project and branch together | [Zed Git panel](https://zed.dev/docs/git) | Read the branch without opening Changes. A plain folder has no invented branch. |
| 2 | Make the empty editor useful | [VS Code Welcome page](https://code.visualstudio.com/docs/getstarted/personalize-vscode) | Open a file, search project text or inspect changes directly. Reopen a recent file at its saved position. |
| 3 | Align the two navigation rows | [IntelliJ Project window](https://www.jetbrains.com/help/idea/project-tool-window.html) | Files and Changes line up with the editor tabs. Check the change count with one file both staged and modified. |
| 4 | Make directory depth visible | [Zed project panel](https://zed.dev/docs/project-panel) | Follow the guides and chevrons into nested folders. Recognize empty folders and a project with no files. |
| 5 | Distinguish keyboard focus from the open file | [IntelliJ file tracking](https://www.jetbrains.com/help/idea/project-tool-window.html) | Move with the arrow keys. A row holds focus and the current file stays marked. |
| 6 | Add explorer controls | [Zed reveal and collapse](https://zed.dev/docs/project-panel) | Refresh the list, collapse the folders and reveal a deeply nested file from Quick Open. Preserve the editor and its selection. |
| 7 | Use readable file type symbols | [VS Code file icons](https://code.visualstudio.com/docs/configure/themes#file-icon-themes) | Distinguish JavaScript, TypeScript, tests and manifests in the tree and tab strip. |
| 8 | Carry Git status into the tree | [VS Code change indicators](https://code.visualstudio.com/docs/sourcecontrol/staging-commits) | Find an edited file inside a collapsed folder. Expand it to see its status. |
| 9 | Strengthen the active tab | [Zed tabs](https://zed.dev/docs/visual-customization) | Identify the current editor among five open files, even with a pinned tab and the explorer hidden. |
| 10 | Turn the path into navigation | [VS Code breadcrumbs](https://code.visualstudio.com/docs/editing/editingevolved#breadcrumbs) | Reveal a parent directory from the editor. The filename stays visible in a long path. |
| 11 | Make reading and attaching precise | [IntelliJ status bar](https://www.jetbrains.com/help/idea/guided-tour-around-the-user-interface.html), [VS Code wrapping](https://code.visualstudio.com/docs/editing/codebasics), [Ghostex line feedback](https://ghostex.dev/docs/views/changes) | Check language and position, wrap long lines and verify the exact line range before attaching it to the draft. |
| 12 | Expand code and return to chat | [VS Code Zen Mode](https://code.visualstudio.com/docs/configure/custom-layout) | Expand the workbench, then restore the split with the same file, project and chat draft. |

## Native previews

Use the [GPU preview instructions](../crates/ui/README.md#interface-previews)
with the `export_project_workbench_previews` suite. It runs on an in-memory
checkout and leaves real projects and conversations untouched.

| Workspace | What to look for |
| --- | --- |
| [Start a project](../assets/magenta-workbench-start.png) | Actions follow the files and Git status available in this checkout. |
| [Select code](../assets/magenta-workbench-selection.png) | The attachment ends on line three even though the cursor is at the start of line four. |
| [Switch files](../assets/magenta-code-workbench.png) | The selected row and active tab track the same file. Staged and working tree markers share one path. |
| [Use the light theme](../assets/magenta-workbench-light.png) | The same icons and statuses stay distinct against a light background. |
| [Hide the explorer](../assets/magenta-workbench-hidden.png) | The path still leads back to the selected file. |
| [Expand code](../assets/magenta-workbench-expanded.png) | The restore control sits beside Close. |
| [Read on a narrow screen](../assets/magenta-workbench-compact.png) | Lines wrap and file actions remain reachable. |

## File artwork

The bundled [TypeScript](https://thesvg.org/icons/typescript/default.svg),
[React](https://thesvg.org/icons/react/default.svg) and
[Node.js](https://thesvg.org/icons/nodejs/default.svg) marks come from
[theSVG](https://thesvg.org/) under its [MIT license](../crates/desktop/assets/icons/theSVG-license.txt).
The respective owners retain their trademarks. Magenta renders these and the
existing JavaScript mark locally, including when the network is unavailable.
