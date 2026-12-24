use std::sync::Arc;

use gpui_kit::{
    AppContext as _, Modifiers, MouseButton, Point, TestAppContext, VisualTestContext,
    component::Root, point, px, size,
};
use magenta_application::ProjectCatalog;
use magenta_core::WorkspaceDocument;

use super::{TestProjects, TestRepository, project, setup_with_size};
use crate::components::agent_workbench::{AgentWorkbench, AgentWorkbenchEvent, WorkbenchViewMode};

fn click(visual: &mut VisualTestContext, selector: &'static str) {
    let target = visual.debug_bounds(selector).expect(selector).center();
    visual.simulate_mouse_move(target, None, Modifiers::default());
    visual.simulate_click(target, Modifiers::default());
    visual.run_until_parked();
}

fn source(path: &'static str, content: String) -> Arc<TestProjects> {
    let projects = Arc::new(TestProjects::default());
    projects
        .documents
        .lock()
        .unwrap()
        .push(Box::pin(async move {
            Ok(WorkspaceDocument {
                path: path.to_owned(),
                content,
                language: if std::path::Path::new(path)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
                {
                    "markdown"
                } else {
                    "text"
                }
                .into(),
            })
        }));
    projects
}

fn select(
    visual: &mut VisualTestContext,
    start: Point<gpui_kit::Pixels>,
    end: Point<gpui_kit::Pixels>,
) {
    visual.simulate_mouse_move(start, None, Modifiers::default());
    visual.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    visual.run_until_parked();
    visual.simulate_mouse_move(end, MouseButton::Left, Modifiers::default());
    visual.run_until_parked();
    visual.simulate_mouse_up(end, MouseButton::Left, Modifiers::default());
    visual.run_until_parked();
}

#[gpui_kit::test]
fn markdown_mode_preserves_source_position_and_prepares_passage_feedback(cx: &mut TestAppContext) {
    let path = "docs/plan.md";
    let text = "First passage with enough words to select.\n\nPrivate paragraph.";
    let projects = source(path, text.into());
    cx.update(gpui_kit::init);
    let window = cx.open_window(size(px(620.), px(580.)), move |window, cx| {
        let workbench = cx.new(|cx| {
            AgentWorkbench::new(
                ProjectCatalog::new(projects.clone(), projects),
                Arc::new(TestRepository),
                window,
                cx,
            )
        });
        Root::new(workbench, window, cx)
    });
    let workbench = window
        .update(cx, |root, _, _| {
            root.view().clone().downcast::<AgentWorkbench>().unwrap()
        })
        .unwrap();
    let prompts = Arc::new(std::sync::Mutex::new(Vec::new()));
    let observed = prompts.clone();
    let subscription = window
        .update(cx, |_, window, cx| {
            workbench.update(cx, |workbench, cx| {
                workbench.set_project(Some(project()), window, cx);
                workbench.open_entry(path.into(), window, cx);
                cx.subscribe(&cx.entity(), move |_, _, event: &AgentWorkbenchEvent, _| {
                    if let AgentWorkbenchEvent::PrepareDraft { root, prompt } = event {
                        assert_eq!(*root, project().root);
                        observed.lock().unwrap().push(prompt.clone());
                    }
                })
            })
        })
        .unwrap();
    cx.run_until_parked();
    let source_position = gpui_kit::component::input::Position {
        line: 2,
        character: 4,
    };
    window
        .update(cx, |_, window, cx| {
            workbench.update(cx, |workbench, cx| {
                workbench.tabs[0].editor.update(cx, |editor, cx| {
                    editor.set_cursor_position(source_position, window, cx);
                });
            });
        })
        .unwrap();

    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "toggle-file-preview");
    let preview = visual.debug_bounds("markdown-preview-text").unwrap();
    let start = point(preview.left() + px(15.), preview.top() + px(24.));
    select(&mut visual, start, start + point(px(120.), px(0.)));
    click(&mut visual, "annotate-plan-selection");
    assert!(visual.debug_bounds("plan-annotation-note").is_some());
    visual.simulate_input("Clarify this step.");
    click(&mut visual, "save-plan-annotation");
    assert!(visual.debug_bounds("plan-annotation-list").is_some());
    assert!(prompts.lock().unwrap().is_empty());
    click(&mut visual, "prepare-plan-draft");
    let draft = prompts.lock().unwrap()[0].clone();
    assert!(draft.contains("docs/plan.md"));
    assert!(draft.contains("> First passage"), "{draft}");
    assert!(draft.contains("Clarify this step."));
    assert!(!draft.contains("Private paragraph."));

    click(&mut visual, "toggle-file-preview");
    window
        .update(cx, |_, _, cx| {
            let workbench = workbench.read(cx);
            assert_eq!(workbench.tabs[0].mode, WorkbenchViewMode::File);
            assert_eq!(workbench.current_position(cx), source_position);
            assert_eq!(workbench.tabs[0].editor.read(cx).value().as_ref(), text);
        })
        .unwrap();
    drop(subscription);
}

#[gpui_kit::test]
fn data_preview_pages_both_axes_and_keeps_csv_source_available(cx: &mut TestAppContext) {
    let path = "results.CSV";
    let mut data = String::from("A,B,C,D,E,F,G,H\n");
    for _ in 0..20 {
        data.push_str("id,\"quoted,value\",3,4,5,6,7,8\n");
    }
    let window = setup_with_size(cx, source(path, data.clone()), size(px(620.), px(580.)));
    window
        .update(cx, |workbench, window, cx| {
            workbench.set_project(Some(project()), window, cx);
            workbench.open_entry(path.into(), window, cx);
        })
        .unwrap();
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    click(&mut visual, "toggle-file-preview");
    assert!(visual.debug_bounds("data-preview").is_some());
    click(&mut visual, "data-cell-1-1");
    assert!(visual.debug_bounds("data-cell-detail").is_some());
    click(&mut visual, "table-next-row-page");
    assert!(visual.debug_bounds("data-row-17").is_some());
    assert!(visual.debug_bounds("data-cell-detail").is_none());
    click(&mut visual, "table-next-column-page");
    assert!(visual.debug_bounds("data-cell-17-6").is_some());
    click(&mut visual, "toggle-file-preview");
    window
        .update(cx, |workbench, _, cx| {
            assert_eq!(workbench.tabs[0].editor.read(cx).value().as_ref(), data);
        })
        .unwrap();
    click(&mut visual, "toggle-file-preview");
    assert!(visual.debug_bounds("data-cell-17-6").is_some());
}
