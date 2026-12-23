//! Native file explorer, editor tabs and recently closed files.
use super::*;
use crate::components::agent_workbench::AgentWorkbench;
use std::path::Path;

const ROOT: &str = "/workspace/magenta";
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

struct PreviewProjectFiles;

impl WorkspaceBrowser for PreviewProjectFiles {
    fn canonicalize_root(&self, root: PathBuf) -> WorkspaceFuture<PathBuf> {
        Box::pin(async move { Ok(root) })
    }

    fn list_directory(&self, _: PathBuf, folder: String) -> WorkspaceFuture<Vec<WorkspaceEntry>> {
        Box::pin(async move {
            let mut entries = Vec::new();
            if folder.is_empty() {
                entries.push(WorkspaceEntry {
                    path: "scripts".into(),
                    name: "scripts".into(),
                    kind: WorkspaceEntryKind::Directory,
                });
            }
            entries.extend(FILES.iter().filter_map(|(path, _, _)| {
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
        Box::pin(async {
            Ok(WorkspaceFiles {
                paths: FILES.iter().map(|(path, _, _)| (*path).into()).collect(),
                incomplete: false,
            })
        })
    }

    fn read_document(&self, _: PathBuf, path: String) -> WorkspaceFuture<WorkspaceDocument> {
        Box::pin(async move {
            let (_, language, content) = FILES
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
    cx.update_window(handle.into(), |_, window, cx| {
        view.update(cx, |main, cx| {
            let ports = Arc::new(TestPorts::default());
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
            let catalog = ProjectCatalog::new(ports.clone(), Arc::new(PreviewProjectFiles))
                .with_landmarks(ports.clone());
            let workbench = cx.new(|cx| AgentWorkbench::new(catalog.clone(), ports, window, cx));
            main.projects = Some(catalog);
            main.tab.workbench = Some(workbench.clone());
            main.tab_subscriptions = MainView::subscribe_to_tab(&main.tab, window, cx);
            let project = Project {
                name: "Magenta".into(),
                root: PathBuf::from(ROOT),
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
