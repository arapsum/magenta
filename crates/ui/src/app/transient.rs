//! A plain text reply held only by an open comparison or temporary chat.
use crate::components::MessageMarkdown;
use gpui_kit::{App, Task};
use magenta_core::{FinishReason, GenerationEvent, ProviderError, TokenUsage};

pub(super) struct Answer {
    pub(super) model: String,
    pub(super) text: String,
    pub(super) formatted: Option<MessageMarkdown>,
    pub(super) usage: Option<TokenUsage>,
    pub(super) status: Status,
    pub(super) task: Option<Task<()>>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Status {
    Waiting,
    Streaming,
    Complete,
    Interrupted(&'static str),
}

impl Status {
    pub(super) const fn label(&self) -> &'static str {
        match self {
            Self::Waiting => "Waiting for response…",
            Self::Streaming => "Responding…",
            Self::Complete => "Complete",
            Self::Interrupted(reason) => reason,
        }
    }
}

impl Answer {
    pub(super) const fn new(model: String, task: Task<()>) -> Self {
        Self {
            model,
            text: String::new(),
            formatted: None,
            usage: None,
            status: Status::Waiting,
            task: Some(task),
        }
    }

    pub(super) fn accept(
        &mut self,
        event: Option<Result<GenerationEvent, ProviderError>>,
        cx: &mut App,
    ) -> bool {
        if self.task.is_none() {
            return false;
        }
        self.status = match event {
            Some(Ok(
                GenerationEvent::TextDelta(text)
                | GenerationEvent::TextDeltaWithPhase { delta: text, .. },
            )) => {
                if self.text.len().saturating_add(text.len()) > 1024 * 1024 {
                    Status::Interrupted("Stopped at the 1 MiB reply limit.")
                } else {
                    if !text.is_empty() {
                        self.formatted
                            .get_or_insert_with(|| MessageMarkdown::new("", cx))
                            .append(&text, cx);
                        self.text.push_str(&text);
                    }
                    self.status = Status::Streaming;
                    return true;
                }
            }
            Some(Ok(GenerationEvent::Completed(outcome))) => {
                self.usage = outcome.usage;
                if let Some(body) = &self.formatted {
                    body.finish(&self.text, cx);
                }
                match outcome.finish_reason {
                    FinishReason::Stop if !self.text.trim().is_empty() => Status::Complete,
                    FinishReason::Length => Status::Interrupted("Output limit reached"),
                    FinishReason::ContentFilter => Status::Interrupted("Response filtered"),
                    _ => Status::Interrupted("Incomplete response"),
                }
            }
            Some(Err(error)) => {
                Status::Interrupted(crate::provider_error_presentation(error.kind).message)
            }
            None => Status::Interrupted("Connection ended before the answer finished."),
            _ => return true,
        };
        self.task = None;
        false
    }

    pub(super) fn stop(&mut self) {
        if self.task.take().is_some() {
            self.status = Status::Interrupted("Stopped");
        }
    }
}
