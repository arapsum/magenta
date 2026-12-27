//! Native file explorer, editor tabs and recently closed files.
use super::*;
use crate::components::agent_workbench::AgentWorkbench;
use std::path::Path;

const ROOT: &str = "/workspace/magenta";
pub(super) const HONO: &str = "/workspace/hono-crud";
const OPEN_FILES: [&str; 4] = ["README.md", "scripts/preview.py", "theme.json", "build.rs"];
const FILES: &[(&str, &str, &str)] = &[
    (".gitignore", "text", "/target\n"),
    (
        "build.rs",
        "rust",
        r#"use std::path::Path;

fn main() {
    let themes = Path::new("themes");
    for name in ["light", "dark"] {
        let source = themes.join(format!("{name}.json"));
        println!("cargo:rerun-if-changed={}", source.display());
    }
}
"#,
    ),
    (
        "Cargo.toml",
        "toml",
        "[package]\nname = \"workspace\"\nedition = \"2024\"\n",
    ),
    (
        "README.md",
        "markdown",
        "# Magenta\n\nA native desktop workspace for conversations and code.\n",
    ),
    (
        "theme.json",
        "json",
        "{\n  \"name\": \"Magenta\",\n  \"appearance\": \"system\"\n}\n",
    ),
    (
        "scripts/preview.py",
        "python",
        "print('Preparing previews')\n",
    ),
];

type ProjectFiles = &'static [(&'static str, &'static str, &'static str)];
struct PreviewProjectFiles(ProjectFiles);

impl WorkspaceBrowser for PreviewProjectFiles {
    fn canonicalize_root(&self, root: PathBuf) -> WorkspaceFuture<PathBuf> {
        Box::pin(async move { Ok(root) })
    }

    fn list_directory(&self, _: PathBuf, folder: String) -> WorkspaceFuture<Vec<WorkspaceEntry>> {
        let files = self.0;
        Box::pin(async move {
            let mut entries = Vec::new();
            if folder.is_empty() {
                let dirs = files
                    .iter()
                    .filter_map(|(path, _, _)| path.split_once('/').map(|(first, _)| first))
                    .collect::<std::collections::BTreeSet<_>>();
                entries.extend(dirs.into_iter().map(|name| WorkspaceEntry {
                    path: name.into(),
                    name: name.into(),
                    kind: WorkspaceEntryKind::Directory,
                }));
            }
            entries.extend(files.iter().filter_map(|(path, _, _)| {
                let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
                (parent == folder).then(|| WorkspaceEntry {
                    path: (*path).into(),
                    name: name.into(),
                    kind: WorkspaceEntryKind::File,
                })
            }));
            Ok(entries)
        })
    }

    fn file_paths(&self, _: PathBuf) -> WorkspaceFuture<WorkspaceFiles> {
        let files = self.0;
        Box::pin(async move {
            Ok(WorkspaceFiles {
                paths: files.iter().map(|(path, _, _)| (*path).into()).collect(),
                incomplete: false,
            })
        })
    }

    fn read_document(&self, _: PathBuf, path: String) -> WorkspaceFuture<WorkspaceDocument> {
        let files = self.0;
        Box::pin(async move {
            let (_, language, content) = files
                .iter()
                .find(|(candidate, _, _)| *candidate == path)
                .ok_or_else(|| {
                    WorkspaceError::new(std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "Preview document not found",
                    ))
                })?;
            Ok(WorkspaceDocument {
                path,
                content: (*content).into(),
                language: (*language).into(),
            })
        })
    }
}

fn mount_project(
    cx: &mut HeadlessAppContext,
    handle: WindowHandle<Root>,
    view: &Entity<MainView>,
) -> Entity<AgentWorkbench> {
    mount_files(
        cx,
        handle,
        view,
        ("Magenta", ROOT),
        FILES,
        Arc::new(TestPorts::default()),
    )
}

pub(super) fn mount_files(
    cx: &mut HeadlessAppContext,
    handle: WindowHandle<Root>,
    view: &Entity<MainView>,
    (name, root): (&str, &str),
    files: ProjectFiles,
    ports: Arc<TestPorts>,
) -> Entity<AgentWorkbench> {
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            ports.file_marks.lock().extend(
                [
                    ("build.rs", 3, 4, "Build theme assets"),
                    ("theme.json", 2, 2, "Default appearance"),
                    ("scripts/preview.py", 0, 0, "Render desktop previews"),
                    ("README.md", 2, 0, "Workspace overview"),
                ]
                .map(|(path, line, column, name)| ProjectLandmark {
                    path: path.into(),
                    line,
                    column,
                    name: name.into(),
                }),
            );
            let catalog = ProjectCatalog::new(ports.clone(), Arc::new(PreviewProjectFiles(files)))
                .with_landmarks(ports.clone());
            let workbench =
                cx.new(|cx| AgentWorkbench::new(catalog.clone(), ports, window, cx).docked());
            main.projects = Some(catalog);
            main.tab.workbench = Some(workbench.clone());
            main.tab_subscriptions = MainView::subscribe_to_tab(&main.tab, window, cx);
            let project = Project {
                name: name.into(),
                root: PathBuf::from(root),
                added_at: Timestamp(0),
                last_opened_at: Timestamp(0),
            };
            main.sidebar.update(cx, |sidebar, cx| {
                sidebar.set_projects(vec![project.clone()], cx);
            });
            main.set_project(Some(project), window, cx);
            main.tab.workbench_open = true;
            workbench
        })
    })
    .unwrap()
}

#[test]
#[ignore = "Exports the native file explorer, tabs and empty editor with a GPU renderer"]
fn export_workbench_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1480., 850.)),
        (AppearanceMode::Light, "light", (1480., 850.)),
        (AppearanceMode::Dark, "compact", (360., 580.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        populate_conversation(&mut cx, &view);
        let workbench = mount_project(&mut cx, handle, &view);
        if name == "compact" {
            save(&mut cx, handle, "compact-workbench-no-history");
        }

        cx.update_window(handle.into(), |_, window, cx| {
            workbench.update(cx, |workbench, cx| {
                for path in OPEN_FILES {
                    assert!(workbench.quick_open(Path::new(ROOT), path.into(), None, window, cx));
                }
            });
        })
        .unwrap();
        cx.run_until_parked();
        if name != "compact" {
            save(&mut cx, handle, &format!("{name}-workbench-files"));
        }

        for _ in OPEN_FILES {
            cx.update_window(handle.into(), |_, window, cx| {
                window.render_frame(cx);
                let close = gpui_kit::Keystroke::parse_with_os(
                    if cfg!(target_os = "macos") {
                        "cmd-w"
                    } else {
                        "ctrl-w"
                    },
                    cx.platform_info().os,
                )
                .unwrap();
                assert!(window.dispatch_keystroke(close, cx));
            })
            .unwrap();
            cx.run_until_parked();
        }
        workbench.read_with(&cx, |workbench, _| {
            assert_eq!(workbench.tab_count(), 0);
            assert_eq!(workbench.last_closed_file(), Some(OPEN_FILES[0]));
        });
        save(&mut cx, handle, &format!("{name}-workbench-empty"));
    }
}

#[test]
#[ignore = "Exports the native file bookmarks, history and pinned tabs"]
fn export_location_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1450., 820.)),
        (AppearanceMode::Light, "light", (1450., 820.)),
        (AppearanceMode::Dark, "compact", (360., 580.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        populate_conversation(&mut cx, &view);
        let workbench = mount_project(&mut cx, handle, &view);
        for path in ["theme.json", "README.md", "build.rs"] {
            cx.update_window(handle.into(), |_, window, cx| {
                workbench.update(cx, |workbench, cx| {
                    let position = (path == "build.rs")
                        .then_some(gpui_kit::component::input::Position::new(3, 4));
                    assert!(workbench.quick_open(
                        Path::new(ROOT),
                        path.into(),
                        position,
                        window,
                        cx
                    ));
                });
            })
            .unwrap();
            cx.run_until_parked();
            if path == "README.md" {
                cx.update_window(handle.into(), |_, window, cx| {
                    window.click("workbench-file-actions", cx);
                    window.within("popup-menu").click(0_usize, cx);
                })
                .unwrap();
                cx.run_until_parked();
            }
        }
        save(&mut cx, handle, &format!("{name}-project-navigation"));
        cx.update_window(handle.into(), |_, window, cx| {
            window.click("workbench-file-bookmarks", cx);
        })
        .unwrap();
        cx.run_until_parked();
        save(&mut cx, handle, &format!("{name}-project-bookmarks"));
    }
}

// Reproduce the empty, one-file, five-tab and hidden-explorer states from
// the project UI review, using a disposable in-memory JavaScript checkout.
const API_FILES: ProjectFiles = &[
    (
        "src/app.js",
        "javascript",
        r"import { Hono } from 'hono'

export const app = new Hono()
const tasks = new Map()

app.get('/tasks', (c) => c.json([...tasks.values()]))

app.post('/tasks', async (c) => {
  const { title } = await c.req.json()
  if (typeof title !== 'string' || !title.trim()) {
    return c.json({ error: 'A task title is required' }, 400)
  }

  const id = crypto.randomUUID()
  const task = { id, title: title.trim(), completed: false }
  tasks.set(id, task)
  return c.json(task, 201)
})
",
    ),
    (
        "src/app.test.js",
        "javascript",
        "import { test } from 'node:test'\n",
    ),
    (
        "src/server.js",
        "javascript",
        r"import { serve } from '@hono/node-server'
import { app } from './app.js'

const port = Number(process.env.PORT ?? 3000)

serve({ fetch: app.fetch, port }, (info) => {
  console.log('Tasks API listening on port', info.port)
})
",
    ),
    ("package.json", "json", "{ \"name\": \"hono-crud\" }\n"),
    ("README.md", "markdown", "# Tasks API\n"),
];

pub(super) fn api_preview(
    cx: &mut HeadlessAppContext,
    handle: WindowHandle<Root>,
    view: &Entity<MainView>,
) -> Entity<AgentWorkbench> {
    use magenta_core::{RepositoryChange, RepositoryChangeKind};
    // The headless renderer can capture several frames in one animation tick.
    // Show the selected tab at rest, including immediately after switching.
    cx.update(|cx| {
        crate::settings::update(|settings| settings.reduce_motion = true, cx);
    });
    view.update(cx, |main, cx| {
        let now = chrono::Utc::now().timestamp_millis();
        let history = [
            "Hono task API",
            "Route validation",
            "Testing with Node.js",
            "API status codes",
        ]
        .into_iter()
        .enumerate()
        .map(|(index, title)| {
            let id = index as u64 + 1;
            let mut item = summary(id, title);
            item.updated_at = Timestamp(now - i64::try_from(index).unwrap() * 3_600_000);
            item.created_at = item.updated_at;
            if index == 0 {
                item.mode = magenta_core::ConversationMode::Agent;
                item.workspace_root = Some(PathBuf::from(HONO));
            }
            item
        })
        .collect();
        main.sidebar
            .update(cx, |sidebar, cx| sidebar.set_history(history, cx));
    });
    load_titled_turns(
        cx,
        view,
        "Hono task API",
        &[
            (
                MessageRole::User,
                "Add a task creation endpoint and show me how to test it.",
            ),
            (
                MessageRole::Assistant,
                r#"The new endpoint accepts a task title and returns the created task with a **201** status.

### Try it locally

Start the server, then send a request from a second terminal.

```bash
curl -X POST http://localhost:3000/tasks \
  -H 'Content-Type: application/json' \
  -d '{"title":"Review project changes"}'
```

### What to check

| Request | Expected status |
| --- | --- |
| Valid title | 201 Created |
| Blank title | 400 Bad Request |
| Missing title | 400 Bad Request |

The tasks live in memory. Restarting the server clears the list."#,
            ),
        ],
    );
    let ports = Arc::new(TestPorts::default());
    *ports.checkout_branch.lock() = Some("feature/tasks".into());
    ports.checkout_changes.lock().extend([
        RepositoryChange {
            path: "src/app.js".into(),
            original_path: None,
            staged: Some(RepositoryChangeKind::Added),
            unstaged: Some(RepositoryChangeKind::Modified),
        },
        RepositoryChange {
            path: "src/app.test.js".into(),
            original_path: None,
            staged: None,
            unstaged: Some(RepositoryChangeKind::Untracked),
        },
        RepositoryChange {
            path: "README.md".into(),
            original_path: None,
            staged: None,
            unstaged: Some(RepositoryChangeKind::Modified),
        },
    ]);
    mount_files(cx, handle, view, ("hono-crud", HONO), API_FILES, ports)
}

#[test]
#[ignore = "Exports native project layouts with the GPU renderer"]
fn export_project_workbench_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1680., 920.)),
        (AppearanceMode::Light, "light", (1500., 850.)),
        (AppearanceMode::Dark, "split", (1190., 720.)),
        (AppearanceMode::Dark, "compact", (360., 600.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        let workbench = api_preview(&mut cx, handle, &view);
        if name == "dark" {
            save(&mut cx, handle, "dark-api-start");
        }
        for (index, path) in [
            "src/app.js",
            "src/app.test.js",
            "src/server.js",
            "package.json",
            "README.md",
            "src/server.js",
        ]
        .into_iter()
        .enumerate()
        {
            cx.update_window(handle.into(), |_, window, cx| {
                workbench.update(cx, |workbench, cx| {
                    assert!(workbench.quick_open(Path::new(HONO), path.into(), None, window, cx));
                });
            })
            .unwrap();
            cx.run_until_parked();
            if index == 0 && matches!(name, "dark" | "light") {
                cx.update_window(handle.into(), |_, window, _| window.activate_window())
                    .unwrap();
                cx.run_until_parked();
                cx.update_window(handle.into(), |_, window, cx| {
                    window.render_frame(cx);
                    for _ in 0..3 {
                        let key =
                            gpui_kit::Keystroke::parse_with_os("shift-down", cx.platform_info().os)
                                .unwrap();
                        window.dispatch_keystroke(key, cx);
                    }
                })
                .unwrap();
                save(&mut cx, handle, &format!("{name}-api-selection"));
                cx.update_window(handle.into(), |_, window, cx| {
                    window.click("workbench-path-src/app.js", cx);
                })
                .unwrap();
                cx.run_until_parked();
                cx.update_window(handle.into(), |_, window, cx| {
                    window.render_frame(cx);
                    let key =
                        gpui_kit::Keystroke::parse_with_os("down", cx.platform_info().os).unwrap();
                    assert!(window.dispatch_keystroke(key, cx));
                })
                .unwrap();
                save(&mut cx, handle, &format!("{name}-api-tree-focus"));
                cx.update_window(handle.into(), |_, window, cx| {
                    let key =
                        gpui_kit::Keystroke::parse_with_os("down", cx.platform_info().os).unwrap();
                    assert!(window.dispatch_keystroke(key, cx));
                })
                .unwrap();
                save(&mut cx, handle, &format!("{name}-api-tree-next"));
            }
        }
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            if matches!(name, "compact" | "split") {
                window.click("workbench-wrap", cx);
            }
        })
        .unwrap();
        cx.advance_clock(std::time::Duration::from_millis(650));
        save(&mut cx, handle, &format!("{name}-api-files"));
        if name == "dark" {
            cx.update_window(handle.into(), |_, window, cx| {
                window.click("toggle-workbench-explorer", cx);
            })
            .unwrap();
            save(&mut cx, handle, "dark-api-hidden");
            cx.update_window(handle.into(), |_, window, cx| {
                window.click("workbench-expand", cx);
            })
            .unwrap();
            save(&mut cx, handle, "dark-api-expanded");
        }
    }
}

#[test]
#[ignore = "Exports local file previews and a reply chart with the native renderer"]
fn export_file_and_chart_previews() {
    const FILES: ProjectFiles = &[
        (
            "plan.md",
            "markdown",
            "# Release checklist\n\nReview the diagnostics panel before inviting testers.\n\n\
             1. Verify the reset flow with a disposable profile.\n\
             2. Compare launch times on Wayland and X11.\n\
             3. Run the smoke checks and record the results.\n\n\
             ## Verification\n\n\
             | Area | Result |\n| --- | --- |\n| Profile reset | Passed |\n| Native launch | In review |\n",
        ),
        (
            "launch-times.csv",
            "text",
            "Session,Before (ms),After (ms),Notes\n\
             Wayland,930,760,\"Fresh profile, same machine\"\n\
             X11,1010,830,\"Resized window\"\n\
             Wayland (warm),710,685,\"Settings already loaded\"\n",
        ),
    ];
    let (mut cx, handle, view) = preview(AppearanceMode::Dark, (1400., 850.), false);
    load_turns(
        &mut cx,
        &view,
        &[
            (MessageRole::User, "How did launch times change?"),
            (
                MessageRole::Assistant,
                "Here are the launch timings from the disposable profiles.\n\n\
                 | Session | Before (ms) | After (ms) |\n\
                 | --- | ---: | ---: |\n\
                 | Wayland | 930 | 760 |\n\
                 | X11 | 1010 | 830 |\n\
                 | Wayland (warm) | 710 | 685 |\n",
            ),
        ],
    );
    click_preview_control(&mut cx, handle, "table-chart-toggle");
    save(&mut cx, handle, "dark-answer-chart");

    let workbench = mount_files(
        &mut cx,
        handle,
        &view,
        ("Release checks", ROOT),
        FILES,
        Arc::new(TestPorts::default()),
    );
    for (path, output) in [
        ("plan.md", "dark-markdown-preview"),
        ("launch-times.csv", "dark-data-viewer"),
    ] {
        cx.update_window(handle.into(), |_, window, cx| {
            workbench.update(cx, |workbench, cx| {
                assert!(workbench.quick_open(Path::new(ROOT), path.into(), None, window, cx));
            });
        })
        .unwrap();
        click_preview_control(&mut cx, handle, "toggle-file-preview");
        save(&mut cx, handle, output);
    }
}

fn click_preview_control(
    cx: &mut HeadlessAppContext,
    handle: WindowHandle<Root>,
    id: &'static str,
) {
    cx.run_until_parked();
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click(id, cx);
    })
    .unwrap();
}
