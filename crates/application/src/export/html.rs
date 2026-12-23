use std::fmt::Write as _;

use magenta_core::{MessageRole, MessageStatus, TranscriptMessage};

const HEAD: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'">
<title>"#;

const STYLE: &str = r#"<style>
:root {
  color-scheme: light dark;
  --paper: #f9f7fa;
  --panel: #ffffff;
  --ink: #26202c;
  --muted: #60546b;
  --line: #e4dce8;
  --user: #756883;
  --assistant: #842968;
  font: 100%/1.65 system-ui, sans-serif;
}
@media (prefers-color-scheme: dark) {
  :root {
    --paper: #1b161f;
    --panel: #241e29;
    --ink: #f3ecf5;
    --muted: #c2b3c9;
    --line: #3f3446;
    --user: #ab9cba;
    --assistant: #eea0d3;
  }
}
body { margin: 0; background: var(--paper); color: var(--ink); }
main { max-inline-size: 48rem; margin-inline: auto; padding: clamp(1rem, 5vw, 3.5rem); }
h1 {
  margin: 0 0 1.5rem;
  font-size: clamp(1.625rem, 5vw, 2.5rem);
  line-height: 1.18;
  overflow-wrap: anywhere;
}
article {
  padding: 0.875rem clamp(0.875rem, 3vw, 1.375rem);
  border: 1px solid var(--line);
  border-inline-start: 3px solid var(--accent);
  border-radius: 0.625rem;
  background: var(--panel);
}
article + article { margin-block-start: 0.875rem; }
.user { --accent: var(--user); }
.assistant { --accent: var(--assistant); }
h2 { margin: 0; font-size: 0.875rem; color: var(--accent); }
.status, .images { color: var(--muted); font-size: 0.875rem; }
.status { font-weight: normal; }
.images, .message { margin: 0.625rem 0 0; }
.message { white-space: pre-wrap; overflow-wrap: anywhere; unicode-bidi: plaintext; tab-size: 4; }
</style>
"#;

pub(super) fn render<'a>(
    title: &str,
    messages: impl Iterator<Item = &'a TranscriptMessage>,
) -> String {
    let mut text = String::from(HEAD);
    escape(&mut text, title);
    text.push_str("</title>\n");
    text.push_str(STYLE);
    text.push_str("</head>\n<body>\n<main>\n<h1 dir=\"auto\">");
    escape(&mut text, title);
    text.push_str("</h1>\n");

    for message in messages {
        text.push_str(match message.role {
            MessageRole::User => "<article class=\"user\">\n<h2>You",
            MessageRole::Assistant => "<article class=\"assistant\">\n<h2>Magenta",
        });
        match message.status {
            MessageStatus::Stopped => text.push_str(" <span class=\"status\">(stopped)</span>"),
            MessageStatus::Failed => text.push_str(" <span class=\"status\">(failed)</span>"),
            MessageStatus::Complete | MessageStatus::Streaming => {}
        }
        text.push_str("</h2>\n");
        match message.image_count {
            0 => {}
            1 => text.push_str("<p class=\"images\">1 image omitted.</p>\n"),
            n => writeln!(text, "<p class=\"images\">{n} images omitted.</p>")
                .expect("writing to a String cannot fail"),
        }
        if !message.content.is_empty() {
            text.push_str("<div class=\"message\" dir=\"auto\">");
            escape(&mut text, &message.content);
            text.push_str("</div>\n");
        }
        text.push_str("</article>\n");
    }
    text.push_str("</main>\n</body>\n</html>\n");
    text
}

fn escape(text: &mut String, content: &str) {
    for ch in content.chars() {
        match ch {
            '&' => text.push_str("&amp;"),
            '<' => text.push_str("&lt;"),
            '>' => text.push_str("&gt;"),
            '"' => text.push_str("&quot;"),
            '\'' => text.push_str("&#39;"),
            '\r' => text.push_str("&#13;"),
            '\0' => text.push_str("&#xfffd;"),
            _ => text.push(ch),
        }
    }
}
