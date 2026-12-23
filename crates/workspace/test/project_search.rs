use std::fs;

use magenta_core::ProjectSearchFilter;

use super::*;

fn run(root: &Path, query: &ProjectSearchQuery) -> ProjectSearchResults {
    search(root, query, &ProjectSearchCancellation::default()).unwrap()
}

fn query(text: &str) -> ProjectSearchQuery {
    ProjectSearchQuery {
        text: text.to_owned(),
        ..ProjectSearchQuery::default()
    }
}

fn write(root: &Path, path: &str, value: impl AsRef<[u8]>) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, value).unwrap();
}

#[test]
fn literal_matches_keep_each_unicode_location_and_preview() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    write(
        &root,
        "src/view.rs",
        "é😀 Search() search()\nthen SEARCH()\n",
    );
    let mut query = query("Search()");
    let results = run(&root, &query);
    assert!(!results.incomplete);
    assert_eq!(
        results
            .matches
            .iter()
            .map(|hit| (hit.line, hit.column, &hit.snippet[hit.highlight.clone()]))
            .collect::<Vec<_>>(),
        [(0, 3, "Search()"), (0, 12, "search()"), (1, 5, "SEARCH()")]
    );
    query.match_case = true;
    let hits = run(&root, &query).matches;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "src/view.rs");

    let long_line = format!("{}Search(){}", "😀".repeat(600), "é".repeat(600));
    write(&root, "src/view.rs", long_line);
    let hits = run(&root, &query).matches;
    assert_eq!(hits[0].column, 600);
    assert_eq!(&hits[0].snippet[hits[0].highlight.clone()], "Search()");
    assert!(hits[0].snippet.starts_with('…'));
    assert!(hits[0].snippet.ends_with('…'));
}

#[test]
fn whole_word_uses_identifier_boundaries_and_unicode_case() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    write(&root, "labels.txt", "CAFÉ café_suffix précafé café-cafÉ");
    let mut query = query("café");
    query.whole_word = true;
    let hits = run(&root, &query).matches;
    assert_eq!(
        hits.iter()
            .map(|hit| &hit.snippet[hit.highlight.clone()])
            .collect::<Vec<_>>(),
        ["CAFÉ", "café", "cafÉ"]
    );
}

#[test]
fn multiline_selection_matches_both_line_endings() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    write(&root, "a.rs", "// start\n  fn draw() {\n    frame();\n}\n");
    write(
        &root,
        "b.rs",
        "// start\r\n  fn draw() {\r\n    frame();\r\n}\r\n",
    );
    let query = query("fn draw() {\n    frame();\n}");
    let hits = run(&root, &query).matches;
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|hit| (hit.line, hit.column) == (1, 2)));
    assert!(
        hits.iter()
            .all(|hit| &hit.snippet[hit.highlight.clone()] == "fn draw() {")
    );
}

#[test]
fn filters_cannot_include_protected_hidden_ignored_or_binary_files() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    write(
        &root,
        ".gitignore",
        "ignored/\n!.secret.rs\n!src/.hidden/\n",
    );
    for path in [
        "config.toml",
        "src/deep/draw.rs",
        "src/index.md",
        "src/notes.txt",
        "src/tests/view.rs",
        "src/deep/draft.rs",
        "src/PRIVATE.PEM",
        "src/keys.p12/data.rs",
        "src/.hidden/data.rs",
        "ignored/data.rs",
        ".secret.rs",
        "target/data.rs",
    ] {
        write(&root, path, "needle");
    }
    write(&root, "src/binary.rs", b"needle\0");
    write(&root, "src/invalid.rs", b"needle\xFF");
    let mut query = query("needle");
    assert_eq!(run(&root, &query).matches.len(), 6);
    query.include = "src/**/*.{rs,md}, *.toml".into();
    query.exclude = "src/tests/, **/draft*.rs".into();
    let results = run(&root, &query);
    assert!(!results.incomplete);
    assert_eq!(
        results
            .matches
            .iter()
            .map(|hit| hit.path.as_str())
            .collect::<Vec<_>>(),
        ["config.toml", "src/deep/draw.rs", "src/index.md"]
    );
    query.include = "[".into();
    assert_eq!(
        run(&root, &query).invalid_filter,
        Some(ProjectSearchFilter::Include)
    );
    query.include.clear();
    query.exclude = "{".into();
    assert_eq!(
        run(&root, &query).invalid_filter,
        Some(ProjectSearchFilter::Exclude)
    );
}

#[cfg(unix)]
#[test]
fn search_does_not_follow_symlinks_in_or_outside_the_project() {
    use std::os::unix::fs::symlink;

    let directory = tempfile::tempdir().unwrap();
    let base = directory.path().canonicalize().unwrap();
    let root = base.join("project");
    write(&base, "outside/source.txt", "needle");
    write(&root, "folder/source.txt", "needle");
    symlink(base.join("outside"), root.join("outside-alias")).unwrap();
    symlink(root.join("folder"), root.join("inside-alias")).unwrap();
    symlink(base.join("outside/source.txt"), root.join("file-alias.txt")).unwrap();
    let hits = run(&root, &query("needle")).matches;
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].path, "folder/source.txt");
    let mut remaining = SCAN_BUDGET;
    assert!(read_file(&root, "inside-alias/source.txt", &mut remaining).is_err());
    assert!(read_file(&root, "file-alias.txt", &mut remaining).is_err());
}

#[test]
fn scan_and_result_limits_report_incomplete_work() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path().canonicalize().unwrap();
    let query = query("needle");
    write(
        &root,
        "hits.txt",
        "needle\n".repeat(path::MAX_SEARCH_RESULTS),
    );
    assert!(!run(&root, &query).incomplete);
    write(
        &root,
        "hits.txt",
        "needle\n".repeat(path::MAX_SEARCH_RESULTS + 1),
    );
    let results = run(&root, &query);
    assert_eq!(results.matches.len(), path::MAX_SEARCH_RESULTS);
    assert!(results.incomplete);

    write(&root, "hits.txt", "needle");
    fs::File::create(root.join("large.txt"))
        .unwrap()
        .set_len(path::MAX_FILE_BYTES + 1)
        .unwrap();
    let results = run(&root, &query);
    assert!(results.incomplete);
    assert_eq!(results.matches.len(), 1);
    let mut remaining = 2;
    assert!(matches!(
        read_file(&root, "hits.txt", &mut remaining).unwrap(),
        SearchFile::BudgetExhausted
    ));
    assert_eq!(remaining, 2);
    let cancellation = ProjectSearchCancellation::default();
    cancellation.cancel();
    assert_eq!(
        search(&root, &query, &cancellation).unwrap_err().kind(),
        io::ErrorKind::Interrupted
    );
}
