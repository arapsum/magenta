use super::*;
use gpui_kit::component::input::Position;

#[gpui_kit::test]
fn a_delayed_location_never_steals_focus_back(cx: &mut TestAppContext) {
    let projects = Arc::new(TestProjects::default());
    let (sender, receiver) = futures_channel::oneshot::channel();
    projects
        .documents
        .lock()
        .unwrap()
        .push(Box::pin(async move { receiver.await.unwrap() }));
    let window = setup(cx, projects);
    let elsewhere = window
        .update(cx, |workbench, window, cx| {
            workbench.set_project(Some(project()), window, cx);
            assert!(workbench.quick_open(
                &project().root,
                "src/a.rs".into(),
                Some(Position {
                    line: 1,
                    character: 1
                }),
                window,
                cx
            ));
            let elsewhere = cx.focus_handle();
            elsewhere.focus(window, cx);
            elsewhere
        })
        .unwrap();
    cx.run_until_parked();
    sender
        .send(Ok(WorkspaceDocument {
            path: "src/a.rs".into(),
            content: "one\ntwo".into(),
            language: "rust".into(),
        }))
        .unwrap();
    cx.run_until_parked();
    window
        .update(cx, |workbench, window, _| {
            assert!(elsewhere.is_focused(window));
            assert_eq!(workbench.tabs[0].state, TabLoadState::Ready);
            assert!(workbench.tabs[0].pending_position.is_none());
        })
        .unwrap();
}

fn files(paths: &[&str]) -> Arc<TestProjects> {
    let projects = Arc::new(TestProjects::default());
    for path in paths {
        let path = (*path).to_owned();
        projects
            .documents
            .lock()
            .unwrap()
            .push(Box::pin(async move {
                Ok(WorkspaceDocument {
                    path,
                    content: "début\nsecond\nthird\nfourth\n".into(),
                    language: "text".into(),
                })
            }));
    }
    projects
}

fn jump(
    handle: gpui_kit::WindowHandle<AgentWorkbench>,
    cx: &mut TestAppContext,
    path: &str,
    line: u32,
) {
    handle
        .update(cx, |workbench, window, cx| {
            workbench.set_project(Some(project()), window, cx);
            assert!(workbench.quick_open(
                &project().root,
                path.into(),
                Some(Position { line, character: 2 }),
                window,
                cx,
            ));
        })
        .unwrap();
    cx.run_until_parked();
}

fn check(
    handle: gpui_kit::WindowHandle<AgentWorkbench>,
    cx: &mut TestAppContext,
    path: &str,
    line: u32,
) {
    handle
        .update(cx, |workbench, _, cx| {
            assert_eq!(
                workbench.file_location(cx),
                Some((path.into(), Position { line, character: 2 }))
            );
        })
        .unwrap();
}

#[gpui_kit::test]
fn editor_back_and_forward_follow_lines_and_reset_on_a_new_path(cx: &mut TestAppContext) {
    let handle = setup(cx, files(&["a.rs", "b.rs", "c.rs"]));
    jump(handle, cx, "a.rs", 0);
    jump(handle, cx, "a.rs", 3);
    jump(handle, cx, "b.rs", 1);
    check(handle, cx, "b.rs", 1);
    let (back, forward) = if cfg!(target_os = "macos") {
        ("cmd-[", "cmd-]")
    } else {
        ("alt-left", "alt-right")
    };
    for (key, path, line) in [(back, "a.rs", 3), (back, "a.rs", 0), (forward, "a.rs", 3)] {
        cx.simulate_keystrokes(handle.into(), key);
        cx.run_until_parked();
        check(handle, cx, path, line);
    }
    jump(handle, cx, "c.rs", 2);
    cx.simulate_keystrokes(handle.into(), forward);
    cx.run_until_parked();
    check(handle, cx, "c.rs", 2);
    handle
        .update(cx, |workbench, window, cx| {
            assert!(workbench.has_locations());
            workbench.set_project(
                Some(Project {
                    root: "/workspace/two".into(),
                    ..project()
                }),
                window,
                cx,
            );
            assert!(!workbench.has_locations());
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_location_reopens_a_closed_file_through_the_browser(cx: &mut TestAppContext) {
    let projects = files(&["a.rs", "b.rs", "a.rs"]);
    let handle = setup(cx, projects.clone());
    jump(handle, cx, "a.rs", 2);
    jump(handle, cx, "b.rs", 1);
    handle
        .update(cx, |workbench, window, cx| {
            workbench.close_tab("a.rs", cx);
            workbench.visit_file(super::super::VisitFile::Back, window, cx);
        })
        .unwrap();
    cx.run_until_parked();
    check(handle, cx, "a.rs", 2);
    assert!(projects.documents.lock().unwrap().is_empty());
}

#[gpui_kit::test]
fn pinning_and_closing_others_preserve_the_active_file_and_reviews(cx: &mut TestAppContext) {
    let handle = setup(cx, files(&["a.rs", "b.rs", "c.rs", "a.rs"]));
    for path in ["a.rs", "b.rs", "c.rs"] {
        jump(handle, cx, path, 1);
    }
    handle
        .update(cx, |workbench, window, cx| {
            workbench.toggle_file_pin("b.rs", cx);
            assert_eq!(workbench.tabs[0].path, "b.rs");
            assert!(workbench.tabs[0].pinned);
            assert_eq!(workbench.active_path.as_deref(), Some("c.rs"));
            workbench.show_change(change("review.rs", "let answer = 42;"), window, cx);
            workbench.activate_tab("c.rs".into(), cx);
            workbench.close_other_files(cx);
            assert_eq!(workbench.active_path.as_deref(), Some("c.rs"));
            assert_eq!(
                workbench
                    .tabs
                    .iter()
                    .map(|tab| tab.path.as_str())
                    .collect::<Vec<_>>(),
                ["b.rs", "c.rs", "review.rs"]
            );
            assert_eq!(workbench.last_closed_file(), Some("a.rs"));
            workbench.reopen_file(window, cx);
        })
        .unwrap();
    cx.run_until_parked();
    check(handle, cx, "a.rs", 1);
    handle
        .update(cx, |workbench, _, cx| {
            workbench.toggle_file_pin("b.rs", cx);
            workbench.close_other_files(cx);
            assert!(workbench.tab_index("b.rs").is_none());
            assert!(workbench.tab_index("review.rs").is_some());
        })
        .unwrap();
}

#[gpui_kit::test]
fn a_compact_tab_strip_reveals_the_active_file_after_pinning(cx: &mut TestAppContext) {
    let paths = [
        "first-source-file.rs",
        "second-source-file.rs",
        "third-source-file.rs",
        "fourth-source-file.rs",
        "fifth-source-file.rs",
    ];
    let handle = setup_with_size(cx, files(&paths), size(px(360.), px(580.)));
    for path in paths {
        jump(handle, cx, path, 0);
    }
    let last = paths.len() - 1;
    for index in [last, 0] {
        handle
            .update(cx, |workbench, _, _| {
                let scroll = &workbench.tab_scroll;
                let tab = scroll.bounds_for_item(index).unwrap();
                let offset = scroll.offset().x;
                assert_eq!(workbench.active_path.as_deref(), Some(paths[last]));
                if index == last {
                    assert!(tab.right() > scroll.bounds().right());
                    assert!(offset < px(0.));
                }
                assert!(tab.left() + offset >= scroll.bounds().left() - px(1.));
                assert!(tab.right() + offset <= scroll.bounds().right() + px(1.));
            })
            .unwrap();
        if index == last {
            handle
                .update(cx, |workbench, _, cx| {
                    workbench.toggle_file_pin(paths[last], cx);
                })
                .unwrap();
            cx.run_until_parked();
        }
    }
}
