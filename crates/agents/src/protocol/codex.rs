use super::{BAD, Phase, Protocol, Request, Result, items, string};
use crate::{Choice, Event};
use serde_json::{Value, json};

impl Protocol {
    pub(super) fn codex_result(&mut self, request: Request, result: &Value) -> Result {
        match request {
            Request::Initialize => {
                string(&result["userAgent"])
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .clone_into(&mut self.version);
                self.write(json!({"method":"initialized","params":{}}));
                let mut params =
                    json!({"cwd":self.folder,"approvalPolicy":"on-request","sandbox":"read-only"});
                let method = if self.session.is_empty() {
                    "thread/start"
                } else {
                    params["threadId"] = json!(self.session);
                    "thread/resume"
                };
                self.call(Request::Open, method, params);
            }
            Request::Open => {
                if result["cwd"].as_str().is_some_and(|dir| dir != self.folder) {
                    return Err("Codex returned a different working folder.");
                }
                self.ready(string(&result["thread"]["id"]))?;
                for turn in items(&result["thread"]["turns"]) {
                    for item in items(&turn["items"]) {
                        match item["type"].as_str() {
                            Some("agentMessage") => self.message(false, &item["text"]),
                            Some("userMessage") => {
                                for part in items(&item["content"]) {
                                    self.message(true, &part["text"]);
                                }
                            }
                            _ => (),
                        }
                    }
                }
                self.choices.push(Choice {
                    key: "model".into(),
                    label: "Model".into(),
                    current: string(&result["model"]),
                    values: vec![],
                });
                self.choices.push(Choice {
                    key: "effort".into(),
                    label: "Effort".into(),
                    current: string(&result["reasoningEffort"]),
                    values: vec![],
                });
                self.call(Request::Models, "model/list", json!({"limit":100}));
            }
            Request::Models => {
                self.models = items(&result["data"]).take(100).cloned().collect();
                self.choices[0].values = self
                    .models
                    .iter()
                    .map(|model| (string(&model["model"]), string(&model["displayName"])))
                    .collect();
                self.efforts();
            }
            Request::Prompt => {
                let id = result["turn"]["id"]
                    .as_str()
                    .filter(|id| !id.is_empty())
                    .ok_or(BAD)?;
                let completion = self
                    .early_completions
                    .drain(..)
                    .find_map(|(turn, label)| (turn == id).then_some(label));
                self.turn = Some(id.to_owned());
                if let Some(label) = completion {
                    self.finish(label);
                } else if self.phase == Phase::Cancelling {
                    self.interrupt();
                }
            }
            Request::Interrupt => (),
            Request::Configure => return Err(BAD),
        }
        Ok(())
    }

    fn efforts(&mut self) {
        let model = &self.choices[0].current;
        let mut values = vec![];
        if let Some(info) = self.models.iter().find(|m| m["model"] == *model) {
            values = items(&info["supportedReasoningEfforts"])
                .filter_map(|e| {
                    let key = e["reasoningEffort"].as_str()?;
                    Some((key.to_owned(), key.to_owned()))
                })
                .collect();
            if !values.iter().any(|(v, _)| *v == self.choices[1].current) {
                self.choices[1].current = string(&info["defaultReasoningEffort"]);
            }
        }
        self.choices[1].values = values;
        self.events.push(Event::Choices(self.choices.clone()));
    }

    pub(super) fn codex_select(&mut self, key: &str, value: &str) {
        if let Some(choice) = self.choices.iter_mut().find(|c| c.key == key) {
            value.clone_into(&mut choice.current);
            self.efforts();
        }
    }

    pub(super) fn codex_prompt(&mut self, text: &str) {
        let mut params = json!({"threadId":self.session,"input":[{"type":"text","text":text}]});
        for choice in &self.choices {
            if !choice.current.is_empty() {
                params[&choice.key] = json!(choice.current);
            }
        }
        self.call(Request::Prompt, "turn/start", params);
    }

    pub(super) fn interrupt(&mut self) {
        if let Some(turn) = &self.turn {
            self.call(
                Request::Interrupt,
                "turn/interrupt",
                json!({"threadId":self.session,"turnId":turn}),
            );
        }
    }

    pub(super) fn codex_update(&mut self, method: &str, p: &Value) {
        if p["threadId"] != self.session
            || !matches!(self.phase, Phase::Running | Phase::Cancelling)
            || self
                .turn
                .as_ref()
                .is_some_and(|t| p["turnId"].as_str().is_some_and(|id| id != t))
        {
            return;
        }
        match method {
            "item/agentMessage/delta" => {
                self.streamed = Some(string(&p["itemId"]));
                self.message(false, &p["delta"]);
            }
            "item/started" | "item/completed" => self.codex_item(method, p),
            "turn/completed" => {
                let Some(id) = p["turn"]["id"].as_str().filter(|id| !id.is_empty()) else {
                    return;
                };
                let label = match p["turn"]["status"].as_str() {
                    Some("completed") => "Complete",
                    Some("interrupted") => "Stopped",
                    _ => "Turn failed. Check sign-in and model access.",
                };
                if self.turn.as_deref() == Some(id) {
                    self.finish(label);
                } else if self.turn.is_none() && id.len() <= 1024 {
                    // A fast turn may complete before the start response identifies it.
                    // Keep only recent IDs and terminal statuses, never payloads.
                    if self.early_completions.len() == 8 {
                        self.early_completions.remove(0);
                    }
                    self.early_completions.push((id.to_owned(), label));
                }
            }
            "serverRequest/resolved" => self.resolved(&p["requestId"]),
            _ => (),
        }
    }

    fn codex_item(&mut self, method: &str, params: &Value) {
        let item = &params["item"];
        let id = string(&item["id"]);
        self.actions.remove(&id);
        let complete = method == "item/completed";
        let title = match item["type"].as_str() {
            Some("agentMessage") if complete => {
                if self.streamed.as_ref() != Some(&id) {
                    self.message(false, &item["text"]);
                }
                return;
            }
            Some("commandExecution") => string(&item["command"]),
            Some("fileChange") => format!(
                "Edit {}",
                items(&item["changes"])
                    .take(8)
                    .map(|c| string(&c["path"]))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Some("mcpToolCall" | "dynamicToolCall") => string(&item["tool"]),
            Some("webSearch") => format!("Search · {}", string(&item["query"])),
            _ => return,
        };
        // App Server approval requests may refer to an item by ID alone.
        // Retain the proposed command or patch only for the active turn.
        if !complete
            && self
                .turn
                .as_ref()
                .is_some_and(|turn| params["turnId"] == *turn)
            && !id.is_empty()
            && self.actions.len() < 8
            && id.len() <= 512
        {
            let detail = match item["type"].as_str() {
                Some("fileChange") => Some(json!({"changes":item["changes"]})),
                Some("commandExecution") => {
                    Some(json!({"command":item["command"],"cwd":item["cwd"]}))
                }
                _ => None,
            };
            if let Some(action) = detail
                && action.to_string().len() <= 32 * 1024
            {
                self.actions.insert(id.clone(), action);
            }
        }
        let state = item["status"]
            .as_str()
            .unwrap_or(if complete { "completed" } else { "in_progress" })
            .to_owned();
        self.events.push(Event::Tool { id, title, state });
    }
}
