use futures_util::io::BufReader;
use http_client::AsyncBody;
use magenta_core::{
    FinishReason, GenerationEvent, GenerationOutcome, GenerationStream, ProviderErrorKind,
    TokenUsage,
};
use serde::Deserialize;

use super::{PreviewHttp, Remote, local_name};

pub(super) fn decode(http: PreviewHttp, body: AsyncBody, model: String) -> GenerationStream {
    Box::pin(async_stream::try_stream! {
        let mut body = BufReader::new(body);
        let mut line = Vec::new();
        yield GenerationEvent::Started;
        while http.read_line(&mut body, &mut line).await? {
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let frame: Frame = http.parse(&line)?;
            if frame.remote.is_remote() || frame.model.as_deref().is_some_and(|actual| {
                !local_name(actual) || !same_model(actual, &model)
            }) {
                Err(http.error(ProviderErrorKind::Protocol, "Ollama returned a response from a different model"))?;
            }
            if frame.error.is_some() {
                Err(http.error(ProviderErrorKind::ServiceUnavailable, "the local model reported a streaming error"))?;
            }
            if let Some(message) = frame.message {
                if !message.tool_calls.is_empty() {
                    Err(http.error(ProviderErrorKind::Protocol, "the local model requested an unavailable tool"))?;
                }
                if !message.content.is_empty() {
                    yield GenerationEvent::TextDelta(message.content);
                }
            }
            if frame.done {
                let reason = match frame.done_reason.as_deref() {
                    Some("stop") => FinishReason::Stop,
                    Some("length") => FinishReason::Length,
                    _ => FinishReason::Other("unknown Ollama stop reason".to_owned()),
                };
                let usage = frame.prompt_eval_count.zip(frame.eval_count)
                    .map(|(input_tokens, output_tokens)| TokenUsage { input_tokens, output_tokens });
                yield GenerationEvent::Completed(GenerationOutcome::new(reason, usage));
                return;
            }
        }
        Err(http.incomplete())?;
    })
}

fn same_model(left: &str, right: &str) -> bool {
    left.strip_suffix(":latest")
        .unwrap_or(left)
        .eq_ignore_ascii_case(right.strip_suffix(":latest").unwrap_or(right))
}

#[derive(Deserialize)]
struct Frame {
    model: Option<String>,
    #[serde(flatten)]
    remote: Remote,
    error: Option<String>,
    message: Option<ChatMessage>,
    #[serde(default)]
    done: bool,
    done_reason: Option<String>,
    prompt_eval_count: Option<u64>,
    eval_count: Option<u64>,
}

#[derive(Deserialize)]
struct ChatMessage {
    #[serde(default)]
    content: String,
    #[serde(default)]
    tool_calls: Vec<serde_json::Value>,
}
