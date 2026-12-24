use super::*;
use std::fs;

const CLAUDE: &str = r#"{"type":"user","message":{"role":"user","content":"Where is λ?"}}
{"type":"assistant","message":{"role":"assistant","content":[{"type":"thinking","thinking":"private"},{"type":"tool_use","text":"private"},{"type":"text","text":"See it here."}]}}
{"type":"user","message":{"role":"user","content":[{"type":"tool_result","content":"private"}]}}
{"type":"user","isMeta":true,"message":{"role":"user","content":"private"}}
{"type":"user","isSidechain":true,"message":{"role":"user","content":"private"}}"#;

const CODEX: &str = r#"{"type":"session_meta","payload":{"cwd":"private"}}
{"type":"response_item","payload":{"type":"message","role":"developer","content":[{"type":"input_text","text":"private"}]}}
{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>private"}]}}
{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"User text"}]}}
{"type":"response_item","payload":{"type":"function_call_output","output":"private"}}
{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Answer"},{"type":"output_text","text":"line 2"}]}}"#;

#[test]
fn codex_supports_old_items_and_prefers_conversation_events_without_repeating_them() {
    let result = parse("a", CODEX).unwrap();
    assert_eq!(result.source, SessionSource::Codex);
    assert_eq!(result.messages.len(), 2);
    assert_eq!(result.messages[0].text, "User text");
    assert_eq!(result.messages[1].text, "Answer\nline 2");
    let combined = format!(
        "{CODEX}\n{}",
        r#"{"type":"event_msg","payload":{"type":"user_message","message":"User text"}}
{"type":"event_msg","payload":{"type":"agent_reasoning","message":"private"}}
{"type":"event_msg","payload":{"type":"agent_message","message":"Public reply"}}
{broken"#
    );
    let result = parse("a", &combined).unwrap();
    assert_eq!(result.messages.len(), 2);
    assert_eq!(result.messages[1].text, "Public reply");
    assert_eq!(result.skipped, 1);
}

#[test]
fn claude_only_exposes_conversational_text_and_no_paths() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("session.jsonl");
    fs::write(&path, CLAUDE).unwrap();
    let session = read_session(&path).unwrap();
    assert_eq!(session.name, "session.jsonl");
    assert_eq!(session.source, SessionSource::ClaudeCode);
    assert_eq!(session.messages.len(), 2);
    assert_eq!(session.messages[0].role, MessageRole::User);
    assert_eq!(session.messages[0].text, "Where is λ?");
    assert_eq!(session.messages[1].text, "See it here.");
    assert_eq!(fs::read_to_string(&path).unwrap(), CLAUDE);
}

#[test]
fn rejects_mixed_empty_oversized_and_protected_sessions() {
    assert!(matches!(
        parse("a", &format!("{CLAUDE}\n{CODEX}")),
        Err(SessionError::Mixed)
    ));
    assert!(matches!(parse("a", "{}"), Err(SessionError::Empty)));
    let d = tempfile::tempdir().unwrap();
    let large = d.path().join("large.jsonl");
    fs::File::create(&large)
        .unwrap()
        .set_len(FILE_LIMIT + 1)
        .unwrap();
    assert!(matches!(read_session(&large), Err(SessionError::Limit)));
    let protected = d.path().join(".env.jsonl");
    fs::write(&protected, CLAUDE).unwrap();
    assert!(matches!(
        read_session(&protected),
        Err(SessionError::File(TextFileError::Protected))
    ));
    #[cfg(unix)]
    {
        let link = d.path().join("session.jsonl");
        std::os::unix::fs::symlink(&protected, &link).unwrap();
        assert!(matches!(
            read_session(&link),
            Err(SessionError::File(TextFileError::NotRegular))
        ));
    }
}
