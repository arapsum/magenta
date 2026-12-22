use super::*;

#[test]
fn promotion_preserves_the_selected_markdown_fence() {
    let markdown = "Brief\n\n````rust\nlet x = \"```\";\n```\n````\n\n~~~plain\ntext\n~~~\n";
    let blocks = code_blocks(markdown);
    assert_eq!(
        blocks
            .iter()
            .map(|range| &markdown[range.clone()])
            .collect::<Vec<_>>(),
        [
            "````rust\nlet x = \"```\";\n```\n````\n",
            "~~~plain\ntext\n~~~\n"
        ]
    );
    let incomplete = "Intro\n```rust\nfn main() {";
    assert_eq!(
        &incomplete[code_blocks(incomplete)[0].clone()],
        "```rust\nfn main() {"
    );
}

#[test]
fn export_writes_only_the_chosen_markdown_and_preserves_existing_files() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("draft.md");
    let revision = NoteRevision {
        title: "A draft".into(),
        markdown: "## Working text\n".into(),
    };
    save_note_as(&revision, &path).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), revision.markdown);
    let edit = NoteRevision {
        markdown: "Do not replace".into(),
        ..revision
    };
    assert!(matches!(
        save_note_as(&edit, &path),
        Err(ExportError::AlreadyExists)
    ));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "## Working text\n");
}
