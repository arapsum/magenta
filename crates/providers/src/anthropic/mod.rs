mod messages;
mod stream;

#[cfg(test)]
#[path = "../../test/anthropic.rs"]
mod tests;

use std::{collections::HashSet, sync::Arc};

use http_client::Method;
use magenta_core::{
    ChatProvider, CommandCatalog, CommandDescriptor, GenerationLimits, GenerationRequest,
    GenerationStream, ModelCatalog, ModelCatalogFuture, ModelDescriptor, ProviderError,
    ProviderErrorKind, ProviderId,
};
use serde::Deserialize;

use crate::preview::{self, PreviewHttp, STREAM_TIMEOUT};

const ID: &str = "anthropic";
const API: &str = "https://api.anthropic.com";
const API_VERSION: &str = "2026-10-21";
const PAGE_LIMIT: usize = 16;

/// The direct Anthropic Messages API for chat and managed reference images.
#[derive(Clone)]
pub struct AnthropicProvider {
    http: PreviewHttp,
    api_key: Arc<str>,
}

impl AnthropicProvider {
    #[must_use]
    pub fn new(api_key: String) -> Self {
        Self {
            http: PreviewHttp::new(ID),
            api_key: api_key.into(),
        }
    }

    fn headers(
        &self,
        content_type: &'static str,
    ) -> Result<[(&'static str, &str); 3], ProviderError> {
        if self.api_key.is_empty() || !self.api_key.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(self.http.error(
                ProviderErrorKind::AuthenticationRequired,
                "a valid Anthropic API key is required",
            ));
        }
        Ok([
            ("x-api-key", &self.api_key),
            ("anthropic-version", API_VERSION),
            ("accept", content_type),
        ])
    }

    async fn list_models(&self) -> Result<Vec<ModelDescriptor>, ProviderError> {
        let mut cursor = None;
        let mut seen = HashSet::new();
        let mut models = Vec::new();
        let headers = self.headers("application/json")?;
        for _ in 0..PAGE_LIMIT {
            let uri = cursor.as_ref().map_or_else(
                || format!("{API}/v1/models?limit=100"),
                |cursor| format!("{API}/v1/models?limit=100&after_id={cursor}"),
            );
            let page: ModelsPage = self
                .http
                .json(Method::GET, &uri, &headers, Vec::new())
                .await?;
            for info in page.data {
                if let Some(limits) = info.limits()
                    && seen.insert(info.id.clone())
                {
                    let rank = -i32::try_from(models.len()).unwrap_or(i32::MAX);
                    models.push(preview::descriptor(
                        ID,
                        info.id,
                        info.display_name,
                        rank,
                        limits,
                    ));
                }
            }
            if !page.has_more {
                return Ok(models);
            }
            cursor = Some(
                page.last_id
                    .filter(|id| valid_id(id) && Some(id) != cursor.as_ref())
                    .ok_or_else(|| {
                        self.http.error(
                            ProviderErrorKind::Protocol,
                            "the Claude catalog returned an invalid page cursor",
                        )
                    })?,
            );
        }
        Err(self.http.error(
            ProviderErrorKind::Protocol,
            "the Claude catalog exceeded the page limit",
        ))
    }

    async fn model(&self, selected: &str) -> Result<(GenerationLimits, bool), ProviderError> {
        if !valid_id(selected) {
            return Err(self.invalid_model());
        }
        let uri = format!("{API}/v1/models/{selected}");
        let model: ModelInfo = self
            .http
            .json(
                Method::GET,
                &uri,
                &self.headers("application/json")?,
                Vec::new(),
            )
            .await?;
        if model.id != selected {
            return Err(self.invalid_model());
        }
        let limits = model.limits().ok_or_else(|| self.invalid_model())?;
        let images = model
            .capabilities
            .and_then(|capabilities| capabilities.image_input)
            .is_some_and(|image_input| image_input.supported);
        Ok((limits, images))
    }

    fn invalid_model(&self) -> ProviderError {
        self.http.error(
            ProviderErrorKind::InvalidRequest,
            "the selected Claude model is unavailable",
        )
    }

    async fn start(
        &self,
        request: &GenerationRequest,
    ) -> Result<http_client::AsyncBody, ProviderError> {
        self.http.validate(request)?;
        let (available, images) = self.model(&request.generation.model.0).await?;
        let limits = self.http.limits(request, available)?;
        let payload =
            messages::payload(&self.http, request, limits.max_output_tokens, images).await?;
        self.http
            .send(
                Method::POST,
                &format!("{API}/v1/messages"),
                &self.headers("text/event-stream")?,
                payload,
                STREAM_TIMEOUT,
            )
            .await
    }
}

impl ChatProvider for AnthropicProvider {
    fn stream(&self, request: GenerationRequest) -> GenerationStream {
        let provider = self.clone();
        Box::pin(async_stream::try_stream! {
            use futures_util::StreamExt as _;
            let response = provider.start(&request).await?;
            let mut stream = stream::decode(provider.http, response);
            while let Some(event) = stream.next().await {
                yield event?;
            }
        })
    }
}

impl ModelCatalog for AnthropicProvider {
    fn models(&self) -> ModelCatalogFuture {
        let provider = self.clone();
        Box::pin(async move { provider.list_models().await })
    }
}

impl CommandCatalog for AnthropicProvider {
    fn commands(&self, provider: &ProviderId) -> Vec<CommandDescriptor> {
        preview::commands(provider, ID)
    }
}

#[derive(Deserialize)]
struct ModelsPage {
    data: Vec<ModelInfo>,
    has_more: bool,
    last_id: Option<String>,
}

#[derive(Deserialize)]
struct ModelInfo {
    id: String,
    display_name: String,
    lifecycle: Option<String>,
    max_input_tokens: Option<u64>,
    max_tokens: Option<u64>,
    capabilities: Option<Capabilities>,
}

impl ModelInfo {
    fn limits(&self) -> Option<GenerationLimits> {
        if !valid_id(&self.id) || self.lifecycle.as_deref() == Some("retired") {
            return None;
        }
        let context_window_tokens = self.max_input_tokens.filter(|tokens| *tokens >= 1_024)?;
        let max_output_tokens = self.max_tokens?.min(8_192).min(context_window_tokens / 4);
        (max_output_tokens > 0).then_some(GenerationLimits {
            context_window_tokens,
            max_output_tokens,
        })
    }
}

#[derive(Deserialize)]
struct Capabilities {
    image_input: Option<Capability>,
}

#[derive(Deserialize)]
struct Capability {
    supported: bool,
}

fn valid_id(id: &str) -> bool {
    id.len() <= 128
        && id.starts_with("claude-")
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}
