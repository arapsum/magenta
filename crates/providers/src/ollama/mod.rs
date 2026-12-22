mod stream;

#[cfg(test)]
#[path = "../../test/ollama.rs"]
mod tests;

use futures_util::{StreamExt as _, TryStreamExt as _};
use http_client::{AsyncBody, Method};
use magenta_core::{
    ChatProvider, CommandCatalog, CommandDescriptor, GenerationLimits, GenerationRequest,
    GenerationStream, ModelCatalog, ModelCatalogFuture, ModelDescriptor, ProviderError,
    ProviderErrorDiagnostic, ProviderErrorKind, ProviderId,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::preview::{self, PreviewHttp, STREAM_TIMEOUT};

const ID: &str = "ollama";
const BASE: &str = "http://127.0.0.1:11434";
const MAX_CONTEXT_TOKENS: u64 = 8_192;

/// Installed text models on the loopback Ollama server with cloud features disabled.
#[derive(Clone)]
pub struct OllamaProvider {
    http: PreviewHttp,
    base: String,
}

impl Default for OllamaProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl OllamaProvider {
    #[must_use]
    pub fn new() -> Self {
        Self {
            http: PreviewHttp::new(ID),
            base: BASE.to_owned(),
        }
    }

    async fn ensure_local(&self) -> Result<(), ProviderError> {
        let status: Status = self
            .http
            .json(
                Method::GET,
                &format!("{}/api/status", self.base),
                &[],
                Vec::new(),
            )
            .await?;
        if status.cloud.disabled {
            Ok(())
        } else {
            Err(self.http.error(
                ProviderErrorKind::PermissionDenied,
                "Ollama cloud features must be disabled",
            ))
        }
    }

    async fn installed_models(&self) -> Result<Vec<String>, ProviderError> {
        self.ensure_local().await?;
        let tags: Tags = self
            .http
            .json(
                Method::GET,
                &format!("{}/api/tags", self.base),
                &[],
                Vec::new(),
            )
            .await?;
        let mut names = tags
            .models
            .unwrap_or_default()
            .into_iter()
            .filter_map(Tag::installed_name)
            .collect::<Vec<_>>();
        names.sort_unstable();
        names.dedup();
        Ok(names)
    }

    async fn model_limits(&self, model: &str) -> Result<Option<GenerationLimits>, ProviderError> {
        let body = json!({"model": model}).to_string().into_bytes();
        let result: Result<Model, _> = self
            .http
            .json(Method::POST, &format!("{}/api/show", self.base), &[], body)
            .await;
        match result {
            Ok(model) => Ok(model.limits()),
            Err(error) if error.diagnostic == Some(ProviderErrorDiagnostic::HttpStatus(404)) => {
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    async fn catalog(&self) -> Result<Vec<ModelDescriptor>, ProviderError> {
        let installed = self.installed_models().await?;
        let mut models = futures_util::stream::iter(installed)
            .map(|name| async move {
                let limits = self.model_limits(&name).await?;
                Ok(limits.map(|limits| preview::descriptor(ID, name.clone(), name, 0, limits)))
            })
            .buffer_unordered(4)
            .try_filter_map(|model| async move { Ok(model) })
            .try_collect::<Vec<_>>()
            .await?;
        models.sort_unstable_by(|left, right| left.id.0.cmp(&right.id.0));
        Ok(models)
    }

    async fn start(&self, request: &GenerationRequest) -> Result<AsyncBody, ProviderError> {
        self.http.validate(request)?;
        if request
            .messages
            .iter()
            .any(|message| !message.attachments.is_empty())
        {
            return Err(self.http.error(
                ProviderErrorKind::InvalidRequest,
                "Ollama preview supports text messages only",
            ));
        }
        let selected = &request.generation.model.0;
        if !local_name(selected) || !self.installed_models().await?.contains(selected) {
            return Err(self.invalid_model());
        }
        let available = self
            .model_limits(selected)
            .await?
            .ok_or_else(|| self.invalid_model())?;
        let limits = self.http.limits(request, available)?;
        let body = chat_payload(request, limits);
        self.http
            .send(
                Method::POST,
                &format!("{}/api/chat", self.base),
                &[("accept", "application/x-ndjson")],
                body,
                STREAM_TIMEOUT,
            )
            .await
    }

    fn invalid_model(&self) -> ProviderError {
        self.http.error(
            ProviderErrorKind::InvalidRequest,
            "the selected local Ollama text model is unavailable",
        )
    }
}

impl ChatProvider for OllamaProvider {
    fn stream(&self, request: GenerationRequest) -> GenerationStream {
        let provider = self.clone();
        Box::pin(async_stream::try_stream! {
            let response = provider.start(&request).await?;
            let mut stream = stream::decode(provider.http, response, request.generation.model.0);
            while let Some(event) = stream.next().await {
                yield event?;
            }
        })
    }
}

impl ModelCatalog for OllamaProvider {
    fn models(&self) -> ModelCatalogFuture {
        let provider = self.clone();
        Box::pin(async move { provider.catalog().await })
    }
}

impl CommandCatalog for OllamaProvider {
    fn commands(&self, provider: &ProviderId) -> Vec<CommandDescriptor> {
        preview::commands(provider, ID)
    }
}

#[derive(Deserialize)]
struct Status {
    cloud: CloudStatus,
}

#[derive(Deserialize)]
struct CloudStatus {
    disabled: bool,
}

#[derive(Deserialize)]
struct Tags {
    models: Option<Vec<Tag>>,
}

#[derive(Deserialize)]
struct Tag {
    name: String,
    model: Option<String>,
    size: u64,
    #[serde(flatten)]
    remote: Remote,
}

impl Tag {
    fn installed_name(self) -> Option<String> {
        (self.size > 0
            && !self.remote.is_remote()
            && local_name(&self.name)
            && self.model.as_deref().is_none_or(local_name))
        .then_some(self.name)
    }
}

#[derive(Deserialize)]
struct Model {
    capabilities: Option<Vec<String>>,
    #[serde(rename = "model_info")]
    info: Option<Value>,
    #[serde(flatten)]
    remote: Remote,
}

impl Model {
    fn limits(&self) -> Option<GenerationLimits> {
        if self.remote.is_remote()
            || !self
                .capabilities
                .as_ref()?
                .iter()
                .any(|capability| capability == "completion")
        {
            return None;
        }
        let info = self.info.as_ref()?;
        let architecture = info.get("general.architecture")?.as_str()?;
        let context_window_tokens = info
            .get(format!("{architecture}.context_length"))?
            .as_u64()?
            .min(MAX_CONTEXT_TOKENS);
        (context_window_tokens >= 1_024).then_some(GenerationLimits {
            context_window_tokens,
            max_output_tokens: (context_window_tokens / 4).min(2_048),
        })
    }
}

#[derive(Deserialize)]
struct Remote {
    remote_host: Option<String>,
    remote_model: Option<String>,
}

impl Remote {
    fn is_remote(&self) -> bool {
        [&self.remote_host, &self.remote_model]
            .into_iter()
            .any(|field| field.as_ref().is_some_and(|value| !value.is_empty()))
    }
}

fn local_name(name: &str) -> bool {
    if name.len() > 256 || name.is_empty() {
        return false;
    }
    let lower = name.to_ascii_lowercase();
    let (model, tag) = lower.split_once(':').unwrap_or((lower.as_str(), "latest"));
    tag != "cloud"
        && !tag.ends_with("-cloud")
        && !model.ends_with("-cloud")
        && valid_component(tag)
        && model.split('/').count() <= 2
        && model.split('/').all(valid_component)
}

fn valid_component(value: &str) -> bool {
    value
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

fn chat_payload(request: &GenerationRequest, limits: GenerationLimits) -> Vec<u8> {
    let mut messages = Vec::new();
    if let Some(instructions) = &request.instructions {
        messages.push(json!({ "role": "system", "content": instructions }));
    }
    messages.extend(
        preview::chat_messages(request).map(
            |message| json!({ "role": preview::role(message.role), "content": message.content }),
        ),
    );
    json!({
        "model": request.generation.model.0,
        "messages": messages,
        "stream": true,
        "think": false,
        "truncate": false,
        "shift": false,
        "options": { "num_ctx": limits.context_window_tokens, "num_predict": limits.max_output_tokens },
    }).to_string().into_bytes()
}
