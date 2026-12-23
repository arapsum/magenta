use super::*;

const TITLE: &str = "A calmer way to work";
const TURNS: [(MessageRole, &str); 6] = [
    (
        MessageRole::User,
        "I’m collecting early notes for the redesign.",
    ),
    (
        MessageRole::Assistant,
        "I’ll keep the layout questions separate so you can reuse the design decisions.",
    ),
    (MessageRole::User, "How wide should the reading column be?"),
    (
        MessageRole::Assistant,
        "Aim for **60–72 characters per line**. Center the column on wide screens and keep 24 px of gutter on either side on smaller screens.",
    ),
    (MessageRole::User, "Where should message actions live?"),
    (
        MessageRole::Assistant,
        "Place Copy and Quote beside each reply. Keep the format controls in the export dialog so the reading column stays quiet.",
    ),
];

pub(super) fn populate(ports: &TestPorts) {
    ports.transcripts.lock().insert(
        ConversationId(1),
        ConversationTranscript {
            title: TITLE.into(),
            messages: TURNS
                .map(|(role, content)| TranscriptMessage {
                    role,
                    status: MessageStatus::Complete,
                    content: content.into(),
                    image_count: 0,
                })
                .into(),
        },
    );
}

#[test]
#[ignore = "Exports transcript selection and review through the native renderer"]
fn export_sharing_previews() {
    for (appearance, name, viewport) in [
        (AppearanceMode::Dark, "export-selection", (1180., 820.)),
        (AppearanceMode::Light, "export-preview", (1180., 820.)),
        (AppearanceMode::Dark, "compact-export-preview", (344., 360.)),
    ] {
        let (mut cx, handle, view) = preview(appearance, viewport, false);
        load_turns(&mut cx, &view, &TURNS);
        cx.update_window(handle.into(), |_, window, cx| {
            view.update(cx, |main, cx| {
                main.open_export(ConversationId(1), window, cx);
            });
        })
        .unwrap();
        cx.run_until_parked();
        cx.update_window(handle.into(), |_, window, cx| {
            window.render_frame(cx);
            if name == "compact-export-preview" {
                window.press("right", cx);
            } else {
                window.click("choose-export-messages", cx);
                for index in [2_usize, 3, 5] {
                    window.click(("include-message", index), cx);
                }
                if name == "export-preview" {
                    window.click("export-use-selected", cx);
                }
            }
            if name != "export-selection" {
                window.click("preview-export", cx);
            }
        })
        .unwrap();
        if name == "export-selection" {
            // Show the checkmarks after their selection animations finish.
            cx.advance_clock(std::time::Duration::from_millis(650));
        }
        save(&mut cx, handle, name);
    }
}
