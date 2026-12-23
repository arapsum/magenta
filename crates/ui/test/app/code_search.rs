use std::path::PathBuf;

use gpui_kit::VisualTestContext;

use super::{quick_open::setup_files, reuse_prompt::click, *};
use crate::app::finder::CODE_SEARCH_KEY;

const QUICK_OPEN: &str = if cfg!(target_os = "macos") {
    "cmd-p"
} else {
    "ctrl-p"
};
const SELECT_ALL: &str = if cfg!(target_os = "macos") {
    "cmd-a"
} else {
    "ctrl-a"
};

fn hit(path: &str, line: u32, column: u32, text: &str) -> ProjectSearchResult {
    ProjectSearchResult {
        path: path.to_owned(),
        line,
        column,
        snippet: text.to_owned(),
        highlight: 0..text.len(),
    }
}

fn results(matches: Vec<ProjectSearchResult>) -> ProjectSearchResults {
    ProjectSearchResults {
        matches,
        ..ProjectSearchResults::default()
    }
}

fn queue(ports: &TestPorts, matches: Vec<ProjectSearchResult>) {
    ports
        .code_results
        .lock()
        .push_back(Box::pin(async move { Ok(results(matches)) }));
}

#[gpui_kit::test]
fn compact_project_search_opens_from_files_and_applies_each_refinement(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_with_projects_at(cx, ports.clone(), size(px(344.), px(456.)));
    cx.run_until_parked();
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let project = main.project_for_history(PathBuf::from("/test-project"), cx);
                main.set_project(Some(project), window, cx);
            });
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_keystrokes(QUICK_OPEN);
    visual.run_until_parked();
    click(&mut visual, "finder-search-in-project");
    assert!(visual.debug_bounds("finder-code-query").is_some());
    visual.simulate_input("layout");
    visual.run_until_parked();
    click(&mut visual, "finder-code-match-case");
    click(&mut visual, "finder-code-whole-word");
    click(&mut visual, "finder-code-include");
    visual.simulate_input("*.rs, *.toml");
    visual.run_until_parked();
    click(&mut visual, "finder-code-exclude");
    visual.simulate_input("test/**");
    visual.run_until_parked();
    assert_eq!(
        ports.code_searches.lock().last(),
        Some(&(
            PathBuf::from("/test-project"),
            ProjectSearchQuery {
                text: "layout".into(),
                include: "*.rs, *.toml".into(),
                exclude: "test/**".into(),
                match_case: true,
                whole_word: true,
            }
        ))
    );
    visual.simulate_keystrokes("escape f1");
    visual.run_until_parked();
    visual.simulate_input("search in project");
    visual.run_until_parked();
    assert!(visual.debug_bounds("palette-CodeSearch").is_some());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-code-query").is_some());
    assert!(ports.opened_files.lock().is_empty());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn project_matches_jump_to_the_exact_character_and_refresh_open_files(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    *ports.file_content.lock() = Some("Heading\né😀 layout\n".into());
    queue(
        &ports,
        vec![
            hit("test/main.rs", 0, 0, "layout"),
            hit("src/main.rs", 1, 3, "layout"),
        ],
    );
    visual.simulate_keystrokes(CODE_SEARCH_KEY);
    visual.simulate_input("layout");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-code-result-1").is_some());
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    view.read_with(cx, |main, app| {
        assert!(!main.finder_open.is_open());
        let bench = main.tab.workbench.as_ref().unwrap().read(app);
        let position = bench.current_position(app);
        assert_eq!((position.line, position.character), (1, 3));
    });

    *ports.file_content.lock() = Some("Heading\nInserted line\né😀 layout\n".into());
    queue(&ports, vec![hit("src/main.rs", 2, 3, "layout")]);
    visual.simulate_keystrokes(CODE_SEARCH_KEY);
    visual.simulate_input("layout");
    visual.run_until_parked();
    click(&mut visual, "finder-code-result-0");
    view.read_with(cx, |main, app| {
        let bench = main.tab.workbench.as_ref().unwrap().read(app);
        let position = bench.current_position(app);
        assert_eq!(bench.tab_count(), 1);
        assert_eq!((position.line, position.character), (2, 3));
    });
    assert_eq!(*ports.opened_files.lock(), ["src/main.rs", "src/main.rs"]);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn editor_selection_seeds_search_from_shortcut_and_workspace_action(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let text = "fn main() {\n    go();\n}\n";
    visual.simulate_keystrokes(QUICK_OPEN);
    visual.simulate_input("src/main.rs");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_keystrokes(CODE_SEARCH_KEY);
    visual.run_until_parked();
    assert_eq!(ports.code_searches.lock().last().unwrap().1.text, text);
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    click(&mut visual, "workbench-project-search");
    let searches = ports.code_searches.lock();
    assert_eq!(searches.len(), 2);
    assert_eq!(searches[1].1.text, text);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn project_search_discards_previous_queries_and_project_results(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    let (sender, receiver) = futures_channel::oneshot::channel();
    ports
        .code_results
        .lock()
        .push_back(Box::pin(async { Ok(receiver.await.unwrap()) }));
    visual.simulate_keystrokes(CODE_SEARCH_KEY);
    visual.simulate_input("old");
    visual.run_until_parked();
    queue(&ports, vec![hit("src/new.rs", 0, 0, "new")]);
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("new");
    visual.run_until_parked();
    _ = sender.send(results(vec![hit("src/old.rs", 0, 0, "old")]));
    visual.run_until_parked();
    assert_eq!(
        view.read_with(cx, |main, cx| main.code_matches(cx)[0].path.clone()),
        "src/new.rs"
    );

    let (sender, receiver) = futures_channel::oneshot::channel();
    ports
        .code_results
        .lock()
        .push_back(Box::pin(async { Ok(receiver.await.unwrap()) }));
    visual.simulate_input("er");
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-code-result-0").is_none());
    window
        .update(cx, |_, window, cx| {
            view.update(cx, |main, cx| {
                let project = main.project_for_history(PathBuf::from("/different-project"), cx);
                main.set_project(Some(project), window, cx);
                let previous = main.project_for_history(PathBuf::from("/test-project"), cx);
                main.set_project(Some(previous), window, cx);
            });
        })
        .unwrap();
    _ = sender.send(results(vec![hit("src/newer.rs", 0, 0, "newer")]));
    visual.run_until_parked();
    assert!(visual.debug_bounds("finder-code-result-0").is_none());
    visual.simulate_keystrokes("enter escape");
    visual.run_until_parked();
    assert!(ports.opened_files.lock().is_empty());
}
