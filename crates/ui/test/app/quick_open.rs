use super::reuse_prompt::click;
use super::*;
use crate::components::agent_workbench::WorkbenchSection;
use gpui_kit::VisualTestContext;
use std::path::PathBuf;

const QUICK: &str = if cfg!(target_os = "macos") {
    "cmd-p"
} else {
    "ctrl-p"
};
const QUICK_HINT: &str = if cfg!(target_os = "macos") {
    "kbd:cmd-p"
} else {
    "kbd:ctrl-p"
};
const CLOSE_FILE: &str = if cfg!(target_os = "macos") {
    "cmd-w"
} else {
    "ctrl-w"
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
    setup_files_at(cx, ports, size(px(1500.), px(850.)))
}

fn setup_files_at(
    cx: &mut TestAppContext,
    ports: &Arc<TestPorts>,
    viewport: gpui_kit::Size<gpui_kit::Pixels>,
) -> TestWindow {
    let (window, view) = setup_with_projects_at(cx, ports.clone(), viewport);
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

#[gpui_kit::test]
fn quick_open_goes_to_locations_in_new_and_existing_files(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_files(cx, &ports);
    *ports.file_content.lock() = Some("Welcome\né中文 😀\nEnd".into());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    ports
        .project_paths
        .lock()
        .push_back(Box::pin(async { Ok(files()) }));
    for (query, expected) in [("src/écran.rs:2:4", (1, 3)), ("écr:3", (2, 0))] {
        visual.simulate_keystrokes(QUICK);
        visual.simulate_input(query);
        visual.run_until_parked();
        assert!(visual.debug_bounds("finder-file-0").is_some());
        visual.simulate_keystrokes("enter");
        visual.run_until_parked();
        view.read_with(cx, |main, app| {
            let bench = main.tab.workbench.as_ref().unwrap().read(app);
            assert_eq!(bench.tab_count(), 1);
            let position = bench.current_position(app);
            assert_eq!((position.line, position.character), expected);
        });
        click(&mut visual, "copy-file-location");
        assert_eq!(
            cx.read_from_clipboard().unwrap().text().unwrap(),
            format!("src/écran.rs:{}:{}", expected.0 + 1, expected.1 + 1)
        );
    }
    assert_eq!(*ports.opened_files.lock(), ["src/écran.rs"]);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn a_literal_colon_filename_wins_over_a_location_suffix(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, _) = setup_files(cx, &ports);
    ports.project_paths.lock().clear();
    ports.project_paths.lock().push_back(Box::pin(async {
        let mut files = files();
        files.paths.push("src/main.rs:2".into());
        Ok(files)
    }));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(QUICK);
    visual.simulate_input("src/main.rs:2");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(*ports.opened_files.lock(), ["src/main.rs:2"]);
}

#[gpui_kit::test]
fn reopen_reads_the_latest_file_and_forgets_closed_paths_on_project_change(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(QUICK);
    visual.simulate_input("src/main.rs:2:4");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    visual.simulate_keystrokes(CLOSE_FILE);
    visual.run_until_parked();
    assert!(visual.debug_bounds("recently-closed-file-0").is_some());
    *ports.file_content.lock() = Some("changed\nx".into());
    visual.simulate_keystrokes("f1");
    visual.simulate_input("reopen closed file");
    visual.run_until_parked();
    assert!(visual.debug_bounds("palette-ReopenFile").is_some());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        let bench = main.tab.workbench.as_ref().unwrap().read(app);
        assert_eq!(bench.last_closed_file(), None);
        let position = bench.current_position(app);
        assert_eq!((position.line, position.character), (1, 1));
        assert_eq!(main.open_tabs().count(), 1);
    });
    visual.simulate_keystrokes(CLOSE_FILE);
    visual.run_until_parked();
    assert!(visual.debug_bounds("recently-closed-file-0").is_some());
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let project = main.project_for_history(PathBuf::from("/another-project"), cx);
                main.set_project(Some(project), window, cx);
            });
        })
        .unwrap();
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        let bench = main.tab.workbench.as_ref().unwrap().read(app);
        assert_eq!(bench.last_closed_file(), None);
    });
    assert_eq!(*ports.opened_files.lock(), ["src/main.rs", "src/main.rs"]);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn compact_workbench_opens_and_restores_files_from_its_empty_editor(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_files_at(cx, &ports, size(px(360.), px(580.)));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Keep this draft");
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.tab.workbench_open = true;
                main.tab
                    .workbench
                    .as_ref()
                    .unwrap()
                    .update(cx, |workbench, cx| {
                        workbench.show_section(WorkbenchSection::Files, window, cx);
                    });
                cx.notify();
            });
        })
        .unwrap();
    visual.run_until_parked();

    click(&mut visual, "workbench-header-quick-open");
    assert!(visual.debug_bounds("finder-dialog").is_some());
    visual.simulate_input("src/main.rs:2:4");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-file-0").is_some());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("copy-file-location").is_some());
    visual.simulate_keystrokes(CLOSE_FILE);
    visual.run_until_parked();
    assert!(visual.debug_bounds("workbench-empty-editor").is_some());
    assert!(visual.debug_bounds(QUICK_HINT).is_some());
    assert!(visual.debug_bounds("recently-closed-file-0").is_some());
    assert!(visual.debug_bounds("recently-closed-file-1").is_none());

    ports
        .project_paths
        .lock()
        .push_back(Box::pin(async { Ok(files()) }));
    click(&mut visual, "workbench-quick-open");
    assert!(visual.debug_bounds("finder-dialog").is_some());
    visual.simulate_input("test/main.rs");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-file-0").is_some());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    visual.simulate_keystrokes(CLOSE_FILE);
    visual.run_until_parked();

    click(&mut visual, "recently-closed-file-1");
    visual.run_until_parked();
    assert!(visual.debug_bounds("copy-file-location").is_some());
    view.read_with(cx, |main, app| {
        let bench = main.tab.workbench.as_ref().unwrap().read(app);
        let position = bench.current_position(app);
        assert_eq!((position.line, position.character), (1, 3));
        assert_eq!(bench.last_closed_file(), Some("test/main.rs"));
        assert_eq!(bench.tab_count(), 1);
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep this draft"
        );
    });
    assert_eq!(
        *ports.opened_files.lock(),
        ["src/main.rs", "test/main.rs", "src/main.rs"]
    );
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn expanded_code_restores_the_same_editor_and_chat_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Keep this draft");
    visual.simulate_keystrokes(QUICK);
    visual.simulate_input("src/main.rs:2:4");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    let split = visual.debug_bounds("agent-workbench").unwrap();
    let position = view.read_with(cx, |main, app| {
        main.tab
            .workbench
            .as_ref()
            .unwrap()
            .read(app)
            .current_position(app)
    });
    click(&mut visual, "workbench-expand");
    assert!(visual.debug_bounds("agent-workbench").unwrap().size.width > split.size.width);
    assert!(visual.debug_bounds("prompt-composer-surface").is_none());
    click(&mut visual, "workbench-expand");
    assert!(visual.debug_bounds("prompt-composer-surface").is_some());
    view.read_with(cx, |main, app| {
        let bench = main.tab.workbench.as_ref().unwrap().read(app);
        assert!(!bench.expanded_view());
        assert_eq!(bench.current_position(app), position);
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep this draft"
        );
    });
    assert_eq!(*ports.opened_files.lock(), ["src/main.rs"]);
    click(&mut visual, "workbench-expand");
    click(&mut visual, "attach-workbench-excerpt");
    assert!(visual.debug_bounds("prompt-composer-surface").is_some());
    view.read_with(cx, |main, app| {
        assert!(main.tab.workbench_open);
        assert!(
            !main
                .tab
                .workbench
                .as_ref()
                .unwrap()
                .read(app)
                .expanded_view()
        );
        assert_eq!(
            main.tab.composer.read(app).prompt_text(app),
            "Keep this draft"
        );
    });
}
