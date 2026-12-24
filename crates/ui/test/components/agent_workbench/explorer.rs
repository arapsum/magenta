use super::*;
use gpui_kit::VisualTestContext;
use magenta_core::WorkspaceEntryKind;

fn entry(path: &str, kind: WorkspaceEntryKind) -> WorkspaceEntry {
    WorkspaceEntry {
        path: path.into(),
        name: path.split('/').next_back().unwrap().into(),
        kind,
    }
}

fn click(visual: &mut VisualTestContext, id: &'static str) {
    let bounds = visual
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("Missing {id}"));
    visual.simulate_click(bounds.center(), gpui_kit::Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn nested_file_reveal_survives_collapse_and_refresh_without_reopening(cx: &mut TestAppContext) {
    use WorkspaceEntryKind::{Directory, File};
    const PATH: &str = "src/api/app.js";
    let projects = Arc::new(TestProjects {
        directory_entries: Mutex::new(vec![
            entry("src", Directory),
            entry("src/api", Directory),
            entry(PATH, File),
        ]),
        documents: Mutex::new(vec![Box::pin(async {
            Ok(WorkspaceDocument {
                path: PATH.into(),
                content: "export default app;".into(),
                language: "javascript".into(),
            })
        })]),
        ..TestProjects::default()
    });
    let handle = setup(cx, projects.clone());
    handle
        .update(cx, |workbench, window, cx| {
            workbench.set_project(Some(project()), window, cx);
            assert!(workbench.quick_open(&project().root, PATH.into(), None, window, cx));
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();
    let check = |cx: &mut TestAppContext, name: &str| {
        handle
            .update(cx, |workbench, _, cx| {
                let selected = workbench.tree_state.read(cx).selected_item().unwrap();
                assert_eq!(selected.id.as_ref(), name);
                assert_eq!(workbench.active_path.as_deref(), Some(PATH));
                assert_eq!(workbench.tabs.len(), 1);
                assert_eq!(workbench.tabs[0].state, TabLoadState::Ready);
                workbench.tabs[0].editor.entity_id()
            })
            .unwrap()
    };
    let editor = check(cx, PATH);
    click(&mut visual, "workbench-collapse");
    assert_eq!(check(cx, "src"), editor);
    click(&mut visual, "workbench-reveal");
    assert_eq!(check(cx, PATH), editor);
    click(&mut visual, "toggle-workbench-explorer");
    click(&mut visual, "workbench-path-src/api");
    assert_eq!(check(cx, "src/api"), editor);
    click(&mut visual, "workbench-path-src/api/app.js");
    assert_eq!(check(cx, PATH), editor);
    projects
        .directory_entries
        .lock()
        .unwrap()
        .push(entry("README.md", File));
    click(&mut visual, "workbench-refresh");
    assert_eq!(check(cx, PATH), editor);
    handle
        .update(cx, |workbench, _, cx| {
            assert!(
                workbench
                    .tree_state
                    .read(cx)
                    .index_of(&"README.md".into())
                    .is_some()
            );
        })
        .unwrap();
}

#[gpui_kit::test]
fn empty_directory_remains_a_folder_and_has_a_disabled_hint(cx: &mut TestAppContext) {
    let projects = Arc::new(TestProjects::default());
    let handle = setup(cx, projects.clone());
    handle
        .update(cx, |workbench, window, cx| {
            workbench.set_project(Some(project()), window, cx);
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("workbench-empty-folder").is_some());
    projects
        .directory_entries
        .lock()
        .unwrap()
        .push(entry("src", WorkspaceEntryKind::Directory));
    handle
        .update(cx, |workbench, _, _| {
            workbench.expanded.insert("src".into());
        })
        .unwrap();
    click(&mut visual, "workbench-refresh");
    handle
        .update(cx, |workbench, _, cx| {
            let tree = workbench.tree_state.read(cx);
            assert!(tree.entry(0).unwrap().is_folder());
            let hint = tree.entry(1).unwrap();
            assert!(hint.is_disabled());
            assert_eq!(hint.item().label.as_ref(), "Empty folder");
        })
        .unwrap();
}

#[gpui_kit::test]
fn welcome_actions_use_the_project_root_and_current_repository(cx: &mut TestAppContext) {
    let projects = Arc::new(TestProjects {
        directory_entries: Mutex::new(vec![entry("readme.md", WorkspaceEntryKind::File)]),
        documents: Mutex::new(vec![Box::pin(async {
            Ok(WorkspaceDocument {
                path: "readme.md".into(),
                content: "# Project".into(),
                language: "markdown".into(),
            })
        })]),
        ..TestProjects::default()
    });
    let handle = setup(cx, projects);
    handle
        .update(cx, |workbench, window, cx| {
            workbench.set_project(Some(project()), window, cx);
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("workbench-start-search").is_some());
    click(&mut visual, "workbench-start-changes");
    handle
        .update(cx, |workbench, _, _| {
            assert_eq!(workbench.section, WorkbenchSection::Changes);
        })
        .unwrap();
    click(&mut visual, "workbench-files");
    click(&mut visual, "workbench-start-readme");
    handle
        .update(cx, |workbench, _, _| {
            assert_eq!(workbench.active_path.as_deref(), Some("readme.md"));
        })
        .unwrap();
    click(&mut visual, "workbench-branch");
    handle
        .update(cx, |workbench, _, _| {
            assert_eq!(workbench.section, WorkbenchSection::Changes);
        })
        .unwrap();
}

#[gpui_kit::test]
fn attachment_range_and_per_file_wrap_follow_the_active_editor(cx: &mut TestAppContext) {
    let handle = setup_with_size(
        cx,
        Arc::new(TestProjects::default()),
        size(px(1300.), px(700.)),
    );
    handle
        .update(cx, |workbench, window, cx| {
            workbench.show_change(change("app.js", "first\nsecond\nthird\nfourth"), window, cx);
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();
    assert!(visual.debug_bounds("workbench-editor-status").is_some());
    assert!(visual.debug_bounds("workbench-Attach file").is_some());
    handle
        .update(cx, |workbench, _, cx| {
            workbench.tabs[0]
                .editor
                .update(cx, |editor, cx| editor.set_selected_range(6..19, cx));
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("workbench-Attach L2–3").is_some());
    click(&mut visual, "workbench-wrap");
    handle
        .update(cx, |workbench, window, cx| {
            assert!(workbench.tabs[0].wrapped);
            assert_eq!(workbench.tabs[0].editor.read(cx).selected_range(), 6..19);
            let gutter = workbench.tabs[0].excerpt_gutter.as_ref().unwrap();
            assert_eq!(
                gutter.get_ranges(cx),
                std::iter::once(6..19).collect::<Vec<_>>()
            );
            workbench.show_change(change("index.ts", "export {}"), window, cx);
            assert!(!workbench.tabs[1].wrapped);
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("workbench-Attach file").is_some());
    handle
        .update(cx, |workbench, _, cx| {
            workbench.activate_tab("app.js".to_owned(), cx);
        })
        .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("workbench-Attach L2–3").is_some());
    for width in [360., 940., 1300.] {
        visual.simulate_resize(size(px(width), px(700.)));
        visual.update(gpui_kit::Window::simulate_next_frame);
        visual.run_until_parked();
        if px(width) < super::super::COMPACT_WIDTH {
            // A narrow window shows the explorer or editor one at a time.
            assert!(visual.debug_bounds("workbench-editor-status").is_none());
            click(&mut visual, "toggle-workbench-explorer");
        }
        let lock = visual.debug_bounds("workbench-read-only").unwrap();
        let wrap = visual.debug_bounds("workbench-wrap").unwrap();
        assert!(lock.right() < wrap.left());
        assert!(wrap.right() <= px(width));
    }
    click(&mut visual, "workbench-wrap");
    handle
        .update(cx, |workbench, _, cx| {
            let tab = &workbench.tabs[0];
            assert!(!tab.wrapped);
            let gutter = tab.excerpt_gutter.as_ref().unwrap();
            assert_eq!(gutter.get_ranges(cx).first(), Some(&(6..19)));
            tab.editor
                .update(cx, |editor, cx| editor.set_selected_range(19..19, cx));
        })
        .unwrap();
    visual.run_until_parked();
    handle
        .update(cx, |workbench, _, cx| {
            let gutter = workbench.tabs[0].excerpt_gutter.as_ref().unwrap();
            assert_eq!(gutter.get_ranges(cx), Vec::<std::ops::Range<usize>>::new());
        })
        .unwrap();
}
