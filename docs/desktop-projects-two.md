# Projects in Magenta, round two

23 December 2026

The [first twelve features](desktop-projects.md) help people choose a project
and review their work. This round follows a developer from a search result to
the change that explains it, then back to the original line. Each row gives
a reference and a way to check the feature in Magenta.

[Organize projects](../README.md#organize-projects) ·
[Search project contents](../README.md#search-project-contents) ·
[Browse commit history](../README.md#browse-commit-history) ·
[Return to a line](../README.md#return-to-a-line)

## Native previews

These screenshots use local sample projects. Try selecting a function in
an open file and pressing **Ctrl+Shift+F** (**Cmd+Shift+F** on macOS).
Open a match, then choose **… → View file history** to see when it changed.

| Choose a project | Find a change |
| --- | --- |
| [![Focus the sidebar on a single group](../assets/magenta-focused-projects.png)](../assets/magenta-focused-projects.png) | [![Search for a whole word in Rust files outside tests](../assets/magenta-project-search.png)](../assets/magenta-project-search.png) |
| [![Restore a hidden project](../assets/magenta-hidden-projects.png)](../assets/magenta-hidden-projects.png) | [![Browse recent commits and their authors](../assets/magenta-commit-history.png)](../assets/magenta-commit-history.png) |
| [Pinned files and navigation](../assets/magenta-file-navigation.png) | [History of one file](../assets/magenta-file-history.png) |
| [Named line bookmarks](../assets/magenta-file-bookmarks.png) | [Read a patch in a compact window](../assets/magenta-commit-diff.png) |

## Organize projects

| # | Feature | Reference | Acceptance check |
| --- | --- | --- | --- |
| 1 | Project colors | [IntelliJ IDEA project colors](https://blog.jetbrains.com/idea/2024/01/top-10-ui-updates-in-intellij-idea/) | Distinguish two folders with the same name by color. Reopen the app, then clear one color. |
| 2 | Group focus | [Ghostex Spaces](https://ghostex.dev/docs/basics/projects) | Limit the sidebar to a group. Return to all projects with the previous grouping intact. |
| 3 | Hide and restore | [Ghostex parked sessions](https://ghostex.dev/docs/basics/sidebar) | Set aside a folder without forgetting it. Restore its preferences and open one of its existing chats. |

## Find code

| # | Feature | Reference | Acceptance check |
| --- | --- | --- | --- |
| 4 | Project text search | [VS Code search across files](https://code.visualstudio.com/docs/editing/codebasics) | Find text inside a file whose name does not match. Open the result at its line and column. |
| 5 | Search filters | [VS Code search options](https://code.visualstudio.com/docs/editing/codebasics) | Include source files, exclude fixtures, then compare matches with case and whole-word filters on and off. |
| 6 | Search from a selection | [VS Code selection search](https://code.visualstudio.com/docs/editing/codebasics) | Select a symbol in a file and start a search with that exact text. The chat draft stays untouched. |

## Understand changes

| # | Feature | Reference | Acceptance check |
| --- | --- | --- | --- |
| 7 | Recent commits | [GitHub Desktop branch history](https://docs.github.com/en/desktop/making-changes-in-a-branch/viewing-the-branch-history-in-github-desktop) | Find a local commit by title or abbreviated ID. Clear the filter to return to the list. |
| 8 | File history | [VS Code Timeline](https://code.visualstudio.com/docs/sourcecontrol/history) | From a file, browse the commits that changed it. Omit changes that affected only other files. |
| 9 | Commit inspection | [GitHub Desktop commit details](https://docs.github.com/en/desktop/making-changes-in-a-branch/viewing-the-branch-history-in-github-desktop) | Open the changed files and patch of an earlier commit. Keep the current branch, index and local edits intact. |

## Return to work

| # | Feature | Reference | Acceptance check |
| --- | --- | --- | --- |
| 10 | Named line bookmarks | [IntelliJ IDEA bookmarks](https://www.jetbrains.com/help/idea/bookmarks.html) | Label a line, restart, jump back, rename it and remove it. A different project with the same path has separate bookmarks. |
| 11 | Back and forward | [VS Code navigation](https://code.visualstudio.com/docs/reference/default-keybindings) | Jump between files and between lines in one file. Go back, then take a new path and verify that forward history resets. |
| 12 | Pinned file tabs | [VS Code pinned editors](https://code.visualstudio.com/docs/configure/custom-layout) | Pin a reference file, open several files and close the others together. Keep the current file and pins. |
