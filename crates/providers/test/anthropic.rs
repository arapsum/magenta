use futures_util::io::AsyncReadExt as _;
use futures_util::{StreamExt as _, TryStreamExt as _};
use http_client::{AsyncBody, FakeHttpClient, Response};
use magenta_core::{
    Attachment, ConversationMode, EffortLevel, FinishReason, GenerationLimits,
    ProviderErrorDiagnostic, TokenUsage,
};
use serde_json::{Value, json};

use super::*;
use crate::contract::{assert_failure_contract, assert_success_contract, request};

const MODEL: &str = "claude-preview-test";
const SSE: &str = concat!(
    ":keep alive\r\n\r\n",
    "event: message_start\r\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":11,\"cache_read_input_tokens\":4,\"output_tokens\":1}}}\r\n\r\n",
    "data: {\"type\":\"content_block_start\",\"content_block\":{\"type\":\"text\",\"text\":\"Hello \"}}\n\n",
    "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"🌍\"}}\n\n",
    "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":5}}\n\n",
    "data: {\"type\":\"message_stop\"}\n\n",
);

fn model(id: &str, images: bool) -> Value {
    json!({
        "id": id,
        "display_name": "Fixture Claude",
        "max_input_tokens": 200_000,
        "max_tokens": 32_000,
        "capabilities": {"image_input": {"supported": images}},
    })
}

#[test]
fn anthropic_streams_messages_with_managed_images_and_usage() {
    let client = FakeHttpClient::create(|incoming| async move {
        assert_eq!(incoming.uri().host(), Some("api.anthropic.com"));
        assert_eq!(incoming.uri().scheme_str(), Some("https"));
        assert_eq!(incoming.headers()["x-api-key"], "fixture-token");
        assert_eq!(incoming.headers()["anthropic-version"], API_VERSION);
        let body = match incoming.uri().path() {
            "/v1/models/claude-preview-test" => model(MODEL, true).to_string(),
            "/v1/messages" => {
                assert_eq!(incoming.headers()["accept"], "text/event-stream");
                let mut payload = Vec::new();
                incoming
                    .into_body()
                    .read_to_end(&mut payload)
                    .await
                    .unwrap();
                let payload: Value = serde_json::from_slice(&payload).unwrap();
                assert_eq!(payload["model"], MODEL);
                assert_eq!(payload["system"], "Answer in one sentence");
                assert_eq!(payload["stream"], true);
                assert_eq!(payload["max_tokens"], 8_192);
                assert_eq!(payload["messages"][0]["role"], "user");
                assert_eq!(
                    payload["messages"][0]["content"][0]["text"],
                    "Explain this image"
                );
                assert_eq!(
                    payload["messages"][0]["content"][1]["source"],
                    json!({
                        "type": "base64", "media_type": "image/png", "data": "iVBORw0KGgo=",
                    })
                );
                SSE.to_owned()
            }
            path => panic!("unexpected Claude endpoint {path}"),
        };
        Ok(Response::new(AsyncBody::from(body)))
    });
    let provider = fixture(client);
    let mut request = request(ID, MODEL, "Explain this image");
    let image = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(image.path(), b"\x89PNG\r\n\x1a\n").unwrap();
    request.messages[0].attachments.push(Attachment {
        name: "fixture.png".to_owned(),
        path: image.path().to_path_buf(),
        mime_type: "image/png".to_owned(),
        byte_size: 8,
        managed: true,
    });
    request.instructions = Some("Answer in one sentence".to_owned());
    let result = assert_success_contract(&provider, request, "Hello 🌍");
    assert_eq!(result.finish_reason, FinishReason::Stop);
    assert_eq!(
        result.usage,
        Some(TokenUsage {
            input_tokens: 15,
            output_tokens: 5
        })
    );
}

#[test]
fn anthropic_streams_before_finishing_and_drops_the_response_body_on_cancel() {
    use std::{io, sync::Mutex, time::Duration};

    let (sender, receiver) = smol::channel::unbounded::<Result<Vec<u8>, io::Error>>();
    let receiver = Mutex::new(Some(receiver));
    let client = FakeHttpClient::create(move |incoming| {
        let body = if incoming.uri().path() == "/v1/messages" {
            let receiver = receiver.lock().unwrap().take().unwrap();
            AsyncBody::from_reader(Box::pin(receiver).into_async_read())
        } else {
            AsyncBody::from(model(MODEL, false).to_string())
        };
        async move { Ok(Response::new(body)) }
    });
    let provider = fixture(client);
    smol::block_on(smol::future::race(
        async {
            let mut stream = provider.stream(request(ID, MODEL, "stream a response"));
            sender
                .send(Ok(
                    b"data: {\"type\":\"message_start\",\"message\":{}}\n\n".to_vec()
                ))
                .await
                .unwrap();
            assert!(matches!(
                stream.next().await,
                Some(Ok(magenta_core::GenerationEvent::Started))
            ));
            sender.send(Ok(b"data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"early output\"}}\n\n".to_vec())).await.unwrap();
            assert!(
                matches!(stream.next().await, Some(Ok(magenta_core::GenerationEvent::TextDelta(text))) if text == "early output")
            );
            drop(stream);
            assert!(sender.is_closed());
        },
        async {
            smol::Timer::after(Duration::from_secs(5)).await;
            panic!("Claude must yield output before the response body finishes");
        },
    ));
}

#[test]
fn anthropic_catalog_pages_and_advertises_only_supported_controls() {
    let client = FakeHttpClient::create(|incoming| async move {
        let response = match incoming.uri().query().unwrap() {
            "limit=100" => {
                json!({"data": [model(MODEL, true)], "has_more": true, "last_id": MODEL})
            }
            "limit=100&after_id=claude-preview-test" => {
                json!({"data": [model("claude-older", false)], "has_more": false})
            }
            query => panic!("unexpected cursor {query}"),
        };
        Ok(Response::new(AsyncBody::from(response.to_string())))
    });
    let provider = fixture(client);
    let models = smol::block_on(provider.models()).unwrap();
    assert_eq!(models[0].id.0, MODEL);
    assert_eq!(models[1].id.0, "claude-older");
    assert!(models[0].priority > models[1].priority);
    assert_eq!(
        models[0].limits,
        GenerationLimits {
            context_window_tokens: 200_000,
            max_output_tokens: 8_192
        }
    );
    assert_eq!(models[0].supported_efforts, [EffortLevel::None]);
    let commands = provider.commands(&ProviderId::new(ID));
    assert_eq!(commands.len(), 1);
    assert_eq!(commands[0].id.0, "explain");
    assert_eq!(commands[0].supported_modes, [ConversationMode::Chat]);
    assert_eq!(
        provider.commands(&ProviderId::new("ollama")),
        [] as [CommandDescriptor; 0]
    );
}

#[test]
fn anthropic_rejects_mismatched_context_and_unsupported_images_before_generation() {
    let client = FakeHttpClient::create(|incoming| async move {
        assert_eq!(incoming.uri().path(), "/v1/models/claude-preview-test");
        Ok(Response::new(AsyncBody::from(
            model(MODEL, false).to_string(),
        )))
    });
    let provider = fixture(client);
    let wrong_provider =
        assert_failure_contract(&provider, request("openai", MODEL, "wrong provider"));
    assert_eq!(wrong_provider.kind, ProviderErrorKind::InvalidRequest);
    let mut oversized = request(ID, MODEL, "Explain this");
    oversized.generation.limits.context_window_tokens = 200;
    assert_eq!(
        assert_failure_contract(&provider, oversized).kind,
        ProviderErrorKind::InvalidRequest
    );
    let mut image = request(ID, MODEL, "Explain this");
    image.messages[0].attachments.push(Attachment {
        name: "unopened.png".to_owned(),
        path: "unopened.png".into(),
        mime_type: "image/png".to_owned(),
        byte_size: 8,
        managed: true,
    });
    assert_eq!(
        assert_failure_contract(&provider, image).kind,
        ProviderErrorKind::InvalidRequest
    );
}

#[test]
fn anthropic_reports_http_and_stream_failures_without_provider_body_text() {
    for (status, kind) in [
        (404, ProviderErrorKind::InvalidRequest),
        (429, ProviderErrorKind::RateLimited),
        (529, ProviderErrorKind::ServiceUnavailable),
    ] {
        let client = FakeHttpClient::create(move |_| async move {
            Ok(Response::builder()
                .status(status)
                .body(AsyncBody::from("private echoed input"))
                .unwrap())
        });
        let error =
            assert_failure_contract(&fixture(client), request(ID, MODEL, "private echoed input"));
        assert_eq!(error.kind, kind);
        assert_eq!(
            error.diagnostic,
            Some(ProviderErrorDiagnostic::HttpStatus(status))
        );
        assert!(!error.source.to_string().contains("private"));
    }
    for (body, kind) in [
        (
            "data: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"private echoed input\"}}\n\n",
            ProviderErrorKind::ServiceUnavailable,
        ),
        (
            "data: {\"type\":\"message_start\",\"message\":{}}\n\n",
            ProviderErrorKind::IncompleteResponse,
        ),
    ] {
        let client = FakeHttpClient::create(move |incoming| async move {
            let result = if incoming.uri().path() == "/v1/messages" {
                body.to_owned()
            } else {
                model(MODEL, false).to_string()
            };
            Ok(Response::new(AsyncBody::from(result)))
        });
        let error = assert_failure_contract(&fixture(client), request(ID, MODEL, "A question"));
        assert_eq!(error.kind, kind);
        assert!(!error.source.to_string().contains("private"));
    }
}

fn fixture(client: Arc<dyn http_client::HttpClient>) -> AnthropicProvider {
    AnthropicProvider {
        http: PreviewHttp {
            provider: ID,
            client,
        },
        api_key: "fixture-token".into(),
    }
}
