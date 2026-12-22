use super::*;
use futures_util::{FutureExt as _, StreamExt as _};
use magenta_core::{EffortLevel, GenerationConfig, ModelId};

struct UnexpectedRequest;

impl ChatProvider for UnexpectedRequest {
    fn stream(&self, _: GenerationRequest) -> GenerationStream {
        unreachable!("a mismatched request must never reach the selected provider")
    }
}

#[test]
fn a_saved_request_cannot_cross_the_process_destination() {
    let destinations = [
        ChatBackend::OpenAi,
        ChatBackend::Anthropic,
        ChatBackend::Ollama,
    ];
    for active in destinations {
        let chat = BoundChat(active, Arc::new(UnexpectedRequest));
        for saved in destinations.into_iter().filter(|saved| *saved != active) {
            let mut stream = chat.stream(GenerationRequest {
                generation: GenerationConfig::new(
                    ProviderId::new(saved.as_str()),
                    ModelId::new("same-name"),
                    EffortLevel::None,
                ),
                messages: Vec::new(),
                instructions: None,
            });
            let error = stream.next().now_or_never().unwrap().unwrap().unwrap_err();
            assert_eq!(error.kind, ProviderErrorKind::InvalidRequest);
            assert!(stream.next().now_or_never().unwrap().is_none());
        }
    }
}

#[test]
fn unavailable_previews_have_no_sign_in_or_fallback_catalog() {
    for backend in [ChatBackend::Anthropic, ChatBackend::Disabled] {
        let ports = Ports::unavailable(Arc::new(Preview(backend)));
        let session = ports
            .auth
            .restore()
            .now_or_never()
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(session.provider, ProviderId::new(backend.as_str()));
        assert!(ports.auth.begin_login().now_or_never().unwrap().is_err());
        assert!(ports.auth.sign_out().now_or_never().unwrap().is_err());
        assert!(ports.models.models().now_or_never().unwrap().is_err());
    }
}
