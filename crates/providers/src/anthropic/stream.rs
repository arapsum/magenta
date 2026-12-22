use futures_util::io::BufReader;
use http_client::AsyncBody;
use magenta_core::{
    FinishReason, GenerationEvent, GenerationOutcome, GenerationStream, ProviderError,
    ProviderErrorKind, TokenUsage,
};
use serde::Deserialize;

use crate::{
    openai::EventDecoder,
    preview::{MAX_STREAM_LINE_BYTES, PreviewHttp},
};

pub(super) fn decode(http: PreviewHttp, body: AsyncBody) -> GenerationStream {
    Box::pin(async_stream::try_stream! {
        let mut body = BufReader::new(body);
        let mut line = Vec::new();
        let mut decoder = EventDecoder::default();
        let mut state = StreamState::default();
        loop {
            let has_line = http.read_line(&mut body, &mut line).await?;
            let frame = if has_line {
                let line = std::str::from_utf8(&line).map_err(|_| {
                    http.error(ProviderErrorKind::Protocol, "the Claude stream returned invalid text encoding")
                })?;
                decoder.push_line(line)
            } else {
                decoder.finish()
            };
            if decoder.buffered_len() > MAX_STREAM_LINE_BYTES {
                Err(http.error(ProviderErrorKind::Protocol, "the Claude event exceeded the size limit"))?;
            }
            if let Some(frame) = frame {
                let event = http.parse(frame.data.as_bytes())?;
                if let Some(output) = state.observe(event, &http)? {
                    let completed = matches!(output, GenerationEvent::Completed(_));
                    yield output;
                    if completed {
                        return;
                    }
                }
            }
            if !has_line {
                break;
            }
        }
        Err(http.incomplete())?;
    })
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Event {
    MessageStart {
        message: Start,
    },
    ContentBlockStart {
        content_block: Text,
    },
    ContentBlockDelta {
        delta: Text,
    },
    MessageDelta {
        delta: Delta,
        usage: Option<Usage>,
    },
    MessageStop,
    Error {
        error: StreamError,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
struct Start {
    usage: Option<Usage>,
}

#[derive(Deserialize)]
struct Text {
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

#[derive(Deserialize)]
struct Delta {
    stop_reason: Option<String>,
}

#[derive(Default, Deserialize)]
struct Usage {
    #[serde(rename = "input_tokens")]
    input: Option<u64>,
    #[serde(rename = "output_tokens")]
    output: Option<u64>,
    #[serde(rename = "cache_creation_input_tokens")]
    cache_created: Option<u64>,
    #[serde(rename = "cache_read_input_tokens")]
    cache_read: Option<u64>,
}

#[derive(Deserialize)]
struct StreamError {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Default)]
struct StreamState {
    started: bool,
    finish_reason: Option<FinishReason>,
    usage: Usage,
}

impl StreamState {
    fn observe(
        &mut self,
        event: Event,
        http: &PreviewHttp,
    ) -> Result<Option<GenerationEvent>, ProviderError> {
        let output = match event {
            Event::Error { error } => {
                return Err(http.error(error.kind(), "Claude reported a streaming error"));
            }
            Event::Other => None,
            Event::MessageStart { message } if !self.started => {
                self.started = true;
                self.usage.update(message.usage);
                Some(GenerationEvent::Started)
            }
            Event::MessageStart { .. } => {
                return Err(http.error(
                    ProviderErrorKind::Protocol,
                    "Claude sent a duplicate message start",
                ));
            }
            _ if !self.started => {
                return Err(http.error(
                    ProviderErrorKind::Protocol,
                    "Claude sent message data before the stream started",
                ));
            }
            Event::ContentBlockStart { content_block } => content_block.delta("text"),
            Event::ContentBlockDelta { delta } => delta.delta("text_delta"),
            Event::MessageDelta { delta, usage } => {
                self.usage.update(usage);
                if let Some(reason) = delta.stop_reason {
                    self.finish_reason = Some(finish_reason(&reason));
                }
                None
            }
            Event::MessageStop => {
                let reason = self.finish_reason.take().ok_or_else(|| http.incomplete())?;
                Some(GenerationEvent::Completed(GenerationOutcome::new(
                    reason,
                    self.usage.tokens(),
                )))
            }
        };
        Ok(output)
    }
}

impl Text {
    fn delta(self, kind: &str) -> Option<GenerationEvent> {
        if self.kind != kind {
            return None;
        }
        self.text
            .filter(|text| !text.is_empty())
            .map(GenerationEvent::TextDelta)
    }
}

impl Usage {
    fn update(&mut self, usage: Option<Self>) {
        if let Some(usage) = usage {
            self.input = usage.input.or(self.input);
            self.output = usage.output.or(self.output);
            self.cache_created = usage.cache_created.or(self.cache_created);
            self.cache_read = usage.cache_read.or(self.cache_read);
        }
    }

    fn tokens(&self) -> Option<TokenUsage> {
        Some(TokenUsage {
            input_tokens: self
                .input?
                .saturating_add(self.cache_created.unwrap_or(0))
                .saturating_add(self.cache_read.unwrap_or(0)),
            output_tokens: self.output?,
        })
    }
}

impl StreamError {
    fn kind(&self) -> ProviderErrorKind {
        match self.kind.as_str() {
            "overloaded_error" | "api_error" => ProviderErrorKind::ServiceUnavailable,
            "rate_limit_error" => ProviderErrorKind::RateLimited,
            "authentication_error" => ProviderErrorKind::AuthenticationRequired,
            "permission_error" => ProviderErrorKind::PermissionDenied,
            "invalid_request_error" | "not_found_error" | "request_too_large" => {
                ProviderErrorKind::InvalidRequest
            }
            _ => ProviderErrorKind::Protocol,
        }
    }
}

fn finish_reason(reason: &str) -> FinishReason {
    match reason {
        "end_turn" | "stop_sequence" => FinishReason::Stop,
        "max_tokens" | "model_context_window_exceeded" => FinishReason::Length,
        "refusal" => FinishReason::ContentFilter,
        "tool_use" => FinishReason::ToolUse,
        _ => FinishReason::Other("unknown Claude stop reason".to_owned()),
    }
}
