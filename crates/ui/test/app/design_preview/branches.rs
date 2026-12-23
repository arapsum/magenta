//! Native Changes panel and committed branch review previews.

use super::*;
use crate::components::agent_workbench::{AgentWorkbench, WorkbenchSection};
use magenta_core::{
    RepositoryBranchChanges, RepositoryBranchComparison, RepositoryBranchDiff,
    RepositoryBranchFile, RepositoryChange, RepositoryChangeKind, RepositoryError,
    RepositoryErrorKind,
};
use std::path::Path;

struct BranchPreviewRepository;

impl RepositoryAccess for BranchPreviewRepository {
    fn status(&self, _: PathBuf) -> RepositoryFuture<RepositoryStatus> {
        Box::pin(async {
            Ok(RepositoryStatus {
                branch: Some("feature/editor-layout".into()),
                detached: false,
                unborn: false,
                changes: vec![
                    RepositoryChange {
                        path: "crates/ui/src/editor.rs".into(),
                        original_path: None,
                        staged: Some(RepositoryChangeKind::Modified),
                        unstaged: None,
                    },
                    RepositoryChange {
                        path: "README.md".into(),
                        original_path: None,
                        staged: None,
                        unstaged: Some(RepositoryChangeKind::Modified),
                    },
                    RepositoryChange {
                        path: "docs/editor-notes.md".into(),
                        original_path: None,
                        staged: None,
                        unstaged: Some(RepositoryChangeKind::Untracked),
                    },
                ],
            })
        })
    }

    fn diff(
        &self,
        _: PathBuf,
        _: String,
        _: RepositoryDiffArea,
    ) -> RepositoryFuture<RepositoryDiff> {
        read_only()
    }

    fn stage(&self, _: PathBuf, _: Vec<String>) -> RepositoryFuture<()> {
        read_only()
    }

    fn unstage(&self, _: PathBuf, _: Vec<String>) -> RepositoryFuture<()> {
        read_only()
    }

    fn commit(&self, _: PathBuf, _: String) -> RepositoryFuture<RepositoryCommit> {
        read_only()
    }

    fn local_branches(&self, _: PathBuf) -> RepositoryFuture<Vec<String>> {
        Box::pin(async {
            Ok(vec![
                "feature/editor-layout".into(),
                "main".into(),
                "release/next".into(),
            ])
        })
    }

    fn branch_changes(
        &self,
        _: PathBuf,
        base: String,
    ) -> RepositoryFuture<RepositoryBranchChanges> {
        Box::pin(async move {
            Ok(RepositoryBranchChanges {
                comparison: RepositoryBranchComparison {
                    base,
                    base_oid: "a02168ed18f17e82cdd91bd7fd369a640be0a0e8".into(),
                    merge_base_oid: "5ec41a2785153d979f19ad5c4220f468126f65a9".into(),
                    head_oid: "a51e0d9c8e65c860e1372177de8a5c1ae9949aff".into(),
                },
                files: [
                    (
                        "crates/ui/src/editor.rs",
                        None,
                        RepositoryChangeKind::Modified,
                    ),
                    ("crates/ui/src/layout.rs", None, RepositoryChangeKind::Added),
                    (
                        "docs/editor-layout.md",
                        Some("docs/workbench.md"),
                        RepositoryChangeKind::Renamed,
                    ),
                    (
                        "tests/layout_legacy.rs",
                        None,
                        RepositoryChangeKind::Deleted,
                    ),
                ]
                .into_iter()
                .map(|(path, original, kind)| RepositoryBranchFile {
                    path: path.into(),
                    original_path: original.map(PathBuf::from),
                    kind,
                })
                .collect(),
            })
        })
    }

    fn branch_diff(
        &self,
        _: PathBuf,
        _: RepositoryBranchComparison,
        _: RepositoryBranchFile,
    ) -> RepositoryFuture<RepositoryBranchDiff> {
        Box::pin(async {
            Ok(RepositoryBranchDiff::Text(
                "diff --git a/crates/ui/src/editor.rs b/crates/ui/src/editor.rs\nindex 906035c..a3a91de 100644\n--- a/crates/ui/src/editor.rs\n+++ b/crates/ui/src/editor.rs\n@@ -38,6 +38,8 @@ fn render_editor(view: EditorView, cx: &App) -> impl IntoElement {\n     let pane = div()\n         .size_full()\n-        .p(px(12.))\n-        .child(view);\n+        .min_w_0()\n+        .min_h_0()\n+        .p(px(14.))\n+        .child(view);\n     pane.into_any_element()\n }\n".into(),
            ))
        })
    }
}

fn read_only<T>() -> RepositoryFuture<T> {
    Box::pin(async {
        Err(RepositoryError::new(
            RepositoryErrorKind::Unsupported,
            std::io::Error::other("Read-only preview fixture"),
        ))
    })
}

#[test]
#[ignore = "Renders native Git review and filters with a GPU renderer"]
fn export_branch_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1440., 900.)),
        (AppearanceMode::Light, "light", (1440., 900.)),
        (AppearanceMode::Dark, "compact", (360., 580.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        populate_conversation(&mut cx, &view);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                let ports = Arc::new(TestPorts::default());
                let catalog = ProjectCatalog::new(ports.clone(), ports);
                let workbench = cx.new(|cx| {
                    AgentWorkbench::new(
                        catalog.clone(),
                        Arc::new(BranchPreviewRepository),
                        window,
                        cx,
                    )
                });
                main.tab_subscriptions
                    .push(MainView::subscribe_to_workbench(&workbench, window, cx));
                main.projects = Some(catalog);
                main.tab.workbench = Some(workbench.clone());
                let project = Project {
                    name: "Magenta".into(),
                    root: "/workspace/magenta".into(),
                    added_at: Timestamp(1),
                    last_opened_at: Timestamp(1),
                };
                main.sidebar.update(cx, |sidebar, cx| {
                    sidebar.set_projects(vec![project.clone()], cx);
                });
                main.set_project(Some(project), window, cx);
                main.tab.workbench_open = true;
                workbench.update(cx, |workbench, cx| {
                    workbench.show_section(WorkbenchSection::Changes, window, cx);
                });
            });
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-working-tree-changes"));

        cx.update_window(handle.into(), |_, window, cx| {
            window.click("changes-branch", cx)
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-branch-changes"));

        cx.update_window(handle.into(), |_, window, cx| {
            window.click(Arc::<Path>::from(Path::new("crates/ui/src/editor.rs")), cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-committed-branch-diff"));
    }
}
