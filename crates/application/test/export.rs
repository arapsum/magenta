use super::*;
use magenta_core::TranscriptMessage;

fn sample() -> ConversationTranscript {
    ConversationTranscript {
        title: "Notes\non λ".into(),
        messages: vec![
            TranscriptMessage {
                role: MessageRole::User,
                status: MessageStatus::Complete,
                content: String::new(),
                image_count: 1,
            },
            TranscriptMessage {
                role: MessageRole::Assistant,
                status: MessageStatus::Stopped,
                content: "```rust\nlet λ = 1;\n```".into(),
                image_count: 0,
            },
            TranscriptMessage {
                role: MessageRole::Assistant,
                status: MessageStatus::Failed,
                content: "Partial".into(),
                image_count: 0,
            },
        ],
    }
}

#[test]
fn markdown_preserves_message_text_and_marks_missing_images_and_partial_replies() {
    assert_eq!(
        TranscriptFormat::Markdown.render(&sample()).unwrap(),
        "# Notes on λ\n\n## You\n\n*1 image omitted.*\n\n## Magenta (stopped)\n\n```rust\nlet λ = 1;\n```\n\n## Magenta (failed)\n\nPartial\n"
    );
}

#[test]
fn versioned_json_has_only_the_documented_fields() {
    let doc = TranscriptFormat::Json.render(&sample()).unwrap();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&doc).unwrap(),
        serde_json::json!({
            "format": "magenta.transcript", "version": 1, "title": "Notes\non λ",
            "messages": [
                {"role":"user","status":"complete","content":"","image_count":1},
                {"role":"assistant","status":"stopped","content":"```rust\nlet λ = 1;\n```","image_count":0},
                {"role":"assistant","status":"failed","content":"Partial","image_count":0}
            ]
        })
    );
}

#[test]
fn a_pending_reply_blocks_both_formats() {
    let mut chat = sample();
    chat.messages[1].status = MessageStatus::Streaming;
    for format in [TranscriptFormat::Markdown, TranscriptFormat::Json] {
        assert!(matches!(format.render(&chat), Err(ExportError::Pending)));
    }
}

#[test]
fn a_collision_cannot_replace_a_previous_export_or_leave_temp_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("notes.md");
    write_new(&path, "first").unwrap();
    assert!(matches!(
        write_new(&path, "second"),
        Err(ExportError::AlreadyExists)
    ));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "first");
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    assert!(matches!(
        write_new(&dir.path().join("missing/notes.md"), "oops"),
        Err(ExportError::Write(_))
    ));
}

#[test]
fn interrupted_code_cannot_swallow_the_next_speaker_in_markdown() {
    for (source, marker) in [
        ("```rust\nlet x =", "```"),
        ("  ~~~~js\n~~~", "~~~~"),
        ("```\n```\u{a0}", "```"),
    ] {
        let mut chat = sample();
        chat.messages[1].content = source.into();
        let md = TranscriptFormat::Markdown.render(&chat).unwrap();
        assert!(md.contains(&format!("{source}\n{marker}\n\n## Magenta (failed)")));
        let json = TranscriptFormat::Json.render(&chat).unwrap();
        let doc = serde_json::from_str::<serde_json::Value>(&json).unwrap();
        assert_eq!(doc["messages"][1]["content"], source);
    }
    for source in [
        "```rust\nhello\n```` \t",
        "    ```indented",
        "```inline```",
        "```html\n<!-- raw\n```",
    ] {
        let mut text = String::new();
        markdown_body(&mut text, source);
        assert_eq!(text, format!("{source}\n"));
    }
}

#[test]
fn markdown_keeps_unfinished_html_blocks_in_their_own_message() {
    for source in ["<!-- comment", "<PRE class='excerpt'>", "<script>", "<?xml"] {
        let mut text = String::new();
        markdown_body(&mut text, source);
        assert_eq!(text, format!("\\{source}\n"));
    }
}
