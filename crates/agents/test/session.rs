use super::*;
use std::{
    path::Path,
    time::{Duration, Instant},
};

fn launch(program: &str, args: &[&str], kind: Transport, folder: &Path) -> Launch {
    Profile {
        name: "test".into(),
        program: program.into(),
        arguments: args.iter().map(|s| (*s).into()).collect(),
        transport: kind,
    }
    .prepare(folder)
    .unwrap()
}

fn until(rx: &async_channel::Receiver<Event>, check: impl Fn(&Event) -> bool) -> Event {
    let start = Instant::now();
    let mut last = None;
    loop {
        if let Ok(event) = rx.try_recv() {
            if check(&event) {
                return event;
            }
            if matches!(event, Event::Notice(_)) {
                last = Some(event);
            }
        } else {
            assert!(
                !rx.is_closed() && start.elapsed() < Duration::from_secs(15),
                "no expected event, last notice {last:?}"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn expect_ready(rx: &async_channel::Receiver<Event>) -> String {
    let Event::Ready { id, .. } = until(rx, |e| matches!(e, Event::Ready { .. })) else {
        unreachable!()
    };
    id
}

#[test]
fn acp_process_streams_and_requires_a_scoped_decision() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("agent.py");
    std::fs::write(&script, r#"
import json,sys,os
def recv(): return json.loads(sys.stdin.readline())
def send(**k): print(json.dumps(dict(jsonrpc="2.0",**k)),flush=True)
def response(r,**k): send(id=r['id'],result=k)
r=recv()
assert r['method']=="initialize" and "fs" not in r["params"]["clientCapabilities"]
response(r,protocolVersion=1,agentCapabilities={"loadSession":True})
r=recv()
assert r['params']['cwd']==os.getcwd() and not r['params']['mcpServers']
if r['method']=='session/load':
    assert r["params"]["sessionId"]=="abc"
    response(r)
    recv()
    sys.exit(0)
response(r,sessionId="abc",configOptions=[dict(type="select",id="model",name="Model",currentValue="a",options=[dict(value="a",name="A"),dict(value="b",name="B")])])
r=recv()
assert r['method']=="session/set_config_option" and r["params"]["value"]=="b"
response(r,configOptions=[])
r=recv()
assert r['method']=="session/prompt"
send(id=4,method="fs/read_text_file",params=dict(sessionId="abc"))
assert "error" in recv()
p=dict(toolCall={"title":"test","rawInput":{"cmd":"literal"}},options=[dict(kind="allow_once",optionId="ok"),dict(kind="allow_always",optionId="never")])
send(id="denied",method="session/request_permission",params=dict(sessionId="other",**p))
assert "error" in recv()
send(id="1",method="session/request_permission",params=dict(sessionId="abc",**p))
assert recv()['result']['outcome']['optionId']=="ok"
send(method="session/update",params=dict(sessionId="abc",update=dict(sessionUpdate="agent_message_chunk",content=dict(type="text",text="answer"))))
response(r,stopReason="end_turn")
r=recv()
send(id="2",method="session/request_permission",params=dict(sessionId="abc",**p))
assert recv()['result']['outcome']['outcome']=="cancelled"
assert recv()['method']=="session/cancel"
response(r,stopReason="cancelled")
recv()
"#).unwrap();
    let profile = launch(
        "python3",
        &[script.to_str().unwrap()],
        Transport::Acp,
        dir.path(),
    );
    let (control, rx) = connect(profile.clone(), None);
    assert_eq!(expect_ready(&rx), "abc");
    control
        .send(Input::Select {
            key: "model".into(),
            value: "b".into(),
        })
        .unwrap();
    control.send(Input::Prompt("go".into())).unwrap();
    let Event::Decision(d) = until(&rx, |e| matches!(e, Event::Decision(_))) else {
        unreachable!()
    };
    assert!(d.detail.contains("literal"));
    control
        .send(Input::Answer {
            serial: d.serial + 1,
            answer: Answer::AllowOnce,
        })
        .unwrap();
    control
        .send(Input::Answer {
            serial: d.serial,
            answer: Answer::AllowOnce,
        })
        .unwrap();
    until(
        &rx,
        |e| matches!(e,Event::Message{user:false,text} if text=="answer"),
    );
    until(&rx, |e| matches!(e, Event::Done("Complete")));
    control.send(Input::Prompt("stop".into())).unwrap();
    until(&rx, |e| matches!(e, Event::Decision(_)));
    control.send(Input::Cancel).unwrap();
    until(&rx, |e| matches!(e, Event::Done("Stopped")));
    drop(control);
    until(&rx, |e| matches!(e, Event::Exited));
    let (_control, rx) = connect(profile, Some("abc".into()));
    assert_eq!(expect_ready(&rx), "abc");
}

#[test]
fn terminal_has_a_controlling_tty_and_reports_size_and_keys() {
    let dir = tempfile::tempdir().unwrap();
    let cmd = launch(
        "/bin/sh",
        &[
            "-c",
            "test -t 0 && read line && stty size && echo reply-$line && read more",
        ],
        Transport::Terminal,
        dir.path(),
    );
    let (control, rx) = connect(cmd, None);
    expect_ready(&rx);
    control
        .send(Input::Resize {
            rows: 36,
            cols: 103,
        })
        .unwrap();
    control.send(Input::Keys(b"hello\r".to_vec())).unwrap();
    let parser = std::cell::RefCell::new(terminal::Parser::default());
    until(&rx, |e| {
        if let Event::Output(bytes) = e {
            parser.borrow_mut().process(bytes);
        }
        parser.borrow().screen().contents().contains("reply-hello")
    });
    assert!(parser.borrow().screen().contents().contains("36 103"));
    control.end();
    until(&rx, |e| matches!(e, Event::Exited));
}

#[test]
fn terminal_answers_cursor_probes_without_forwarding_clipboard_data() {
    let mut display = terminal::display();
    display.process(b"abc\x1b[6");
    display.process(b"n\x1b[c\x1b]52;c;?\x07\x1b]52;c;eA==\x07");
    assert_eq!(display.callbacks_mut().take(), b"\x1b[1;4R\x1b[?1;2c");
    display.process(b"\x1b]11;?\x07");
    assert!(display.callbacks_mut().take().starts_with(b"\x1b]11;rgb:"));
    display.process(&b"\x1b[6n".repeat(2000));
    assert!(display.callbacks_mut().take().len() <= 4096);
}

#[test]
#[ignore = "requires an installed terminal CLI and isolated home"]
fn installed_agent_terminal() {
    let dir = tempfile::tempdir().unwrap();
    let index = std::env::var("MAGENTA_TEST_AGENT")
        .unwrap()
        .parse::<usize>()
        .unwrap();
    let cmd = builtins()[index].prepare(dir.path()).unwrap();
    assert_eq!(cmd.profile().transport, Transport::Terminal);
    let (control, rx) = connect(cmd, None);
    expect_ready(&rx);
    let display = std::cell::RefCell::new(terminal::display());
    until(&rx, |event| {
        let mut display = display.borrow_mut();
        if let Event::Output(bytes) = event {
            display.process(bytes);
            let reply = display.callbacks_mut().take();
            if !reply.is_empty() {
                control.send(Input::Keys(reply)).unwrap();
            }
        }
        display.screen().contents().trim().len() >= 40
    });
    control.end();
    until(&rx, |e| matches!(e, Event::Exited));
}

#[test]
fn malformed_and_oversized_frames_close_and_never_echo_raw_output() {
    let dir = tempfile::tempdir().unwrap();
    for script in ["echo secret_data", "head -c 1048577 /dev/zero"] {
        let cmd = launch("/bin/sh", &["-c", script], Transport::Acp, dir.path());
        let (_control, rx) = connect(cmd, None);
        let msg = until(&rx, |e| matches!(e, Event::Notice(_)));
        assert!(!format!("{msg:?}").contains("secret_data"));
        until(&rx, |e| matches!(e, Event::Exited));
    }
}

#[test]
#[ignore = "requires an installed CLI and isolated agent home"]
fn installed_agent_handshake() {
    let dir = tempfile::tempdir().unwrap();
    let index = std::env::var("MAGENTA_TEST_AGENT")
        .unwrap()
        .parse::<usize>()
        .unwrap();
    let cmd = builtins()[index].prepare(dir.path()).unwrap();
    let (control, rx) = connect(cmd, None);
    assert_ne!(expect_ready(&rx), "");
    control.end();
    until(&rx, |e| matches!(e, Event::Exited));
}
