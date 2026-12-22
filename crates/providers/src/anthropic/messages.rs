use base64::{Engine as _, engine::general_purpose::STANDARD};
use futures_util::io::AsyncReadExt as _;
use magenta_core::{Attachment, GenerationRequest, MessageRole, ProviderError, ProviderErrorKind};
use serde_json::{Value, json};

use crate::preview::{PreviewHttp, chat_messages, role};

const MAX_IMAGE_BYTES: u64 = 7_500_000;
const MAX_REQUEST_BYTES: usize = 32 * 1024 * 1024;

pub(super) async fn payload(
    http: &PreviewHttp,
    request: &GenerationRequest,
    max_tokens: u64,
    images: bool,
) -> Result<Vec<u8>, ProviderError> {
    let mut messages = Vec::new();
    let mut image_bytes = 0_u64;
    for message in chat_messages(request) {
        let mut content = Vec::new();
        if !message.content.trim().is_empty() {
            content.push(json!({"type": "text", "text": message.content}));
        }
        if !message.attachments.is_empty() && (!images || message.role != MessageRole::User) {
            return Err(http.error(
                ProviderErrorKind::InvalidRequest,
                "the selected Claude model cannot use these images",
            ));
        }
        for attachment in &message.attachments {
            image_bytes =
                image_bytes.saturating_add(attachment.byte_size.div_ceil(3).saturating_mul(4));
            if image_bytes > u64::try_from(MAX_REQUEST_BYTES).unwrap_or(u64::MAX) {
                return Err(http.error(
                    ProviderErrorKind::InvalidRequest,
                    "the attached images exceed the request size limit",
                ));
            }
            content.push(image(http, attachment).await?);
        }
        messages.push(json!({"role": role(message.role), "content": content}));
    }
    let mut payload = json!({
        "model": request.generation.model.0,
        "messages": messages,
        "max_tokens": max_tokens,
        "stream": true,
    });
    if let Some(instructions) = &request.instructions {
        payload["system"] = json!(instructions);
    }
    let bytes = serde_json::to_vec(&payload).map_err(|_| {
        http.error(
            ProviderErrorKind::InvalidRequest,
            "could not serialize the Claude messages",
        )
    })?;
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err(http.error(
            ProviderErrorKind::InvalidRequest,
            "the Claude request exceeded the size limit",
        ));
    }
    Ok(bytes)
}

async fn image(http: &PreviewHttp, attachment: &Attachment) -> Result<Value, ProviderError> {
    if !attachment.managed
        || attachment.byte_size == 0
        || attachment.byte_size > MAX_IMAGE_BYTES
        || !matches!(
            attachment.mime_type.as_str(),
            "image/png" | "image/jpeg" | "image/webp" | "image/gif"
        )
    {
        return Err(http.error(
            ProviderErrorKind::InvalidRequest,
            "Claude needs a saved JPEG, PNG, GIF, or WebP image within the upload limit",
        ));
    }
    let unreadable = || {
        http.error(
            ProviderErrorKind::InvalidRequest,
            "the saved image could not be read",
        )
    };
    let file = smol::fs::File::open(&attachment.path)
        .await
        .map_err(|_| unreadable())?;
    let metadata = file.metadata().await.map_err(|_| unreadable())?;
    if !metadata.is_file() || metadata.len() != attachment.byte_size {
        return Err(unreadable());
    }
    let mut bytes = Vec::new();
    file.take(attachment.byte_size + 1)
        .read_to_end(&mut bytes)
        .await
        .map_err(|_| unreadable())?;
    if u64::try_from(bytes.len()) != Ok(attachment.byte_size) {
        return Err(unreadable());
    }
    Ok(json!({
        "type": "image",
        "source": {
            "type": "base64",
            "media_type": attachment.mime_type,
            "data": STANDARD.encode(bytes),
        }
    }))
}
