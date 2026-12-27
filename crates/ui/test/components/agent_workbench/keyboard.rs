use super::*;

#[gpui_kit::test]
fn tab_and_arrow_keys_reach_and_open_a_workbench_file(cx: &mut TestAppContext) {
    use gpui_kit::{AppContext as _, VisualTestContext, component::Root};

    let projects = Arc::new(TestProjects {
        directory_entries: Mutex::new(
            ["first.txt", "second.txt"]
                .into_iter()
                .map(|name| WorkspaceEntry {
                    path: name.to_owned(),
                    name: name.to_owned(),
                    kind: magenta_core::WorkspaceEntryKind::File,
                })
                .collect(),
        ),
        documents: Mutex::new(vec![Box::pin(async {
            Ok(WorkspaceDocument {
                path: "second.txt".to_owned(),
                content: "Keyboard-selected file".to_owned(),
                language: "text".to_owned(),
            })
        })]),
        ..TestProjects::default()
    });
    cx.update(gpui_kit::init);
    let view = std::rc::Rc::new(std::cell::RefCell::new(None));
    let created = view.clone();
    let window = cx.open_window(size(px(1000.), px(700.)), move |window, cx| {
        let workbench = cx.new(|cx| {
            let mut workbench = AgentWorkbench::new(
                ProjectCatalog::new(projects.clone(), projects),
                Arc::new(TestRepository),
                window,
                cx,
            );
            workbench.set_project(Some(project()), window, cx);
            workbench
        });
        created.replace(Some(workbench.clone()));
        Root::new(workbench, window, cx)
    });
    let workbench = view.borrow_mut().take().unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.update(|window, _| window.activate_window());
    visual.run_until_parked();
    window
        .update(cx, |_, window, cx| window.focus_next(cx))
        .unwrap();
    visual.run_until_parked();
    let reached_tree = (0..16).any(|_| {
        visual.simulate_keystrokes("tab");
        window
            .update(cx, |_, window, cx| {
                workbench.read(cx).files_focus.contains_focused(window, cx)
            })
            .unwrap()
    });
    assert!(reached_tree, "the file tree should be reachable with Tab");
    visual.update(|window, cx| window.draw(cx).clear(cx));
    visual.run_until_parked();
    workbench.read_with(cx, |workbench, app| {
        assert_eq!(
            workbench
                .tree_state
                .read(app)
                .selected_item()
                .map(|entry| entry.id.as_ref()),
            Some("first.txt"),
        );
    });

    visual.simulate_keystrokes("down");
    workbench.read_with(cx, |workbench, app| {
        assert_eq!(
            workbench
                .tree_state
                .read(app)
                .selected_item()
                .map(|entry| entry.id.as_ref()),
            Some("second.txt"),
        );
    });
    visual.simulate_resize(size(px(360.), px(700.)));
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    visual.update(|window, cx| {
        use gpui_kit::Focusable as _;
        assert!(
            workbench.read(cx).tabs[0]
                .editor
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        );
    });
    workbench.read_with(cx, |workbench, app| {
        assert_eq!(workbench.active_path.as_deref(), Some("second.txt"));
        assert_eq!(
            workbench.tabs[0].editor.read(app).value(),
            "Keyboard-selected file"
        );
    });
}

#[gpui_kit::test]
fn consecutive_tab_shortcuts_move_keyboard_focus_to_each_editor(cx: &mut TestAppContext) {
    use gpui_kit::{Focusable as _, VisualTestContext};
    let handle = setup(cx, Arc::new(TestProjects::default()));
    handle
        .update(cx, |bench, w, cx| {
            bench.show_change(change("a.rs", "first"), w, cx);
            bench.show_change(change("b.rs", "second"), w, cx);
            bench.focus_active_file(w, cx);
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(handle.into(), cx);
    visual.run_until_parked();
    for i in [0, 1] {
        visual.simulate_keystrokes("ctrl-tab");
        visual.run_until_parked();
        handle
            .update(cx, |bench, w, cx| {
                let tab = &bench.tabs[i];
                assert_eq!(bench.active_path.as_ref(), Some(&tab.path));
                assert!(tab.editor.read(cx).focus_handle(cx).is_focused(w));
            })
            .unwrap();
    }
}
