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
