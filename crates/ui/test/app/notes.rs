use super::reuse_prompt::{click, load_page, stored_message};
use super::*;
use crate::components::prompt_input::PromptComposer;
use gpui_kit::VisualTestContext;

#[cfg(target_os = "macos")]
const OPEN_NOTES: &str = "cmd-shift-n";
#[cfg(not(target_os = "macos"))]
const OPEN_NOTES: &str = "ctrl-shift-n";
#[cfg(target_os = "macos")]
const SELECT_ALL: &str = "cmd-a";
#[cfg(not(target_os = "macos"))]
const SELECT_ALL: &str = "ctrl-a";
#[cfg(target_os = "macos")]
const OPEN_DRAFT: &str = "cmd-enter";
#[cfg(not(target_os = "macos"))]
const OPEN_DRAFT: &str = "ctrl-enter";

impl NoteStore for TestPorts {
    fn load(&self) -> Result<Vec<WorkingNote>, NoteStoreError> {
        Ok(self.notes.lock().clone())
    }

    fn create(
        &self,
        source: NoteSource,
        revision: NoteRevision,
    ) -> Result<WorkingNote, NoteStoreError> {
        let mut notes = self.notes.lock();
        let note = WorkingNote {
            id: notes.len() as u64 + 1,
            source,
            revisions: vec![revision],
        };
        notes.push(note.clone());
        drop(notes);
        Ok(note)
    }

    fn revise(
        &self,
        id: u64,
        expected: usize,
        revision: NoteRevision,
    ) -> Result<WorkingNote, NoteStoreError> {
        let mut notes = self.notes.lock();
        let note = notes
            .iter_mut()
            .find(|note| note.id == id)
            .ok_or(NoteStoreError::Conflict)?;
        if note.revisions.len() != expected {
            return Err(NoteStoreError::Conflict);
        }
        if note.revisions.last() != Some(&revision) {
            note.revisions.push(revision);
        }
        let saved = note.clone();
        drop(notes);
        Ok(saved)
    }
}

fn queue_answer(ports: &TestPorts, answer: ConversationPage) {
    ports
        .loads
        .lock()
        .push_back(Box::pin(async move { Ok(answer) }));
}

#[gpui_kit::test]
fn notes_promote_a_saved_block_and_restore_without_editing_the_chat(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let mut answer = page(7);
    let fence = "```rust\nfn demo() {}\n```\n";
    let markdown = format!("Test the example.\n\n{fence}");
    answer.page.messages.push(stored_message(
        &answer,
        21,
        MessageRole::Assistant,
        &markdown,
    ));
    let (window, view) = load_page(cx, ports.clone(), answer.clone());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Unsent chat draft");
    queue_answer(&ports, answer.clone());
    click(&mut visual, "reply-actions-21");
    visual.simulate_keystrokes("down enter");
    visual.run_until_parked();
    click(&mut visual, "note-choose-block");
    click(&mut visual, "note-block-0");
    click(&mut visual, "note-save");
    assert_eq!(ports.notes.lock()[0].revisions[0].markdown, fence);

    click(&mut visual, "note-body");
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("Revised Markdown");
    click(&mut visual, "note-save");
    assert_eq!(
        ports.notes.lock()[0].revisions[1].markdown,
        "Revised Markdown"
    );
    click(&mut visual, "note-compare");
    click(&mut visual, "note-restore");
    assert_eq!(ports.notes.lock()[0].revisions[2].markdown, fence);
    click(&mut visual, "notes-back");
    click(&mut visual, "notes-back");

    visual.simulate_keystrokes(OPEN_NOTES);
    visual.run_until_parked();
    click(&mut visual, "open-note-1");
    queue_answer(&ports, answer.clone());
    queue_answer(&ports, answer);
    click(&mut visual, "note-source");
    assert!(visual.debug_bounds("working-notes").is_none());
    assert_eq!(
        *ports.around_loads.lock(),
        [(ConversationId(7), MessageSequence(21)); 3]
    );
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Unsent chat draft"
        );
        assert_eq!(
            main.tab.conversation.read(cx).snapshot().unwrap().messages[0].content,
            markdown
        );
    });
    assert!(ports.saves.lock().is_empty());
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

fn note(id: u64, revisions: &[(&str, &str)]) -> WorkingNote {
    WorkingNote {
        id,
        source: NoteSource {
            conversation_id: ConversationId(7),
            message_id: MessageId(21),
            message_sequence: MessageSequence(21),
        },
        revisions: revisions
            .iter()
            .map(|(title, markdown)| NoteRevision {
                title: (*title).to_owned(),
                markdown: (*markdown).to_owned(),
            })
            .collect(),
    }
}

fn search(visual: &mut VisualTestContext, query: &str) {
    click(visual, "notes-search");
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input(query);
    visual.run_until_parked();
}

#[gpui_kit::test]
fn notes_searches_only_current_revisions_and_reuses_a_match_with_the_keyboard(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    *ports.account.lock() = Some(ProviderAccount {
        provider: ProviderId::new("openai"),
        name: None,
        email: None,
        plan: None,
    });
    ports.models.lock().push(model("gpt-test"));
    let markdown = "/explain\n\n  Keep this current keyword and Markdown.  ";
    let saved = vec![
        note(
            1,
            &[
                ("Retired title", "Retired-only marker"),
                ("Café plan", markdown),
            ],
        ),
        note(2, &[("Another note", "Another current keyword match")]),
        note(
            3,
            &[
                ("Past keyword", "current keyword"),
                ("Elsewhere", "Different Markdown"),
            ],
        ),
    ];
    *ports.notes.lock() = saved.clone();
    let (window, view) = load_page(cx, ports.clone(), page(7));
    let source = view.read_with(cx, |main, _| main.tab.key());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(420.), px(680.)));
    visual.simulate_input("Original unsent chat draft");
    visual.simulate_keystrokes(OPEN_NOTES);
    visual.run_until_parked();

    search(&mut visual, "CAFÉ PLAN");
    let preview = visual.debug_bounds("note-snippet-1-2").unwrap();
    assert!(preview.size.width > px(0.));
    assert!(preview.right() <= visual.debug_bounds("note-open-draft-1").unwrap().left());
    assert!(visual.debug_bounds("open-note-1").is_some());
    assert!(visual.debug_bounds("open-note-2").is_none());
    let button = visual.debug_bounds("note-open-draft-1").unwrap();
    assert!(button.left() >= px(0.) && button.right() <= px(420.));

    search(&mut visual, "retired-only");
    assert!(visual.debug_bounds("notes-empty-results").is_some());
    visual.simulate_keystrokes(OPEN_DRAFT);
    visual.run_until_parked();
    assert!(visual.debug_bounds("working-notes").is_some());

    search(&mut visual, "  CURRENT KEYWORD  ");
    assert!(visual.debug_bounds("open-note-1").is_some());
    assert!(visual.debug_bounds("open-note-2").is_some());
    assert!(visual.debug_bounds("open-note-3").is_none());
    visual.simulate_keystrokes("enter");
    visual.run_until_parked();
    assert!(visual.debug_bounds("note-body").is_some());
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    visual.simulate_keystrokes("down");
    visual.simulate_keystrokes(OPEN_DRAFT);
    visual.run_until_parked();

    assert!(visual.debug_bounds("working-notes").is_none());
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 2);
        assert_ne!(main.tab.key(), source);
        assert!(main.tab.id.is_none());
        let draft = main.tab.composer.read(cx);
        assert_eq!(draft.prompt_text(cx), markdown);
        assert!(draft.workspace_root().is_none());
        assert!(draft.request(cx).unwrap().command_id.is_none());
    });
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("Edited independently");
    view.read_with(cx, |main, cx| {
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "Edited independently"
        );
        assert_eq!(
            main.open_tabs()
                .find(|tab| tab.key() == source)
                .unwrap()
                .composer
                .read(cx)
                .prompt_text(cx),
            "Original unsent chat draft"
        );
    });
    assert_eq!(*ports.notes.lock(), saved);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn opening_a_note_draft_preserves_editor_changes_until_the_revision_is_saved(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    ports
        .notes
        .lock()
        .push(note(1, &[("Implementation", "Saved Markdown")]));
    let (window, view) = load_page(cx, ports.clone(), page(7));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(420.), px(680.)));
    visual.simulate_keystrokes(OPEN_NOTES);
    visual.run_until_parked();
    click(&mut visual, "open-note-1");
    click(&mut visual, "note-body");
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("An unsaved revision");
    click(&mut visual, "note-editor-quote");
    click(&mut visual, "note-editor-open-draft");
    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("note-body").is_some());
    view.read_with(cx, |main, _| assert_eq!(main.open_tabs().count(), 1));
    assert_eq!(ports.notes.lock()[0].revisions.len(), 1);

    click(&mut visual, "note-save");
    click(&mut visual, "note-editor-open-draft");
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 2);
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            "An unsaved revision"
        );
    });
    let notes = ports.notes.lock();
    assert_eq!(notes[0].revisions[0].markdown, "Saved Markdown");
    assert_eq!(notes[0].revisions[1].markdown, "An unsaved revision");
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn notes_preview_preserves_unsaved_title_markdown_and_editor_focus(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let saved = note(1, &[("Implementation", "Saved Markdown")]);
    ports.notes.lock().push(saved.clone());
    let (window, _) = load_page(cx, ports.clone(), page(7));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(420.), px(680.)));
    visual.simulate_keystrokes(OPEN_NOTES);
    visual.run_until_parked();
    click(&mut visual, "open-note-1");
    click(&mut visual, "note-title");
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("Updated implementation");
    click(&mut visual, "note-body");
    visual.simulate_keystrokes(SELECT_ALL);
    let markdown = "### Décisions\n\n- **Keep** the current draft\n- Verify the example";
    visual.simulate_input(markdown);

    click(&mut visual, "note-preview-mode");
    assert!(visual.debug_bounds("note-preview-content").is_some());
    assert!(visual.debug_bounds("note-body").is_none());
    assert_eq!(*ports.notes.lock(), [saved]);

    visual.simulate_keystrokes("escape");
    visual.run_until_parked();
    assert!(visual.debug_bounds("note-preview-content").is_none());
    visual.simulate_input(" before release");
    click(&mut visual, "note-preview-mode");
    click(&mut visual, "note-edit-mode");
    click(&mut visual, "note-save");

    let notes = ports.notes.lock();
    assert_eq!(notes[0].revisions.len(), 2);
    assert_eq!(notes[0].revisions[1].title, "Updated implementation");
    assert_eq!(
        notes[0].revisions[1].markdown,
        format!("{markdown} before release")
    );
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn notes_compare_older_revisions_against_current_and_restore_the_selected_version(
    cx: &mut TestAppContext,
) {
    let ports = Arc::new(TestPorts::default());
    let current = "## Verify\n\n- Check a narrow window\n- Run the smoke test\n";
    let saved = note(
        1,
        &[
            (
                "Draft plan",
                "## Verify\n\n- Check a narrow window\n- Run manually\n",
            ),
            ("Review plan", current),
            ("Release plan", current),
        ],
    );
    ports.notes.lock().push(saved.clone());
    let (window, _) = load_page(cx, ports.clone(), page(7));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(420.), px(680.)));
    visual.simulate_keystrokes(OPEN_NOTES);
    visual.run_until_parked();
    click(&mut visual, "open-note-1");
    click(&mut visual, "note-compare");
    assert!(visual.debug_bounds("note-diff-unchanged").is_some());
    click(&mut visual, "note-older-revision");
    assert!(visual.debug_bounds("note-revision-diff").is_some());
    assert!(visual.debug_bounds("note-diff-unchanged").is_none());
    assert!(visual.debug_bounds("note-diff-unavailable").is_none());
    click(&mut visual, "note-newer-revision");
    assert!(visual.debug_bounds("note-diff-unchanged").is_some());
    click(&mut visual, "note-older-revision");
    click(&mut visual, "note-restore");
    assert!(visual.debug_bounds("note-body").is_some());

    let notes = ports.notes.lock();
    assert_eq!(&notes[0].revisions[..3], &saved.revisions);
    assert_eq!(notes[0].revisions[3], saved.revisions[0]);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn notes_quote_only_the_chosen_saved_markdown_into_the_current_draft(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    let markdown = "## Review\n\n- Keep the **existing** draft\n- Check café formatting";
    let saved = vec![
        note(
            1,
            &[("Review", "Old version of the note"), ("Review", markdown)],
        ),
        note(2, &[("Other", "Different note")]),
    ];
    *ports.notes.lock() = saved.clone();
    let (window, view) = load_page(cx, ports.clone(), page(7));
    let tab = view.read_with(cx, |main, _| main.tab.key());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_resize(size(px(420.), px(680.)));
    let draft = "Make a release checklist.";
    visual.simulate_input(draft);
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_keystrokes(OPEN_NOTES);
    visual.run_until_parked();

    search(&mut visual, "keep the");
    let quote = visual.debug_bounds("quote-note-1").unwrap();
    let draft_button = visual.debug_bounds("note-open-draft-1").unwrap();
    assert!(quote.right() <= draft_button.left());
    assert!(visual.debug_bounds("quote-note-2").is_none());
    click(&mut visual, "quote-note-1");
    assert!(visual.debug_bounds("working-notes").is_none());
    assert!(visual.debug_bounds("draft-quote").is_some());
    view.read_with(cx, |main, cx| {
        assert_eq!(main.open_tabs().count(), 1);
        assert_eq!(main.tab.key(), tab);
        assert_eq!(main.tab.id, Some(ConversationId(7)));
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            format!("{draft}\n\n{}", PromptComposer::quoted_text(markdown))
        );
    });

    click(&mut visual, "quote-edit");
    visual.simulate_keystrokes(SELECT_ALL);
    visual.simulate_input("**One** review step");
    click(&mut visual, "quote-apply");
    view.read_with(cx, |main, cx| {
        assert_eq!(
            main.tab.composer.read(cx).prompt_text(cx),
            format!("{draft}\n\n> **One** review step\n\n")
        );
    });
    click(&mut visual, "quote-remove");
    view.read_with(cx, |main, cx| {
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), draft);
    });
    assert_eq!(*ports.notes.lock(), saved);
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn notes_reject_a_quote_after_the_active_tab_changes(cx: &mut TestAppContext) {
    let ports = Arc::new(TestPorts::default());
    ports.notes.lock().push(note(
        1,
        &[(
            "Review",
            "Keep private workspace details out of the answer.",
        )],
    ));
    let (window, view) = load_page(cx, ports.clone(), page(7));
    let original = view.read_with(cx, |main, _| main.tab.key());
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.simulate_input("Original draft");
    visual.simulate_keystrokes(OPEN_NOTES);
    visual.run_until_parked();

    window
        .update(&mut visual, |_, window, cx| {
            view.update(cx, |main, cx| {
                main.new_tab(false, window, cx);
                main.tab.composer.update(cx, |composer, cx| {
                    composer.insert_prompt("Other draft", window, cx);
                });
            });
        })
        .unwrap();
    visual.run_until_parked();
    click(&mut visual, "quote-note-1");
    assert!(visual.debug_bounds("notes-error").is_some());
    assert!(visual.debug_bounds("working-notes").is_some());
    view.read_with(cx, |main, cx| {
        assert_ne!(main.tab.key(), original);
        assert_eq!(main.tab.composer.read(cx).prompt_text(cx), "Other draft");
        assert_eq!(
            main.open_tabs()
                .find(|tab| tab.key() == original)
                .unwrap()
                .composer
                .read(cx)
                .prompt_text(cx),
            "Original draft"
        );
    });
    assert_eq!(ports.requests.load(Ordering::SeqCst), 0);
}
