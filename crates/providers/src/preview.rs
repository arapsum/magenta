use std::{
    io,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};

use futures_util::io::{AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, BufReader};
use http_client::{AsyncBody, HttpClient, HttpRequestExt as _, Method, RedirectPolicy, Request};
use magenta_core::{
    AgentToolPolicy, CommandDescriptor, CommandId, CommandPromptRequirement, ConversationMode,
    EffortLevel, GenerationLimits, GenerationRequest, Message, MessageRole, ModelDescriptor,
    ModelId, ProviderError, ProviderErrorDiagnostic, ProviderErrorKind, ProviderId,
    estimate_text_tokens, select_context,
};
use serde::de::DeserializeOwned;

const MAX_CATALOG_BYTES: u64 = 4 * 1024 * 1024;
pub const MAX_STREAM_LINE_BYTES: usize = 256 * 1024;
pub const STREAM_TIMEOUT: Duration = Duration::from_mins(30);

#[derive(Clone)]
pub struct PreviewHttp {
    pub provider: &'static str,
    pub client: Arc<dyn HttpClient>,
}

impl PreviewHttp {
    pub fn new(provider: &'static str) -> Self {
        let client = reqwest::Client::builder()
            .use_rustls_tls()
            .no_proxy()
            .redirect_policy(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(5))
            .read_timeout(Duration::from_mins(2))
            .build()
            .expect("could not initialize the provider HTTPS client");
        let _runtime = reqwest_client::runtime().enter();
        Self {
            provider,
            client: Arc::new(reqwest_client::ReqwestClient::from(client)),
        }
    }

    pub fn error(&self, kind: ProviderErrorKind, message: &'static str) -> ProviderError {
        ProviderError::with_kind(
            ProviderId::new(self.provider),
            kind,
            io::Error::other(message),
        )
    }

    pub fn parse<T: DeserializeOwned>(&self, data: &[u8]) -> Result<T, ProviderError> {
        serde_json::from_slice(data).map_err(|_| {
            self.error(
                ProviderErrorKind::Protocol,
                "the provider returned malformed JSON",
            )
        })
    }

    pub async fn json<T: DeserializeOwned>(
        &self,
        method: Method,
        url: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
    ) -> Result<T, ProviderError> {
        let response = self
            .send(method, url, headers, body, Duration::from_secs(10))
            .await?;
        let mut bytes = Vec::new();
        response
            .take(MAX_CATALOG_BYTES + 1)
            .read_to_end(&mut bytes)
            .await
            .map_err(|_| {
                self.error(
                    ProviderErrorKind::Transport,
                    "the provider response could not be read",
                )
            })?;
        if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > MAX_CATALOG_BYTES {
            return Err(self.error(
                ProviderErrorKind::Protocol,
                "the provider response exceeded the size limit",
            ));
        }
        self.parse(&bytes)
    }

    pub async fn send(
        &self,
        method: Method,
        url: &str,
        headers: &[(&str, &str)],
        body: Vec<u8>,
        timeout: Duration,
    ) -> Result<AsyncBody, ProviderError> {
        let mut builder = Request::builder()
            .method(method)
            .uri(url)
            .timeout(timeout)
            .follow_redirects(RedirectPolicy::NoFollow);
        if !body.is_empty() {
            builder = builder.header("content-type", "application/json");
        }
        for (name, value) in headers {
            builder = builder.header(*name, *value);
        }
        let request = builder.body(AsyncBody::from(body)).map_err(|_| {
            self.error(
                ProviderErrorKind::InvalidRequest,
                "could not construct the provider request",
            )
        })?;
        let response = self.client.send(request).await.map_err(|_| {
            self.error(
                ProviderErrorKind::Transport,
                "the provider could not be reached",
            )
        })?;
        let status = response.status();
        if !status.is_success() {
            return Err(ProviderError::with_kind_and_diagnostic(
                ProviderId::new(self.provider),
                status_kind(status.as_u16()),
                ProviderErrorDiagnostic::HttpStatus(status.as_u16()),
                io::Error::other("the provider rejected the request"),
            ));
        }
        Ok(AsyncBody::from_reader(RuntimeBody(response.into_body())))
    }

    pub fn validate(&self, request: &GenerationRequest) -> Result<(), ProviderError> {
        if request.generation.provider.0 != self.provider {
            return Err(self.error(
                ProviderErrorKind::InvalidRequest,
                "the request belongs to a different provider",
            ));
        }
        if request.generation.effort != EffortLevel::None {
            return Err(self.error(
                ProviderErrorKind::InvalidRequest,
                "this provider does not offer effort controls",
            ));
        }
        if chat_messages(request)
            .next_back()
            .is_none_or(|message| message.role != MessageRole::User)
        {
            return Err(self.error(
                ProviderErrorKind::InvalidRequest,
                "the conversation must end with a user message",
            ));
        }
        Ok(())
    }

    pub fn limits(
        &self,
        request: &GenerationRequest,
        available: GenerationLimits,
    ) -> Result<GenerationLimits, ProviderError> {
        let requested = request.generation.limits;
        let limits = GenerationLimits {
            context_window_tokens: requested
                .context_window_tokens
                .min(available.context_window_tokens),
            max_output_tokens: requested.max_output_tokens.min(available.max_output_tokens),
        };
        let overhead = request
            .instructions
            .as_deref()
            .map_or(0, estimate_text_tokens);
        if limits.max_output_tokens == 0
            || !select_context(&request.messages, limits, overhead)
                .is_ok_and(|(_, report)| report.omitted_messages == 0)
        {
            return Err(self.error(
                ProviderErrorKind::InvalidRequest,
                "the input exceeds the selected model's context budget",
            ));
        }
        Ok(limits)
    }

    pub async fn read_line(
        &self,
        body: &mut BufReader<AsyncBody>,
        line: &mut Vec<u8>,
    ) -> Result<bool, ProviderError> {
        line.clear();
        loop {
            let chunk = body.fill_buf().await.map_err(|_| {
                self.error(
                    ProviderErrorKind::Transport,
                    "the response stream was interrupted",
                )
            })?;
            if chunk.is_empty() {
                return Ok(!line.is_empty());
            }
            let newline = chunk.iter().position(|byte| *byte == b'\n');
            let bytes = newline.map_or(chunk.len(), |index| index + 1);
            if line.len() + bytes > MAX_STREAM_LINE_BYTES {
                return Err(self.error(
                    ProviderErrorKind::Protocol,
                    "the streaming frame exceeded the size limit",
                ));
            }
            line.extend_from_slice(&chunk[..bytes]);
            body.consume_unpin(bytes);
            if newline.is_some() {
                return Ok(true);
            }
        }
    }

    pub fn incomplete(&self) -> ProviderError {
        self.error(
            ProviderErrorKind::IncompleteResponse,
            "the stream ended without a completion event",
        )
    }
}

struct RuntimeBody(AsyncBody);

impl AsyncRead for RuntimeBody {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        // GPUI polls on smol. Reqwest needs Tokio while polling its body timers.
        let _runtime = reqwest_client::runtime().enter();
        Pin::new(&mut self.get_mut().0).poll_read(cx, buffer)
    }
}

pub fn chat_messages(request: &GenerationRequest) -> impl DoubleEndedIterator<Item = &Message> {
    request
        .messages
        .iter()
        .filter(|message| !message.content.trim().is_empty() || !message.attachments.is_empty())
}

pub const fn role(role: MessageRole) -> &'static str {
    match role {
        MessageRole::User => "user",
        MessageRole::Assistant => "assistant",
    }
}

pub fn descriptor(
    provider: &str,
    id: String,
    display_name: String,
    priority: i32,
    limits: GenerationLimits,
) -> ModelDescriptor {
    ModelDescriptor {
        provider: ProviderId::new(provider),
        id: ModelId::new(id),
        display_name,
        description: None,
        priority,
        default_effort: EffortLevel::None,
        supported_efforts: vec![EffortLevel::None],
        limits,
    }
}

pub fn commands(provider: &ProviderId, id: &str) -> Vec<CommandDescriptor> {
    if provider.0 != id {
        return Vec::new();
    }
    vec![CommandDescriptor {
        id: CommandId::new("explain"),
        label: "Explain".to_owned(),
        description: "Explain the topic in your message".to_owned(),
        supported_modes: vec![ConversationMode::Chat],
        prompt_requirement: CommandPromptRequirement::Required,
        response_instructions: "Explain the user's topic clearly. Define unfamiliar terms and use a concrete example when useful.".to_owned(),
        agent_tool_policy: AgentToolPolicy::ReadOnly,
    }]
}

const fn status_kind(status: u16) -> ProviderErrorKind {
    match status {
        401 => ProviderErrorKind::AuthenticationRequired,
        403 => ProviderErrorKind::PermissionDenied,
        408 => ProviderErrorKind::Transport,
        429 => ProviderErrorKind::RateLimited,
        400 | 404 | 413 | 422 => ProviderErrorKind::InvalidRequest,
        500..=599 => ProviderErrorKind::ServiceUnavailable,
        _ => ProviderErrorKind::Protocol,
    }
}
