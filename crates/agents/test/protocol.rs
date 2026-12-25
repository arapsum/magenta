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
    p.input(Input::Answer {
        serial,
        answer: Answer::Decline,
    })
    .unwrap();
    assert_eq!(p.outbox.last().unwrap()["result"]["decision"], "decline");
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
