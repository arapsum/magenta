use super::*;

fn long_request(
    main: &mut MainView,
    root: &std::path::Path,
    window: &Window,
    cx: &mut Context<'_, MainView>,
) -> MessageId {
    let mut project = crate::app::tests::worktrees::project();
    project.root = root.into();
    main.set_project(Some(project), window, cx);
    main.tab.id = Some(ConversationId(1));
    main.tab.workbench_open = false;
    let id = background(main, root, 1, window, cx);
    pause(main, id, cx);
    let run = main.response_runs.runs.get_mut(&id).unwrap();
    let request = &mut run.pending_approval.as_mut().unwrap().1;
    request.subject = AgentApprovalSubject::Command(WorkspaceCommand {
        program: "echo".into(),
        args: (1..=40).map(|n| format!("review-argument-{n}")).collect(),
        cwd: "examples/keyboard-review/nested/fixtures/last-directory".into(),
        timeout_seconds: 60,
    });
    main.sync_run(id, cx);
    id
}

#[gpui_kit::test]
fn reading_a_long_permission_keeps_the_decision_pending(cx: &mut gpui_kit::TestAppContext) {
    let (window, view) = setup_with_projects_at(
        cx,
        Arc::new(TestPorts::default()),
        size(px(1440.), px(820.)),
    );
    let mut visual = gpui_kit::VisualTestContext::from_window(window.into(), cx);
    let dir = tempfile::tempdir().unwrap();
    let id = visual.update(|w, cx| {
        w.activate_window();
        view.update(cx, |main, cx| long_request(main, dir.path(), w, cx))
    });
    visual.run_until_parked();
    for height in [820., 610., 480.] {
        visual.simulate_resize(size(px(1440.), px(height)));
        visual.run_until_parked();
        let page = visual.debug_bounds("permission-page").unwrap();
        visual.simulate_click(page.center(), gpui_kit::Modifiers::default());
        visual.simulate_keystrokes("home");
        visual.run_until_parked();
        let warning = visual.debug_bounds("permission-warning").unwrap();
        assert!(warning.bottom() > page.bottom());
        visual.simulate_keystrokes("end");
        visual.run_until_parked();
        let last = visual.debug_bounds("permission-warning").unwrap();
        assert!(last.bottom() <= page.bottom(), "{last:?} {page:?}");
        visual.simulate_keystrokes("tab");
        visual.update(|w, _| assert_eq!(w.find("copy-review-reply").focused(), Some(true)));
        visual.simulate_keystrokes("tab");
        visual.run_until_parked();

        visual.update(gpui_kit::test::TestWindowExt::render_frame);
        let scope = visual.debug_bounds("command-scope").unwrap();
        let top = visual.debug_bounds("requested-command").unwrap().top();
        assert!(
            scope.top() >= px(0.) && scope.bottom() <= px(height),
            "{height} {scope:?}"
        );
        visual.simulate_keystrokes("pagedown");
        visual.run_until_parked();
        let next = visual.debug_bounds("requested-command").unwrap();
        assert!(next.top() < top, "{height} {scope:?} {top:?} {next:?}");
        visual.simulate_keystrokes("end");
        visual.run_until_parked();
        let end = visual.debug_bounds("requested-directory").unwrap();
        assert!(end.bottom() <= scope.bottom() + px(1.), "{scope:?} {end:?}");
        visual.simulate_keystrokes("tab");
        visual.run_until_parked();
        visual.update(|w, _| assert_eq!(w.find("deny-command").focused(), Some(true)));
        let deny = visual.debug_bounds("deny-command").unwrap();
        assert!(deny.bottom() <= px(height), "{deny:?} {height}");
        visual.simulate_keystrokes("shift-tab home");
        visual.run_until_parked();
        let restored = visual.debug_bounds("requested-command").unwrap().top();
        let reader = visual.debug_bounds("command-scope").unwrap();
        assert_eq!(
            restored - reader.top(),
            top - scope.top(),
            "{height} {reader:?} {scope:?}"
        );
        visual.simulate_keystrokes("tab tab");
        visual.update(|w, _| assert_eq!(w.find("allow-once").focused(), Some(true)));
        visual.simulate_keystrokes("tab");
        visual.run_until_parked();
        visual.update(gpui_kit::test::TestWindowExt::render_frame);
        let draft = visual.debug_bounds("prompt-input-content").unwrap();
        assert!(
            draft.top() >= px(0.) && draft.bottom() <= px(height),
            "{draft:?} {height}"
        );
        view.read_with(cx, |main, _| {
            let run = &main.response_runs.runs[&id];
            assert_eq!(
                run.pending_approval.as_ref().unwrap().1.request_id,
                "task-test-request"
            );
        });
    }
}

#[test]
#[ignore = "Synthetic long permission with a pending decision and no command execution"]
fn export_long_permission_previews() {
    for (theme, height, name) in [
        (AppearanceMode::Light, 820., "light"),
        (AppearanceMode::Dark, 610., "short"),
        (AppearanceMode::Light, 480., "small"),
    ] {
        let (mut cx, handle, view) = preview(theme, (1440., height), false);
        let dir = tempfile::tempdir().unwrap();
        cx.update_window(handle.into(), |_, w, cx| {
            view.update(cx, |main, cx| long_request(main, dir.path(), w, cx));
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-command-review"));
        if name == "short" {
            cx.update_window(handle.into(), |_, window, cx| {
                for _ in 0..60 {
                    window.press("tab", cx);
                    if window.find("deny-command").focused() == Some(true) {
                        window.press("shift-tab", cx);
                        window.press("end", cx);
                        return;
                    }
                }
                panic!("Deny never received keyboard focus");
            })
            .unwrap();
            save(&mut cx, handle, "short-command-end");
            cx.update_window(handle.into(), |_, window, cx| {
                window.press("tab", cx);
                assert_eq!(window.find("deny-command").focused(), Some(true));
            })
            .unwrap();
            save(&mut cx, handle, "short-command-deny");
            cx.update_window(handle.into(), |_, window, cx| {
                for key in ["shift-tab", "shift-tab", "shift-tab", "end"] {
                    window.press(key, cx);
                }
            })
            .unwrap();
            save(&mut cx, handle, "short-command-page-end");
        }
    }
}
