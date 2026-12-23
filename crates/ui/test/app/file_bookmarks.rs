use super::{quick_open::setup_files, reuse_prompt::click, *};
use gpui_kit::VisualTestContext;

const QUICK: &str = if cfg!(target_os = "macos") {
    "cmd-p"
} else {
    "ctrl-p"
};
const CLOSE: &str = if cfg!(target_os = "macos") {
    "cmd-w"
} else {
    "ctrl-w"
};

fn open_line(visual: &mut VisualTestContext) {
    visual.simulate_keystrokes(QUICK);
    visual.simulate_input("src/main.rs:2:3");
    visual.run_until_parked();
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
}

#[gpui_kit::test]
fn file_bookmarks_support_save_rename_jump_and_remove_without_a_chat_request(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let (window, view) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    open_line(&mut visual);
    click(&mut visual, "workbench-file-bookmarks");
    visual.simulate_input("  Startup path  ");
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(
        *ports.file_marks.lock(),
        [ProjectLandmark {
            path: "src/main.rs".into(),
            line: 1,
            column: 2,
            name: "Startup path".into()
        }]
    );
    click(&mut visual, "rename-file-bookmark-0");
    visual.simulate_input("Launch");
    visual.run_until_parked();
    click(&mut visual, "save-file-bookmark");
    assert_eq!(ports.file_marks.lock().len(), 1);
    assert_eq!(ports.file_marks.lock()[0].name, "Launch");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("file-bookmarks").is_none());
    visual.simulate_keystrokes(CLOSE);
    visual.run_until_parked();
    click(&mut visual, "workbench-file-bookmarks");
    assert!(visual.debug_bounds("file-bookmark-name").is_none());
    click(&mut visual, "file-bookmark-0");
    view.read_with(cx, |main, app| {
        let bench = main.tab.workbench.as_ref().unwrap().read(app);
        let position = bench.current_position(app);
        assert_eq!((position.line, position.character), (1, 2));
    });
    assert_eq!(*ports.opened_files.lock(), ["src/main.rs", "src/main.rs"]);
    click(&mut visual, "workbench-file-bookmarks");
    click(&mut visual, "remove-file-bookmark-0");
    assert_eq!(*ports.file_marks.lock(), []);
    assert!(visual.debug_bounds("file-bookmark-0").is_none());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn a_closed_panel_cannot_load_over_a_new_bookmark_list(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let (window, _) = setup_files(cx, &ports);
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    open_line(&mut visual);
    let (send, receive) = futures_channel::oneshot::channel();
    ports
        .file_mark_reads
        .lock()
        .push_back(Box::pin(async move { Ok(receive.await.unwrap()) }));
    click(&mut visual, "workbench-file-bookmarks");
    click(&mut visual, "close-file-bookmarks");
    click(&mut visual, "workbench-file-bookmarks");
    send.send(vec![ProjectLandmark {
        path: "old.rs".into(),
        line: 1,
        column: 0,
        name: "Old".into(),
    }])
    .unwrap();
    visual.run_until_parked();
    assert!(visual.debug_bounds("file-bookmark-0").is_none());
    visual.simulate_input(&"m".repeat(MAX_LANDMARK_NAME_CHARS + 1));
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert_eq!(*ports.file_marks.lock(), []);
}
