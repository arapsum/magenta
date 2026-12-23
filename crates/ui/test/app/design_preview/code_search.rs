use super::*;

fn matches() -> WorkspaceFuture<ProjectSearchResults> {
    let rows = [
        (
            "src/layout.rs",
            41,
            7,
            "pub fn layout(viewport: Bounds) -> Frame {",
        ),
        ("src/layout.rs", 67, 20, "    let frame = layout(viewport);"),
        (
            "src/sidebar.rs",
            18,
            25,
            "    let frame = sidebar.layout(bounds);",
        ),
        (
            "src/workspace.rs",
            93,
            14,
            "    let layout = workspace.layout();",
        ),
    ];
    Box::pin(async move {
        Ok(ProjectSearchResults {
            matches: rows
                .into_iter()
                .map(|(path, line, column, snippet)| {
                    let start = snippet.find("layout").unwrap();
                    ProjectSearchResult {
                        path: path.to_owned(),
                        line,
                        column,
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
                main.set_project(Some(project), window, cx);
                main.open_project_search(Some("layout".into()), window, cx);
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click("finder-code-whole-word", cx);
            window.click("finder-code-include", cx);
            window.input("*.rs", cx);
            window.click("finder-code-exclude", cx);
            window.input("tests/**", cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-project-search"));
    }
}
