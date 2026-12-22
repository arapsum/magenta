use super::reuse_prompt::click;
use super::*;
use gpui_kit::VisualTestContext;
use std::path::PathBuf;

const QUICK: &str = if cfg!(target_os = "macos") {
    "cmd-p"
} else {
    "ctrl-p"
};

fn files() -> WorkspaceFiles {
    WorkspaceFiles {
        paths: vec![
            "test/main.rs".into(),
            "src/main.rs".into(),
            "src/écran.rs".into(),
        ],
        incomplete: false,
    }
}

pub(super) fn setup_files(cx: &mut TestAppContext, ports: &Arc<TestPorts>) -> TestWindow {
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(1500.), px(850.)));
    cx.run_until_parked();
    *ports.file_content.lock() = Some("fn main() {\n    go();\n}\n".into());
    ports
        .project_paths
        .lock()
        .push_back(Box::pin(async { Ok(files()) }));
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let project = main.project_for_history(PathBuf::from("/test-project"), cx);
                main.set_project(Some(project), window, cx);
                main.focus_conversation_input(window, cx);
            });
        })
        .unwrap();
    cx.run_until_parked();
    (window, view)
}

#[gpui_kit::test]
fn quick_open_preserves_drafts_and_reuses_the_exact_file_tab(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Preserve this");
    visual.simulate_keystrokes(QUICK);
    visual.simulate_input("srcm");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-file-0").is_some());
    assert!(visual.debug_bounds("finder-file-1").is_none());
    assert!(ports.opened_files.lock().is_empty());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("agent-workbench").is_some());
    ports
        .project_paths
        .lock()
        .push_back(Box::pin(async { Ok(files()) }));
    visual.simulate_keystrokes(QUICK);
    visual.simulate_input("main.rs");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-file-1").is_some());
    click(&mut visual, "finder-file-0");
    view.read_with(cx, |main, app| {
        assert!(main.tab.workbench_open);
        assert_eq!(
            main.tab.workbench.as_ref().unwrap().read(app).tab_count(),
            1
        );
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Preserve this"
        );
        assert_eq!(main.open_tabs().count(), 1);
        assert!(main.finder_files.is_none());
    });
    assert_eq!(*ports.opened_files.lock(), ["src/main.rs"]);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn quick_open_rejects_a_previous_projects_late_listing(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_files(cx, &ports);
    let (sender, receiver) = futures_channel::oneshot::channel();
    ports.project_paths.lock().clear();
    ports
        .project_paths
        .lock()
        .push_back(Box::pin(async move { Ok(receiver.await.unwrap()) }));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(QUICK);
    visual.simulate_input("main");
    visual.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let project = main.project_for_history(PathBuf::from("/another-project"), cx);
                main.set_project(Some(project), window, cx);
            });
        })
        .unwrap();
    _ = sender.send(files());
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-file-0").is_none());
    visual.simulate_keystrokes("enter escape");
    visual.run_until_parked();
    assert!(ports.opened_files.lock().is_empty());
    assert!(!view.read_with(cx, |main, _| main.tab.workbench_open));
}
