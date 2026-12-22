//! Bind every port to one destination for the lifetime of the application.
use std::sync::Arc;

use futures_util::stream;
use magenta_core::{
    AgentProvider, AgentProviderStream, AgentRequest, AgentResumeRequest, AuthenticationFuture,
    AuthorizationSession, ChatBackend, ChatProvider, CommandCatalog, GenerationRequest,
    GenerationStream, ModelCatalog, ModelCatalogFuture, ProviderAccount, ProviderAuthenticator,
    ProviderError, ProviderErrorKind, ProviderId, StaticCommandCatalog,
};
use magenta_providers::{AnthropicProvider, OllamaProvider, OpenAiProvider};

pub struct Ports {
    pub chat: Arc<dyn ChatProvider>,
    pub agent: Arc<dyn AgentProvider>,
    pub auth: Arc<dyn ProviderAuthenticator>,
    pub commands: Arc<dyn CommandCatalog>,
    pub models: Arc<dyn ModelCatalog>,
}

impl Ports {
    pub fn new(backend: ChatBackend) -> Self {
        let preview = Arc::new(Preview(backend));
        match backend {
            ChatBackend::OpenAi => {
                let provider = Arc::new(OpenAiProvider::new());
                Self {
                    chat: Arc::new(BoundChat(backend, provider.clone())),
                    agent: provider.clone(),
                    auth: provider.clone(),
                    commands: provider.clone(),
                    models: provider,
                }
            }
            ChatBackend::Anthropic => {
                let key = std::env::var("ANTHROPIC_API_KEY").unwrap_or_default();
                if key.trim().is_empty() {
                    return Self::unavailable(preview);
                }
                Self::preview(preview, Arc::new(AnthropicProvider::new(key)))
            }
            ChatBackend::Ollama => Self::preview(preview, Arc::new(OllamaProvider::new())),
            ChatBackend::Disabled => Self::unavailable(preview),
        }
    }

    fn preview<T: ChatProvider + ModelCatalog + CommandCatalog + 'static>(
        preview: Arc<Preview>,
        provider: Arc<T>,
    ) -> Self {
        Self {
            chat: Arc::new(BoundChat(preview.0, provider.clone())),
            agent: preview.clone(),
            auth: preview,
            commands: provider.clone(),
            models: provider,
        }
    }

    fn unavailable(preview: Arc<Preview>) -> Self {
        Self {
            chat: preview.clone(),
            agent: preview.clone(),
            auth: preview.clone(),
            commands: Arc::new(StaticCommandCatalog::default()),
            models: preview,
        }
    }
}

// A persisted request may refer to a different backend, including on retry.
// Refuse it at the last boundary even if a caller bypasses the desktop controls.
struct BoundChat(ChatBackend, Arc<dyn ChatProvider>);

impl ChatProvider for BoundChat {
    fn stream(&self, request: GenerationRequest) -> GenerationStream {
        if !self.0.matches(&request.generation.provider)
            || (!self.0.accepts_images()
                && request.messages.iter().any(|m| !m.attachments.is_empty()))
        {
            let error = ProviderError::with_kind(
                ProviderId::new(self.0.as_str()),
                ProviderErrorKind::InvalidRequest,
                std::io::Error::other("request is incompatible with the active provider"),
            );
            return Box::pin(stream::once(async { Err(error) }));
        }
        self.1.stream(request)
    }
}

/// Keep the review coordinator available for pending edits even in chat-only
/// sessions. A preview can never authenticate with or invoke another provider.
struct Preview(ChatBackend);

impl Preview {
    fn unavailable(&self) -> ProviderError {
        ProviderError::with_kind(
            ProviderId::new(self.0.as_str()),
            ProviderErrorKind::AuthenticationRequired,
            std::io::Error::other("provider operation unavailable for this session"),
        )
    }
}

impl ProviderAuthenticator for Preview {
    fn restore(&self) -> AuthenticationFuture<Option<ProviderAccount>> {
        let name = match self.0 {
            ChatBackend::Anthropic => "Anthropic",
            ChatBackend::Ollama => "Ollama",
            _ => "Provider disabled",
        };
        let account = ProviderAccount {
            provider: ProviderId::new(self.0.as_str()),
            name: Some(name.to_owned()),
            email: None,
            plan: None,
        };
        Box::pin(async move { Ok(Some(account)) })
    }

    fn begin_login(&self) -> AuthenticationFuture<AuthorizationSession> {
        Box::pin(std::future::ready(Err(self.unavailable())))
    }

    fn sign_out(&self) -> AuthenticationFuture<()> {
        Box::pin(std::future::ready(Err(self.unavailable())))
    }
}

impl ModelCatalog for Preview {
    fn models(&self) -> ModelCatalogFuture {
        Box::pin(std::future::ready(Err(self.unavailable())))
    }
}

impl ChatProvider for Preview {
    fn stream(&self, _: GenerationRequest) -> GenerationStream {
        Box::pin(stream::once(std::future::ready(Err(self.unavailable()))))
    }
}

impl AgentProvider for Preview {
    fn start(&self, _: AgentRequest) -> AgentProviderStream {
        Box::pin(stream::once(std::future::ready(Err(self.unavailable()))))
    }

    fn resume(&self, _: AgentResumeRequest) -> AgentProviderStream {
        Box::pin(stream::once(std::future::ready(Err(self.unavailable()))))
    }
}

#[cfg(test)]
#[path = "../test/backends.rs"]
mod tests;
