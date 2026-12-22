use magenta_core::{ChatBackend, ProviderErrorKind};

use crate::{ErrorPresentation, ErrorSeverity};

pub const fn label(backend: ChatBackend) -> &'static str {
    match backend {
        ChatBackend::OpenAi => "OpenAI · ChatGPT",
        ChatBackend::Anthropic => "Anthropic · Cloud",
        ChatBackend::Ollama => "Ollama · Local",
        ChatBackend::Disabled => "Generation disabled",
    }
}

pub const fn description(backend: ChatBackend) -> &'static str {
    match backend {
        ChatBackend::OpenAi => "ChatGPT sign-in, images, project tools and reviewed edits.",
        ChatBackend::Anthropic => {
            "Preview · Sends chats and supported images to Anthropic. Set ANTHROPIC_API_KEY before launch. API usage may incur charges. Project tools are unavailable."
        }
        ChatBackend::Ollama => {
            "Preview · Text only on 127.0.0.1:11434. Start Ollama with OLLAMA_NO_CLOUD=1 and install a local chat model. Images and project tools are unavailable."
        }
        ChatBackend::Disabled => "Check the provider in Settings and restart Magenta.",
    }
}

pub const DIFFERENT_PROVIDER: ErrorPresentation = ErrorPresentation {
    title: "Saved with a different provider",
    message: "Choose the original provider in Settings and restart, or reuse a question in a fresh tab.",
    severity: ErrorSeverity::Warning,
    code: "MAG-PROVIDER-MISMATCH",
};

pub const fn catalog_error(backend: ChatBackend, kind: ProviderErrorKind) -> ErrorPresentation {
    let (title, message) = match backend {
        ChatBackend::Disabled => (
            "Check provider settings",
            "The provider setting could not be read. Check settings.toml and select a provider before restarting.",
        ),
        ChatBackend::Ollama => (
            "Local models unavailable",
            "Check that Ollama is running locally with OLLAMA_NO_CLOUD=1 and has an installed chat model. Then reload models.",
        ),
        ChatBackend::Anthropic
            if matches!(
                kind,
                ProviderErrorKind::AuthenticationRequired | ProviderErrorKind::PermissionDenied
            ) =>
        {
            (
                "Check your Anthropic API key",
                "Set ANTHROPIC_API_KEY for this app with access to Claude models, then restart Magenta.",
            )
        }
        _ => return crate::provider_error_presentation(kind),
    };
    ErrorPresentation {
        title,
        message,
        severity: ErrorSeverity::Warning,
        code: "MAG-PROVIDER-SETUP",
    }
}
