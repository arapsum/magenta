use super::*;

fn matches() -> WorkspaceFuture<ProjectSearchResults> {
    let rows = [
        (
            "src/layout.rs",
            41,
            "pub fn layout(viewport: Bounds) -> Frame {",
        ),
        ("src/layout.rs", 67, "    let frame = layout(viewport);"),
        (
            "src/sidebar.rs",
            18,
            "    let frame = sidebar.layout(bounds);",
        ),
        (
            "src/workspace.rs",
            93,
            "    let settings = workspace.layout();",
        ),
    ];
    Box::pin(async move {
        Ok(ProjectSearchResults {
            matches: rows
                .into_iter()
                .map(|(path, line, snippet)| {
                    let start = snippet.find("layout").unwrap();
                    ProjectSearchResult {
                        path: path.to_owned(),
                        line,
                        column: u32::try_from(snippet[..start].chars().count()).unwrap(),
                        snippet: snippet.to_owned(),
                        highlight: start..start + "layout".len(),
                    }
                })
                .collect(),
            ..ProjectSearchResults::default()
        })
    })
}

#[test]
#[ignore = "Renders project content search with in-memory files"]
fn export_code_search_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1180., 800.)),
        (AppearanceMode::Light, "light", (1180., 800.)),
        (AppearanceMode::Dark, "compact", (344., 456.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                let ports = Arc::new(TestPorts::default());
                ports
                    .code_results
                    .lock()
                    .extend([matches(), matches(), matches(), matches()]);
                main.projects = Some(ProjectCatalog::new(ports.clone(), ports));
                let project =
                    main.project_for_history(PathBuf::from("/home/alex/projects/magenta"), cx);
                main.sidebar.update(cx, |sidebar, cx| {
                    sidebar.set_projects(vec![project.clone()], cx);
                });
                main.set_project(Some(project), window, cx);
                main.open_project_search(Some("layout".into()), window, cx);
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("finder-code-whole-word", cx);
            window
                .within("finder-code-include")
                .click("input-state", cx);
            window.input("*.rs", cx);
            window
                .within("finder-code-exclude")
                .click("input-state", cx);
            window.input("tests/**", cx);
        })
        .unwrap();
        // Finish the native checkbox animation before capturing its mark.
        cx.advance_clock(std::time::Duration::from_millis(650));
        save(&mut cx, handle, &format!("{name}-project-search"));
    }
}
