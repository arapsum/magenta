//! A bounded subset of ACP v1 and Codex app-server v2 over JSON lines.
//! One connection owns one agent session and at most one active turn.
mod acp;
mod codex;
mod decisions;
#[cfg(test)]
#[path = "../../test/protocol.rs"]
mod tests;

use crate::{Choice, Event, Input, Launch, Transport};
use decisions::Pending;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

const BAD: &str = "Unexpected agent response. Check the selected protocol and CLI version.";
const START: &str =
    "Couldn’t open the session. Check CLI sign-in, project trust and the session ID.";

type Result<T = ()> = std::result::Result<T, &'static str>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Request {
    Initialize,
    Open,
    Prompt,
    Configure,
    Models,
    Interrupt,
}

#[derive(Debug, PartialEq, Eq)]
enum Phase {
    Connecting,
    Idle,
    Running,
    Cancelling,
}

pub struct Protocol {
    pub outbox: Vec<Value>,
    pub events: Vec<Event>,
    codex: bool,
    folder: String,
    version: String,
    session: String,
    resumable: bool,
    phase: Phase,
    turn: Option<String>,
    early_completions: Vec<(String, &'static str)>,
    next: u64,
    requests: Vec<(u64, Request)>,
    pending: Vec<Pending>,
    deadline: Option<Instant>,
    selection: Option<(String, String)>,
    choices: Vec<Choice>,
    models: Vec<Value>,
    streamed: Option<String>,
    actions: std::collections::BTreeMap<String, Value>,
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn string(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

fn client() -> Value {
    json!({"name":"magenta","title":"Magenta","version":env!("CARGO_PKG_VERSION")})
}

impl Protocol {
    pub fn new(launch: &Launch, resume: Option<String>) -> Self {
        let codex = launch.profile().transport == Transport::Codex;
        let mut protocol = Self {
            outbox: vec![],
            events: vec![],
            codex,
            folder: launch.folder().display().to_string(),
            session: resume.unwrap_or_default(),
            version: String::new(),
            resumable: codex,
            phase: Phase::Connecting,
            turn: None,
            early_completions: Vec::new(),
            next: 0,
            requests: vec![],
            pending: vec![],
            deadline: None,
            selection: None,
            choices: vec![],
            models: vec![],
            streamed: None,
            actions: std::collections::BTreeMap::new(),
        };
        let init = if codex {
            json!({"clientInfo":client(),"capabilities":{}})
        } else {
            json!({"protocolVersion":1,"clientInfo":client(),"clientCapabilities":{"elicitation":{"form":{}}}})
        };
        protocol.call(Request::Initialize, "initialize", init);
        protocol
    }

    pub fn check_timeout(&self) -> Result {
        if self.deadline.is_some_and(|t| Instant::now() >= t) {
            Err("Agent stopped responding during setup or cancellation. Reconnect to try again.")
        } else {
            Ok(())
        }
    }

    fn write(&mut self, mut value: Value) {
        if !self.codex {
            value["jsonrpc"] = json!("2.0");
        }
        self.outbox.push(value);
    }

    fn call(&mut self, request: Request, method: &str, params: Value) {
        self.next += 1;
        self.requests.push((self.next, request));
        let mut request_body = json!({"id":self.next,"method":method});
        request_body["params"] = params;
        self.write(request_body);
        if matches!(
            request,
            Request::Initialize | Request::Open | Request::Configure
        ) {
            self.deadline = Some(Instant::now() + Duration::from_secs(60));
        }
    }

    pub fn input(&mut self, input: Input) -> Result {
        match input {
            Input::Prompt(text) if self.phase == Phase::Idle => {
                self.phase = Phase::Running;
                if self.codex {
                    self.codex_prompt(&text);
                } else {
                    self.call(
                        Request::Prompt,
                        "session/prompt",
                        json!({
                            "sessionId":self.session,"prompt":[{"type":"text","text":text}]
                        }),
                    );
                }
                self.events.push(Event::Message { user: true, text });
            }
            Input::Cancel if self.phase == Phase::Running => {
                self.phase = Phase::Cancelling;
                self.deadline = Some(Instant::now() + Duration::from_secs(8));
                self.dismiss();
                if self.codex {
                    self.interrupt();
                } else {
                    self.write(
                        json!({"method":"session/cancel","params":{"sessionId":self.session}}),
                    );
                }
            }
            Input::Select { key, value } if self.phase == Phase::Idle => {
                if self.selection.is_some() {
                    return Ok(());
                }
                if self.choices.iter().any(|choice| {
                    choice.key == key && choice.values.iter().any(|(v, _)| *v == value)
                }) {
                    if self.codex {
                        self.codex_select(&key, &value);
                    } else {
                        self.acp_select(&key, &value);
                    }
                }
            }
            Input::Answer { serial, answer } => self.answer(serial, &answer),
            Input::Cancel => (),
            _ => return Err("Session isn’t ready for this input."),
        }
        Ok(())
    }

    pub fn receive(&mut self, data: &[u8]) -> Result {
        let frame: Value = serde_json::from_slice(data).map_err(|_| BAD)?;
        if !frame.is_object() || (!self.codex && frame["jsonrpc"] != "2.0") {
            return Err(BAD);
        }
        if let Some(method) = frame["method"].as_str() {
            let params = &frame["params"];
            if let Some(id) = frame.get("id") {
                if !id.is_number() && !id.is_string() {
                    return Err(BAD);
                }
                self.incoming(id, method, params)?;
            } else if self.codex {
                self.codex_update(method, params);
            } else if method == "$/cancel_request" || method == "$/cancelRequest" {
                self.resolved(params.get("requestId").unwrap_or_else(|| &params["id"]));
            } else if method == "session/update"
                && params["sessionId"] == self.session
                && !self.session.is_empty()
            {
                self.acp_update(&params["update"]);
            }
            return Ok(());
        }
        let id = frame["id"].as_u64().ok_or(BAD)?;
        let Some(pos) = self.requests.iter().position(|(num, _)| *num == id) else {
            return Ok(());
        };
        let (_, request) = self.requests.swap_remove(pos);
        if let Some(error) = frame.get("error") {
            return self.failed(request, error);
        }
        let result = frame.get("result").ok_or(BAD)?;
        if self.codex {
            self.codex_result(request, result)
        } else {
            self.acp_result(request, result)
        }
    }

    fn failed(&mut self, request: Request, error: &Value) -> Result {
        match request {
            Request::Prompt => self.finish(if self.phase == Phase::Cancelling {
                "Stopped"
            } else {
                "Request failed. Check CLI sign-in, model access and project trust."
            }),
            Request::Models => (),
            Request::Configure => {
                self.selection = None;
                self.deadline = None;
                self.events.push(Event::Choices(self.choices.clone()));
                self.events
                    .push(Event::Notice("Agent rejected this setting."));
            }
            Request::Interrupt => return Err("Couldn’t stop the turn. Session closed."),
            _ if error["code"] == -32000 || error["code"] == -32001 => {
                return Err(
                    "Agent requires sign-in. Open its terminal profile, sign in there and retry.",
                );
            }
            _ => return Err(START),
        }
        Ok(())
    }

    fn ready(&mut self, session: String) -> Result {
        if session.trim().is_empty()
            || session.len() > 512
            || session.chars().any(char::is_control)
            || (!self.session.is_empty() && self.session != session)
        {
            return Err(BAD);
        }
        self.phase = Phase::Idle;
        self.deadline = None;
        self.session.clone_from(&session);
        self.events.push(Event::Ready {
            id: session,
            resumable: self.resumable,
            version: self.version.clone(),
        });
        Ok(())
    }

    fn finish(&mut self, label: &'static str) {
        self.dismiss();
        self.phase = Phase::Idle;
        self.deadline = None;
        self.turn = None;
        self.early_completions.clear();
        self.streamed = None;
        self.actions.clear();
        self.requests
            .retain(|(_, r)| !matches!(r, Request::Prompt | Request::Interrupt));
        self.events.push(Event::Done(label));
    }

    fn message(&mut self, user: bool, value: &Value) {
        if let Some(text) = value.as_str().filter(|s| !s.is_empty()) {
            self.events.push(Event::Message {
                user,
                text: text.to_owned(),
            });
        }
    }
}
