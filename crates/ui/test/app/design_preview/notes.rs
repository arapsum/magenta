//! Native previews of the working notes editor, revision diff, and draft quote.
use super::*;
use gpui_kit::{App, Window};

const EARLIER: &str = "### Before release\n\n- Check navigation at wide sizes.\n- Run the keyboard walkthrough manually.\n\n### Package checks\n\n- Build the desktop package.\n- Capture one screenshot.\n";
const CURRENT: &str = "### Before release\n\n- Check navigation at laptop and wide sizes.\n- Run the keyboard walkthrough in both themes.\n- Confirm the active draft survives a tab switch.\n\n### Package checks\n\n- Build the desktop package.\n- Capture screenshots in both themes.\n";
const UNSAVED: &str = "Use this checklist before cutting a **desktop release**.\n\n### Ready for review\n\n- Check navigation at laptop and wide sizes.\n- Verify **Edit** and **Preview** keep the same draft.\n\n> Keep the existing chat draft in place.\n\n```sh\ncargo test -p magenta-ui\n```\n";

#[test]
#[ignore = "Exports working note previews with a native GPU renderer"]
fn export_note_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "dark", (1180., 800.)),
        (AppearanceMode::Light, "light", (1180., 800.)),
        (AppearanceMode::Dark, "compact", (420., 680.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        populate_conversation(&mut cx, &view);
        let id = cx
            .update_window(handle.into(), |_, window, cx| {
                view.update(cx, |main, cx| {
                    main.tab.composer.update(cx, |composer, cx| {
                        composer.insert_prompt("Which checks should we automate?", window, cx);
                    });
                    let id = seed_note(main);
                    main.open_notes(None, window, cx);
                    id
                })
            })
            .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            window.click(("open-note", id), cx);
            window.render_frame(cx);
            replace_markdown(window, cx);
            window.render_frame(cx);
            window.click("note-preview-mode", cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-note-markdown-preview"));

        cx.update_window(handle.into(), |_, window, cx| {
            window.click("notes-back", cx);
            window.render_frame(cx);
            window.click(("open-note", id), cx);
            window.render_frame(cx);
            window.click("note-compare", cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-note-revision-diff"));

        cx.update_window(handle.into(), |_, window, cx| {
            window.click("notes-back", cx);
            window.render_frame(cx);
            window.click("notes-back", cx);
            window.render_frame(cx);
            window.click(("quote-note", id), cx);
        })
        .unwrap();
        save(&mut cx, handle, &format!("{name}-note-draft-quote"));
    }
}

fn seed_note(main: &MainView) -> u64 {
    let note = main
        .note_store
        .create(
            NoteSource {
                conversation_id: ConversationId(1),
                message_id: MessageId(2),
                message_sequence: MessageSequence(2),
            },
            NoteRevision {
                title: "Release checklist draft".into(),
                markdown: EARLIER.into(),
            },
        )
        .unwrap();
    main.note_store
        .revise(
            note.id,
            1,
            NoteRevision {
                title: "Desktop release checklist".into(),
                markdown: CURRENT.into(),
            },
        )
        .unwrap();
    note.id
}

fn replace_markdown(window: &mut Window, cx: &mut App) {
    let os = cx.platform_info().os;
    let select_all = if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    };
    let select = gpui_kit::Keystroke::parse_with_os(select_all, os).unwrap();
    assert!(window.dispatch_keystroke(select, cx));
    let mut input = gpui_kit::Keystroke::parse_with_os("u", os).unwrap();
    input.key_char = Some(UNSAVED.into());
    assert!(window.dispatch_keystroke(input, cx));
}
