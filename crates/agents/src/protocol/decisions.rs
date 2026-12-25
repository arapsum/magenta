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
    fn result(&self, answer: &Answer) -> Option<Value> {
        Some(match self {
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
                Answer::Decline => json!({"action":"decline"}),
                _ => return None,
            },
            Self::Question(key) => match answer {
                Answer::Text(text) => json!({"answers":{(key):{"answers":[text]}}}),
                _ => json!({"answers":{}}),
            },
        })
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
                codex(
                    method,
                    params,
                    params["itemId"]
                        .as_str()
                        .and_then(|id| self.actions.get(id)),
                )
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
            choices: match &reply {
                Reply::Form { choices, .. } => choices.clone(),
                _ => vec![],
            },
        }));
        self.pending.push(Pending {
            serial,
            id: id.clone(),
            reply,
        });
        Ok(())
    }

    pub(super) fn answer(&mut self, serial: u64, answer: &Answer) {
        if let Some(pos) = self.pending.iter().position(|p| p.serial == serial)
            && let Some(result) = self.pending[pos].reply.result(answer)
        {
            let pending = self.pending.remove(pos);
            self.write(json!({"id":pending.id,"result":result}));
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

// Keep the prompt inert. Strip routing metadata, never tool arguments.
// Show a simple command or path as text and retain unfamiliar values verbatim.
pub(super) fn describe(value: &Value) -> Option<String> {
    let mut lines = Vec::new();
    for (key, field) in value.as_object()? {
        if field.is_null()
            || matches!(
                key.as_str(),
                "threadId"
                    | "turnId"
                    | "itemId"
                    | "toolCallId"
                    | "availableDecisions"
                    | "status"
                    | "approvalId"
            )
        {
            continue;
        }
        if key == "rawInput"
            && let Some(args) = field.as_object()
        {
            for (name, arg) in args {
                lines.push(describe_field(name, arg));
            }
        } else if key == "changes"
            && let Some(changes) = field.as_array()
        {
            for change in changes {
                lines.push(describe_field("File change", change));
            }
        } else if key == "title"
            && let Some(text) = field.as_str()
        {
            if !text.trim().is_empty() {
                lines.insert(0, text.to_owned());
            }
        } else {
            lines.push(describe_field(key, field));
        }
    }
    (!lines.is_empty()).then(|| lines.join("\n"))
}

fn describe_field(key: &str, field: &Value) -> String {
    let label = match key {
        "command" | "cmd" => "Command",
        "cwd" => "Folder",
        "path" | "filePath" | "file_path" => "File",
        "reason" => "Reason",
        "grantRoot" => "Access to",
        "kind" => "Action",
        _ => key,
    };
    let value = match field.as_str() {
        Some(text) if !text.chars().any(char::is_control) && text.trim() == text => text.to_owned(),
        _ => field.to_string(),
    };
    format!("{label}  {value}")
}

fn command_present(value: &Value) -> bool {
    let nonempty = |value: &Value| value.as_str().is_some_and(|s| !s.trim().is_empty());
    nonempty(value)
        || value.as_array().is_some_and(|args| {
            args.first().is_some_and(nonempty) && args.iter().all(Value::is_string)
        })
}

fn codex(method: &str, p: &Value, action: Option<&Value>) -> Option<(String, String, Reply)> {
    let (title, field) = match method {
        "item/commandExecution/requestApproval" => ("Run a command", "command"),
        "item/fileChange/requestApproval" => ("Apply file changes", "changes"),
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
    // Reasons and routing fields alone cannot identify an action. An
    // ID-only request must refer to an item of the requested kind.
    let target = if p[field].is_null() { action? } else { p };
    let valid = match field {
        "command" => command_present(&target[field]),
        _ => target[field].as_array().is_some_and(|changes| {
            !changes.is_empty()
                && changes.iter().all(|change| {
                    change["path"]
                        .as_str()
                        .is_some_and(|path| !path.trim().is_empty())
                })
        }),
    };
    if !valid {
        return None;
    }
    let mut detail = describe(p);
    if p[field].is_null() {
        let context = describe(target)?;
        detail = Some(detail.map_or_else(|| context.clone(), |info| format!("{context}\n{info}")));
    }
    Some((
        title.into(),
        detail?,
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
            let tool = &p["toolCall"];
            Some((
                "Tool permission".into(),
                describe(tool)?,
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
