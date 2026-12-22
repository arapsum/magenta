//! Provider adapters for Magenta's chat, agent, account, and model contracts.
//!
//! [`OpenAiProvider`] implements `ChatGPT` browser authentication, model discovery,
//! chat streaming, and agent protocol continuations. [`DemoProvider`] supplies
//! deterministic chat streams for tests. HTTP payloads and credential handling
//! stay here; conversation persistence and tool execution belong to callers.

mod anthropic;
#[cfg(test)]
#[path = "../test/contract.rs"]
mod contract;
mod demo;
mod ollama;
mod openai;
mod preview;

pub use anthropic::AnthropicProvider;
pub use demo::DemoProvider;
pub use ollama::OllamaProvider;
pub use openai::OpenAiProvider;
