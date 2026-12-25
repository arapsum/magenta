use super::*;
use crate::{Answer, Profile};

fn start(transport: Transport) -> Protocol {
    let executable = std::env::current_exe().unwrap();
    let profile = Profile {
        name: "Test".into(),
        program: executable.clone(),
        arguments: vec![],
        transport,
    };
    Protocol::new(
        &profile.prepare(executable.parent().unwrap()).unwrap(),
        None,
    )
}

#[test]
fn codex_streams_only_once_and_scopes_permissions_to_the_current_turn() {
    let mut p = start(Transport::Codex);
    assert!(p.outbox[0].get("jsonrpc").is_none());
    p.receive(br#"{"id":1,"result":{"userAgent":"Codex/test"}}"#)
        .unwrap();
    assert_eq!(p.outbox[2]["params"]["sandbox"], "read-only");
    p.receive(br#"{"id":2,"result":{"thread":{"id":"t"},"model":"agent"}}"#)
        .unwrap();
    p.receive(br#"{"id":3,"result":{"data":[{"model":"agent","supportedReasoningEfforts":[{"reasoningEffort":"low"},{"reasoningEffort":"high"}]}]}}"#).unwrap();
    p.input(Input::Select {
        key: "effort".into(),
        value: "high".into(),
    })
    .unwrap();
    p.input(Input::Prompt("Hello".into())).unwrap();
    assert_eq!(p.outbox.last().unwrap()["params"]["effort"], "high");
    p.receive(br#"{"id":4,"result":{"turn":{"id":"r"}}}"#)
        .unwrap();
    p.receive(br#"{"method":"item/commandExecution/requestApproval","id":"x","params":{"threadId":"t","turnId":"other","command":"ls"}}"#).unwrap();
    assert!(p.pending.is_empty());
    p.receive(br#"{"method":"item/commandExecution/requestApproval","id":"z","params":{"threadId":"t","turnId":"r","command":"ls"}}"#).unwrap();
    assert_eq!(p.pending.len(), 1);
    let Event::Decision(d) = p.events.last().unwrap() else {
        panic!()
    };
    let serial = d.serial;
    assert_eq!(d.detail, "Command  ls");
    p.input(Input::Answer {
        serial,
        answer: Answer::Decline,
    })
    .unwrap();
    assert_eq!(p.outbox.last().unwrap()["result"]["decision"], "decline");
    p.receive(br#"{"method":"item/started","params":{"threadId":"t","turnId":"r","item":{"id":"f","type":"fileChange","changes":[{"path":"src/main.rs","diff":"-old"}]}}}"#).unwrap();
    p.receive(br#"{"method":"item/fileChange/requestApproval","id":"f1","params":{"threadId":"t","turnId":"r","itemId":"f"}}"#).unwrap();
    assert!(
        matches!(p.events.last(),Some(Event::Decision(d)) if d.detail.contains("src/main.rs") && d.detail.contains("-old"))
    );
    p.receive(br#"{"method":"serverRequest/resolved","params":{"threadId":"t","requestId":"f1"}}"#)
        .unwrap();
    assert!(p.pending.is_empty());
    p.receive(br#"{"method":"item/agentMessage/delta","params":{"threadId":"t","turnId":"r","itemId":"a","delta":"yes"}}"#).unwrap();
    p.receive(br#"{"method":"item/completed","params":{"threadId":"t","turnId":"r","item":{"id":"a","type":"agentMessage","text":"yes"}}}"#).unwrap();
    p.receive(br#"{"method":"turn/completed","params":{"threadId":"t","turn":{"id":"r","status":"completed"}}}"#).unwrap();
    assert_eq!(
        p.events
            .iter()
            .filter(|e| matches!(e, Event::Message { user: false, .. }))
            .count(),
        1
    );
    assert_eq!(p.phase, Phase::Idle);
    assert!(p.actions.is_empty());
}

#[test]
fn cancelled_acp_request_cannot_grant_a_reused_request_id() {
    let mut p = start(Transport::Acp);
    "a".clone_into(&mut p.session);
    p.phase = Phase::Running;
    let request = br#"{"jsonrpc":"2.0","id":"run","method":"session/request_permission","params":{"sessionId":"a","toolCall":{"toolCallId":"test","title":"Run tests","rawInput":{"command":"npm test","other":[1,2]}},"options":[{"kind":"allow_once","optionId":"yes"}]}}"#;
    p.receive(request).unwrap();
    let Some(Event::Decision(d)) = p.events.last() else {
        panic!()
    };
    assert_eq!(d.detail, "Run tests\nCommand  npm test\nother  [1,2]");
    let serial = d.serial;
    p.receive(br#"{"jsonrpc":"2.0","method":"$/cancel_request","params":{"requestId":"run"}}"#)
        .unwrap();
    assert!(matches!(p.events.last(), Some(Event::Resolved(id)) if *id == serial));
    p.receive(request).unwrap();
    p.input(Input::Answer {
        serial,
        answer: Answer::AllowOnce,
    })
    .unwrap();
    assert_eq!(p.pending.len(), 1);
    assert_eq!(p.outbox.len(), 1);
}

#[test]
fn acp_never_falls_back_to_a_new_session_or_permanent_grants() {
    let mut p = start(Transport::Acp);
    "old".clone_into(&mut p.session);
    assert!(
        p.receive(br#"{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":1}}"#)
            .is_err()
    );
    assert_eq!(p.outbox.len(), 1);
    p.phase = Phase::Running;
    p.receive(br#"{"jsonrpc":"2.0","id":3,"method":"session/request_permission","params":{"sessionId":"old","toolCall":{},"options":[{"kind":"allow_always","optionId":"forever"}]}}"#).unwrap();
    assert!(p.pending.is_empty());
    assert!(p.outbox.last().unwrap().get("error").is_some());
    p.input(Input::Cancel).unwrap();
    p.deadline = Some(Instant::now());
    assert!(p.check_timeout().is_err());
}

#[test]
fn acp_form_typo_keeps_the_request_pending_until_corrected_or_declined() {
    let mut p = start(Transport::Acp);
    "a".clone_into(&mut p.session);
    p.phase = Phase::Running;
    let request = br#"{"jsonrpc":"2.0","id":"destination","method":"session/elicitation/create","params":{"sessionId":"a","mode":"form","message":"Destination","requestedSchema":{"type":"object","properties":{"target":{"type":"string","enum":["local","remote"]}}}}}"#;
    for answer in [Answer::Text("local".into()), Answer::Decline] {
        p.receive(request).unwrap();
        let Some(Event::Decision(d)) = p.events.last() else {
            panic!()
        };
        assert_eq!(d.choices, ["local", "remote"]);
        let serial = d.serial;
        let before = p.outbox.len();
        p.input(Input::Answer {
            serial,
            answer: Answer::Text("lcoal".into()),
        })
        .unwrap();
        assert_eq!(p.pending.len(), 1);
        assert_eq!(p.outbox.len(), before);
        let declined = matches!(answer, Answer::Decline);
        p.input(Input::Answer { serial, answer }).unwrap();
        assert!(p.pending.is_empty());
        let value = &p.outbox[before]["result"];
        if declined {
            assert_eq!(value["action"], "decline");
        } else {
            assert_eq!(value["action"], "accept");
            assert_eq!(value["content"]["target"], "local");
        }
    }
}
