use super::reuse_prompt::{click, load_page, stored_message};
use super::*;
use gpui_kit::VisualTestContext;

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
    #[cfg(target_os = "macos")]
    let (open, select_all) = ("cmd-shift-n", "cmd-a");
    #[cfg(not(target_os = "macos"))]
    let (open, select_all) = ("ctrl-shift-n", "ctrl-a");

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
    click(&mut visual, "create-note-21");
    click(&mut visual, "note-choose-block");
    click(&mut visual, "note-block-0");
    click(&mut visual, "note-save");
    assert_eq!(ports.notes.lock()[0].revisions[0].markdown, fence);

    click(&mut visual, "note-body");
    visual.simulate_keystrokes(select_all);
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

    visual.simulate_keystrokes(open);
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
