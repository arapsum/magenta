use std::sync::{Arc, Mutex};

use async_channel::{Receiver, Sender};
use magenta_core::{
    AgentOwnerQuestion, AgentRunEvent, AgentRunStream, AgentToolCall, AgentToolOutput,
};

use super::{MAX_AGENT_ROUNDS, MAX_AGENT_TOOL_CALLS, tool::rejected_output};

#[cfg(test)]
#[path = "../../test/agent/questions.rs"]
mod tests;

pub(super) const ASK_OWNER: &str = "ask_owner";
const MAX_QUESTION_BYTES: usize = 2_048;

#[derive(Clone, Default)]
pub(super) struct OwnerQuestions {
    pending: Arc<Mutex<Option<PendingReply>>>,
}

struct PendingReply {
    question: usize,
    sender: Sender<String>,
}

impl OwnerQuestions {
    fn open(&self, question: usize) -> Receiver<String> {
        let (sender, receiver) = async_channel::bounded(1);
        *self.pending.lock().expect("owner question lock") =
            Some(PendingReply { question, sender });
        receiver
    }

    pub(super) fn reply(&self, question: usize, reply: &str) -> bool {
        if !AgentOwnerQuestion::accepts_reply(reply) {
            return false;
        }
        let pending = self
            .pending
            .lock()
            .expect("owner question lock")
            .take_if(|pending| pending.question == question);
        pending.is_some_and(|pending| pending.sender.try_send(reply.to_owned()).is_ok())
    }

    pub(super) fn execute(
        self,
        calls: Vec<AgentToolCall>,
        round: usize,
        tool_calls: usize,
    ) -> AgentRunStream {
        Box::pin(async_stream::try_stream! {
            let [call] = calls.as_slice() else {
                for call in calls {
                    yield AgentRunEvent::ToolResult(rejected_output(
                        &call.id,
                        "ask_owner must be called alone. Issue one question before requesting other tools.",
                    ));
                }
                return;
            };
            let Some(prompt) = parse_question(&call.arguments) else {
                yield AgentRunEvent::ToolResult(rejected_output(
                    &call.id,
                    "ask_owner requires a question with 1 to 2048 bytes of text.",
                ));
                return;
            };

            let receiver = self.open(round);
            yield AgentRunEvent::OwnerQuestion(AgentOwnerQuestion {
                id: round,
                tool_call_id: call.id.clone(),
                prompt,
                remaining_rounds: MAX_AGENT_ROUNDS - round,
                remaining_tool_calls: MAX_AGENT_TOOL_CALLS - tool_calls,
            });
            let result = receiver.recv().await.map_or_else(
                |_| rejected_output(&call.id, "The owner reply is unavailable."),
                |reply| AgentToolOutput {
                    call_id: call.id.clone(),
                    output: reply,
                    is_error: false,
                },
            );
            yield AgentRunEvent::ToolResult(result);
        })
    }
}

fn parse_question(arguments: &str) -> Option<String> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Args {
        question: String,
    }

    let Args { question } = serde_json::from_str(arguments).ok()?;
    let question = question.trim();
    (!question.is_empty() && question.len() <= MAX_QUESTION_BYTES).then(|| question.to_owned())
}
