use super::{BAD, Phase, Protocol, Result, items, string};
use crate::{Answer, Decision, Event};
use serde_json::{Value, json};
use std::fmt::Write as _;

pub(super) struct Pending {
    serial: u64,
    id: Value,
    reply: Reply,
}

enum Reply {
    Permission { yes: Value, no: Value },
    Form { key: String, choices: Vec<String> },
    Question(String),
}

impl Reply {
    fn result(&self, answer: &Answer) -> Value {
        match self {
            Self::Permission { yes, no } => {
                if matches!(answer, Answer::AllowOnce) {
                    yes.clone()
                } else {
                    no.clone()
                }
            }
            Self::Form { key, choices } => match answer {
                Answer::Text(text) if choices.is_empty() || choices.contains(text) => {
                    json!({"action":"accept","content":{(key):text}})
                }
                _ => json!({"action":"decline"}),
            },
            Self::Question(key) => match answer {
                Answer::Text(text) => json!({"answers":{(key):{"answers":[text]}}}),
                _ => json!({"answers":{}}),
            },
        }
    }
}

impl Protocol {
    pub(super) fn incoming(&mut self, id: &Value, method: &str, params: &Value) -> Result {
        if self.pending.iter().any(|p| p.id == *id) {
            return Err(BAD);
        }
        let valid = self.phase == Phase::Running
            && !self.session.is_empty()
            && if self.codex {
                params["threadId"] == self.session
                    && self.turn.as_ref().is_some_and(|t| params["turnId"] == *t)
            } else {
                params["sessionId"] == self.session
            };
        let decision = if valid && self.pending.len() < 8 && params.to_string().len() <= 32 * 1024 {
            if self.codex {
                codex(method, params)
            } else {
                acp(method, params)
            }
        } else {
            None
        };
        let Some((title, detail, reply)) = decision else {
            self.write(json!({"id":id,"error":{"code":-32601,"message":"Unsupported or out-of-scope request"}}));
            self.events.push(Event::Notice(
                "Declined an unsupported or out-of-scope agent request.",
            ));
            return Ok(());
        };
        self.next += 1;
        let serial = self.next;
        self.events.push(Event::Decision(Decision {
            serial,
            title,
            detail,
            question: !matches!(reply, Reply::Permission { .. }),
        }));
        self.pending.push(Pending {
            serial,
            id: id.clone(),
            reply,
        });
        Ok(())
    }

    pub(super) fn answer(&mut self, serial: u64, answer: &Answer) {
        if let Some(pos) = self.pending.iter().position(|p| p.serial == serial) {
            let pending = self.pending.remove(pos);
            self.write(json!({"id":pending.id,"result":pending.reply.result(answer)}));
            self.events.push(Event::Resolved(serial));
        }
    }

    pub(super) fn resolved(&mut self, id: &Value) {
        if let Some(pos) = self.pending.iter().position(|p| p.id == *id) {
            let removed = self.pending.remove(pos);
            self.events.push(Event::Resolved(removed.serial));
        }
    }

    pub(super) fn dismiss(&mut self) {
        while let Some(pending) = self.pending.last() {
            self.answer(pending.serial, &Answer::Decline);
        }
    }
}

fn codex(method: &str, p: &Value) -> Option<(String, String, Reply)> {
    let title = match method {
        "item/commandExecution/requestApproval" => "Run a command",
        "item/fileChange/requestApproval" => "Apply file changes",
        "item/tool/requestUserInput" if items(&p["questions"]).count() == 1 => {
            let q = &p["questions"][0];
            if q["isSecret"] == true {
                return None;
            }
            let key = q["id"].as_str()?.to_owned();
            let mut detail = string(&q["question"]);
            for option in items(&q["options"]) {
                let _ = write!(
                    detail,
                    "\n{} — {}",
                    string(&option["label"]),
                    string(&option["description"])
                );
            }
            return Some((string(&q["header"]), detail, Reply::Question(key)));
        }
        _ => return None,
    };
    if p["availableDecisions"].is_array() && !items(&p["availableDecisions"]).any(|v| v == "accept")
    {
        return None;
    }
    Some((
        title.into(),
        serde_json::to_string_pretty(p).ok()?,
        Reply::Permission {
            yes: json!({"decision":"accept"}),
            no: json!({"decision":"decline"}),
        },
    ))
}

fn acp(method: &str, p: &Value) -> Option<(String, String, Reply)> {
    match method {
        "session/request_permission" => {
            let selected = |kind: &str| {
                let option = items(&p["options"]).find(|o| o["kind"] == kind)?;
                let id = option["optionId"].as_str()?;
                if items(&p["options"]).filter(|o| o["optionId"] == id).count() != 1 {
                    return None;
                }
                Some(json!({"outcome":{"outcome":"selected","optionId":id}}))
            };
            let yes = selected("allow_once")?;
            let no = selected("reject_once")
                .unwrap_or_else(|| json!({"outcome":{"outcome":"cancelled"}}));
            let tool = p["toolCall"].as_object()?;
            Some((
                "Tool permission".into(),
                serde_json::to_string_pretty(tool).ok()?,
                Reply::Permission { yes, no },
            ))
        }
        "elicitation/create" | "session/elicitation/create" if p["mode"] == "form" => {
            let properties = p["requestedSchema"]["properties"].as_object()?;
            if properties.len() != 1 {
                return None;
            }
            let (key, field) = properties.iter().next()?;
            let message = string(&p["message"]);
            match field["type"].as_str()? {
                "boolean" => Some((
                    "Confirm".into(),
                    message,
                    Reply::Permission {
                        yes: json!({"action":"accept","content":{(key):true}}),
                        no: json!({"action":"decline"}),
                    },
                )),
                "string" if field["format"].is_null() => {
                    let choices: Vec<String> = items(&field["enum"]).map(string).collect();
                    let detail = if choices.is_empty() {
                        message
                    } else {
                        format!("{message}\n{}", choices.join("  ·  "))
                    };
                    Some((
                        "Agent question".into(),
                        detail,
                        Reply::Form {
                            key: key.clone(),
                            choices,
                        },
                    ))
                }
                _ => None,
            }
        }
        _ => None,
    }
}
