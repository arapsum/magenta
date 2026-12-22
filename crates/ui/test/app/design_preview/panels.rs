//! Isolated data for inspecting library, notes, and review states.
use super::*;

pub(super) fn populate(ports: &TestPorts) {
    for (name, body) in [
        (
            "Release notes",
            "Summarize {{changes}} for {{audience}}. Lead with the most useful change for {{audience}}.",
        ),
        (
            "Review a patch",
            "Read the diff and identify behavior changes and missing tests.",
        ),
        (
            "Explain a concept",
            "Explain {{topic}} using an everyday example, then ask a follow-up question.",
        ),
        (
            "Make a checklist",
            "Turn these notes into a checklist. Keep owners and deadlines where known.",
        ),
    ] {
        ports.prompts.lock().push(PromptTemplate {
            name: name.into(),
            body: body.into(),
        });
    }
    for (index, (title, body)) in [
        (
            "Keyboard navigation",
            "Keep the current tab focused after closing a search.",
        ),
        (
            "Follow-up questions",
            "Which shortcuts should stay visible in split view?",
        ),
        (
            "Release checklist",
            "Check both themes on a small laptop and a wide display.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let mut revisions = Vec::new();
        if index == 2 {
            revisions.push(NoteRevision {
                title: title.into(),
                markdown: "Check the start screen.".into(),
            });
        }
        revisions.push(NoteRevision {
            title: title.into(),
            markdown: body.into(),
        });
        ports.notes.lock().push(WorkingNote {
            id: index as u64 + 1,
            source: NoteSource {
                conversation_id: ConversationId(1),
                message_id: MessageId(2),
                message_sequence: MessageSequence(2),
            },
            revisions,
        });
    }
}

fn review_items(main: &mut MainView) {
    for id in [1, 2] {
        let thread = page(id);
        let reply = reuse_prompt::stored_message(&thread, id, MessageRole::Assistant, "A reply");
        main.response_runs
            .insert_terminal(reply.message, thread.conversation);
    }
    let active = main.response_runs.runs.get_mut(&MessageId(2)).unwrap();
    active.streaming = true;
    active.save_state = crate::app::runs::RunSaveState::Pending;
}

#[test]
#[ignore = "Exports local lists and dialogs with a native GPU renderer"]
fn export_panel_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1180., 800.)),
        (AppearanceMode::Light, "light", (1180., 800.)),
        (AppearanceMode::Dark, "compact", (380., 600.)),
    ] {
        for panel in ["prompts", "notes", "inbox", "empty-inbox"] {
            if panel == "empty-inbox" && name != "dark" {
                continue;
            }
            let (mut cx, handle, view) = preview(appearance.clone(), viewport, false);
            cx.update_window(handle.into(), |_, window, cx| {
                view.update(cx, |main, cx| match panel {
                    "notes" => main.open_notes(None, window, cx),
                    "empty-inbox" => main.open_review_inbox(window, cx),
                    "inbox" => {
                        review_items(main);
                        main.open_review_inbox(window, cx);
                    }
                    _ => main.open_prompt_library(None, window, cx),
                });
            })
            .unwrap();
            save(&mut cx, handle, &format!("{name}-{panel}"));
        }
    }
}
