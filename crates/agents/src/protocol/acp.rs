use super::{BAD, Phase, Protocol, Request, Result, items, string};
use crate::{Choice, Event};
use serde_json::{Value, json};

impl Protocol {
    pub(super) fn acp_result(&mut self, request: Request, result: &Value) -> Result {
        match request {
            Request::Initialize => {
                if result["protocolVersion"] != 1 {
                    return Err(BAD);
                }
                self.resumable = result["agentCapabilities"]["loadSession"] == true;
                self.version = string(&result["agentInfo"]["version"]);
                let mut params = json!({"cwd":self.folder,"mcpServers":[]});
                let method = if self.session.is_empty() {
                    "session/new"
                } else {
                    if !self.resumable {
                        return Err("This agent no longer supports loading sessions.");
                    }
                    params["sessionId"] = json!(self.session);
                    "session/load"
                };
                self.call(Request::Open, method, params);
            }
            Request::Open => {
                let session = result["sessionId"]
                    .as_str()
                    .unwrap_or(&self.session)
                    .to_owned();
                self.ready(session)?;
                self.acp_choices(result);
            }
            Request::Prompt => self.finish(match result["stopReason"].as_str() {
                Some("cancelled") => "Stopped",
                Some("max_tokens" | "max_turn_requests") => "Limit reached",
                Some("refusal") => "Declined",
                Some("end_turn") => "Complete",
                _ if self.phase == Phase::Cancelling => "Stopped",
                _ => "Turn ended",
            }),
            Request::Configure => {
                if let Some((key, value)) = self.selection.take()
                    && let Some(choice) = self.choices.iter_mut().find(|c| c.key == key)
                {
                    choice.current = value;
                }
                self.deadline = None;
                self.acp_choices(result);
            }
            _ => return Err(BAD),
        }
        Ok(())
    }

    pub(super) fn acp_update(&mut self, update: &Value) {
        match update["sessionUpdate"].as_str().unwrap_or_default() {
            kind @ ("agent_message_chunk" | "user_message_chunk")
                if update["content"]["type"] == "text" =>
            {
                self.message(kind == "user_message_chunk", &update["content"]["text"]);
            }
            "tool_call" | "tool_call_update" => {
                let id = string(&update["toolCallId"]);
                let title = string(&update["title"]);
                let state = string(&update["status"]);
                self.events.push(Event::Tool { id, title, state });
            }
            "plan" => {
                for (i, entry) in items(&update["entries"]).take(64).enumerate() {
                    self.events.push(Event::Tool {
                        id: format!("plan-{i}"),
                        title: string(&entry["content"]),
                        state: string(&entry["status"]),
                    });
                }
            }
            "config_option_update" => self.acp_choices(update),
            "current_mode_update" => {
                if let Some(choice) = self.choices.iter_mut().find(|c| c.key == "legacy:mode") {
                    choice.current = string(&update["currentModeId"]);
                    self.events.push(Event::Choices(self.choices.clone()));
                }
            }
            _ => (),
        }
    }

    fn acp_choices(&mut self, data: &Value) {
        if data["configOptions"].is_array() {
            self.choices = items(&data["configOptions"])
                .filter_map(choice)
                .take(8)
                .collect();
        } else if data["models"].is_object() || data["modes"].is_object() {
            self.choices.clear();
            for (field, name, available, current, id) in [
                (
                    "models",
                    "Model",
                    "availableModels",
                    "currentModelId",
                    "modelId",
                ),
                ("modes", "Mode", "availableModes", "currentModeId", "id"),
            ] {
                let group = &data[field];
                let values: Vec<_> = items(&group[available])
                    .take(256)
                    .map(|v| (string(&v[id]), string(&v["name"])))
                    .collect();
                if !values.is_empty() {
                    self.choices.push(Choice {
                        key: format!("legacy:{}", name.to_lowercase()),
                        label: name.into(),
                        current: string(&group[current]),
                        values,
                    });
                }
            }
        }
        self.events.push(Event::Choices(self.choices.clone()));
    }

    pub(super) fn acp_select(&mut self, key: &str, value: &str) {
        let (method, params) = match key {
            "legacy:model" => (
                "session/set_model",
                json!({"sessionId":self.session,"modelId":value}),
            ),
            "legacy:mode" => (
                "session/set_mode",
                json!({"sessionId":self.session,"modeId":value}),
            ),
            _ => (
                "session/set_config_option",
                json!({"sessionId":self.session,"configId":key,"value":value}),
            ),
        };
        self.selection = Some((key.to_owned(), value.to_owned()));
        self.call(Request::Configure, method, params);
    }
}

fn choice(config: &Value) -> Option<Choice> {
    if config["type"] != "select" {
        return None;
    }
    let mut values = vec![];
    for value in items(&config["options"]) {
        let options = if value["options"].is_array() {
            &value["options"]
        } else {
            value
        };
        if options.is_array() {
            values.extend(
                items(options)
                    .take(256 - values.len())
                    .map(|v| (string(&v["value"]), string(&v["name"]))),
            );
        } else if let Some(key) = options["value"].as_str() {
            values.push((key.to_owned(), string(&options["name"])));
        }
        if values.len() >= 256 {
            break;
        }
    }
    (!values.is_empty()).then_some(Choice {
        key: config["id"].as_str()?.to_owned(),
        label: string(&config["name"]),
        current: string(&config["currentValue"]),
        values,
    })
}
