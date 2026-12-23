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

const FORMATS: [TranscriptFormat; 3] = [
    TranscriptFormat::Markdown,
    TranscriptFormat::Json,
    TranscriptFormat::Html,
];

#[test]
fn a_pending_reply_blocks_each_format() {
    let mut chat = sample();
    chat.messages[1].status = MessageStatus::Streaming;
    for format in FORMATS {
        assert!(matches!(format.render(&chat), Err(ExportError::Pending)));
        assert!(matches!(
            format.render_excerpt(&[&chat.messages[1]]),
            Err(ExportError::Pending)
        ));
    }
}

#[test]
fn an_excerpt_uses_a_generic_title_and_only_the_supplied_messages() {
    let mut chat = sample();
    chat.title = "Private opening question".into();
    chat.messages[0].content = "Private opening question".into();
    chat.messages[0].image_count = 27;
    let excerpt = [&chat.messages[1], &chat.messages[2]];
    for format in FORMATS {
        let text = format.render_excerpt(&excerpt).unwrap();
        assert!(text.contains("Conversation excerpt"));
        assert!(!text.contains("Private opening question"));
        assert!(!text.contains("27 images omitted"));
        assert!(text.find("let λ").unwrap() < text.find("Partial").unwrap());
    }
    let text = TranscriptFormat::Json.render_excerpt(&excerpt).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(doc["messages"].as_array().unwrap().len(), 2);
    assert_eq!(doc["messages"][0]["image_count"], 0);
}

#[test]
fn html_is_a_self_contained_document_with_inert_message_text() {
    let mut chat = sample();
    chat.title = "Research & </title> λ".into();
    chat.messages[2].content =
        "\n<script>alert('x')</script>\r\n<img src=\"https://example.com/pixel\"> & λ\0".into();
    let text = TranscriptFormat::Html.render(&chat).unwrap();
    assert_eq!(TranscriptFormat::Html.extension(), "html");
    assert!(text.starts_with("<!doctype html>\n<html lang=\"en\">"));
    assert!(text.ends_with("</main>\n</body>\n</html>\n"));
    assert!(text.contains("<title>Research &amp; &lt;/title&gt; λ</title>"));
    assert!(text.contains("<h1 dir=\"auto\">Research &amp; &lt;/title&gt; λ</h1>"));
    assert!(text.contains("\n&lt;script&gt;alert(&#39;x&#39;)&lt;/script&gt;&#13;\n&lt;img src=&quot;https://example.com/pixel&quot;&gt; &amp; λ&#xfffd;</div>"));
    for tag in ["<script", "<img", "<link", "<iframe"] {
        assert!(!text.contains(tag));
    }
    assert!(text.contains("Content-Security-Policy"));
    assert!(text.contains("default-src 'none'"));
    assert!(text.contains("prefers-color-scheme: dark"));
    assert!(text.contains("1 image omitted."));
    assert!(text.contains("(stopped)</span>"));
    assert!(text.contains("(failed)</span>"));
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
