use std::{
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use async_lock::{Mutex, MutexGuardArc};
use async_net::{TcpListener, TcpStream};
use base64::{
    Engine as _,
    engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
};
use futures_util::{
    FutureExt as _,
    io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader},
};
use http_client::{HttpClient, Method};
#[cfg(target_os = "linux")]
use keyring_core as keyring;
use magenta_core::{
    AuthenticationFuture, AuthorizationSession, ProviderAccount, ProviderAuthenticator,
    ProviderError, ProviderErrorKind, ProviderId,
};
use rand::Rng as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use url::Url;

use super::http;
mod claims;
#[cfg(test)]
#[path = "../../../test/openai/auth/mod.rs"]
mod tests;
use claims::{
    auth_error, authorization_url, form_body, now_ms, oauth_error_message, random_urlsafe,
    record_from_token_response, redirect_uri,
};

pub fn openai_provider() -> ProviderId {
    ProviderId::new("openai")
}

const AUTHORIZE_URL: &str = "https://auth.openai.com/oauth/authorize";
const TOKEN_URL: &str = "https://auth.openai.com/oauth/token";
const OAUTH_CLIENT_ID: &str = "app_EMoamEEZ73f0CkXaXp7hrann";
const CALLBACK_PATH: &str = "/auth/callback";
const CALLBACK_PORT: u16 = 1455;
const OAUTH_SCOPE: &str =
    "openid profile email offline_access api.connectors.read api.connectors.invoke";
const JWT_AUTH_CLAIM: &str = "https://api.openai.com/auth";
const JWT_PROFILE_CLAIM: &str = "https://api.openai.com/profile";
const CALLBACK_TIMEOUT: Duration = Duration::from_secs(300);
const CALLBACK_REQUEST_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_CALLBACK_LINE: u64 = 8192;
const REFRESH_WINDOW: Duration = Duration::from_secs(300);
#[cfg(not(test))]
const KEYRING_SERVICE: &str = "dev.magenta.desktop";
#[cfg(test)]
const KEYRING_SERVICE: &str = "dev.magenta.desktop.test";
const KEYRING_USER: &str = "openai-codex";
const MAX_ERROR_BODY: usize = 64 * 1024;

#[derive(Debug, thiserror::Error)]
enum OpenAiAuthError {
    #[error("the OpenAI account is not signed in")]
    AuthenticationRequired,
    #[error("could not open a local OAuth callback listener: {0}")]
    CallbackListener(String),
    #[error("the OAuth callback timed out")]
    CallbackTimeout,
    #[error("the OAuth callback was rejected: {0}")]
    CallbackRejected(String),
    #[error("the OAuth token exchange failed: {0}")]
    TokenExchange(String),
    #[error("the OAuth response did not contain an access token")]
    MissingAccessToken,
    #[error("the saved OpenAI credentials are invalid: {0}")]
    StoredCredentials(String),
    #[error("the secure credential store failed: {0}")]
    CredentialStore(String),
    #[error("could not build the OpenAI authorization URL: {0}")]
    AuthorizationUrl(String),
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct CredentialRecord {
    access_token: String,
    refresh_token: Option<String>,
    account_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    email: Option<String>,
    plan: Option<String>,
    expires_at_ms: Option<u64>,
}

impl CredentialRecord {
    fn account(&self) -> ProviderAccount {
        ProviderAccount {
            provider: openai_provider(),
            name: self.name.clone(),
            email: self.email.clone(),
            plan: self.plan.clone(),
        }
    }

    fn needs_refresh(&self) -> bool {
        let Some(expires_at_ms) = self.expires_at_ms else {
            return false;
        };

        let refresh_window_ms = REFRESH_WINDOW.as_secs().saturating_mul(1_000);
        expires_at_ms <= now_ms().saturating_add(refresh_window_ms)
    }
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<u64>,
    #[serde(default)]
    id_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct OAuthErrorResponse {
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    error_description: Option<String>,
}

trait CredentialStore: Send + Sync {
    fn load(&self) -> Result<Option<String>, String>;
    fn save(&self, value: &str) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

#[derive(Debug, Default)]
struct KeyringCredentialStore;

impl KeyringCredentialStore {
    // The cross-platform wrapper caches the first connection failure for the
    // life of the process. Open a fresh Secret Service session per operation
    // so the next attempt can recover after a late start or daemon restart.
    #[cfg(target_os = "linux")]
    fn entry() -> Result<keyring::Entry, String> {
        use keyring::api::CredentialStoreApi as _;
        zbus_secret_service_keyring_store::Store::new()
            .and_then(|store| store.build(KEYRING_SERVICE, KEYRING_USER, None))
            .map_err(|error| error.to_string())
    }

    #[cfg(not(target_os = "linux"))]
    fn entry() -> Result<keyring::Entry, String> {
        keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|error| error.to_string())
    }
}

impl CredentialStore for KeyringCredentialStore {
    fn load(&self) -> Result<Option<String>, String> {
        match Self::entry()?.get_password() {
            Ok(value) => Ok(Some(value)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn save(&self, value: &str) -> Result<(), String> {
        Self::entry()?
            .set_password(value)
            .map_err(|error| error.to_string())
    }

    fn delete(&self) -> Result<(), String> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(error.to_string()),
        }
    }
}

#[derive(Clone)]
pub struct OpenAiAuth {
    client: Arc<dyn HttpClient>,
    store: Arc<dyn CredentialStore>,
    state: Arc<Mutex<AuthState>>,
}

#[derive(Default)]
struct AuthState {
    record: Option<CredentialRecord>,
    // Invalidates a browser callback if the account changed while waiting.
    revision: u64,
}

impl OpenAiAuth {
    pub(crate) fn new(client: Arc<dyn HttpClient>) -> Self {
        Self::with_store(client, Arc::new(KeyringCredentialStore))
    }

    fn with_store(client: Arc<dyn HttpClient>, store: Arc<dyn CredentialStore>) -> Self {
        Self {
            client,
            store,
            state: Arc::default(),
        }
    }

    pub(crate) async fn restore_inner(&self) -> Result<Option<ProviderAccount>, ProviderError> {
        let mut state = self.state.lock_arc().await;
        state.revision = state.revision.wrapping_add(1);
        state.record = None;
        let store = Arc::clone(&self.store);
        let value = smol::unblock(move || store.load()).await.map_err(|error| {
            auth_error(
                ProviderErrorKind::Other,
                OpenAiAuthError::CredentialStore(error),
            )
        })?;
        let Some(value) = value else {
            return Ok(None);
        };

        let record = serde_json::from_str::<CredentialRecord>(&value).map_err(|error| {
            auth_error(
                ProviderErrorKind::Other,
                OpenAiAuthError::StoredCredentials(error.to_string()),
            )
        })?;
        if record.access_token.is_empty() {
            return Err(auth_error(
                ProviderErrorKind::Other,
                OpenAiAuthError::StoredCredentials("access token is empty".to_owned()),
            ));
        }

        let record = record_from_token_response(
            TokenResponse {
                access_token: record.access_token.clone(),
                refresh_token: record.refresh_token.clone(),
                expires_in: None,
                id_token: None,
            },
            Some(&record),
        )
        .map_err(|error| auth_error(ProviderErrorKind::Other, error))?;

        if record.needs_refresh() {
            let updated = self
                .refresh_record(&record)
                .await
                .map_err(|error| auth_error(ProviderErrorKind::AuthenticationRequired, error))?;
            let account = updated.account();
            self.persist(state, updated).await?;
            Ok(Some(account))
        } else {
            let account = record.account();
            state.record = Some(record);
            drop(state);
            Ok(Some(account))
        }
    }

    pub(crate) async fn begin_login_inner(&self) -> Result<AuthorizationSession, ProviderError> {
        let listener = bind_callback_listener()
            .await
            .map_err(|error| auth_error(ProviderErrorKind::Other, error))?;
        let verifier = random_urlsafe(32);
        let state = random_urlsafe(24);
        let authorization_url = authorization_url(&state, &verifier)
            .map_err(|error| auth_error(ProviderErrorKind::Other, error))?;

        let auth = self.clone();
        let revision = auth.state.lock().await.revision;
        let completion = async move {
            let code = wait_for_callback(listener, &state)
                .await
                .map_err(|error| auth_error(ProviderErrorKind::AuthenticationRequired, error))?;
            let current = auth.state.lock_arc().await;
            if current.revision != revision {
                return Err(auth_error(
                    ProviderErrorKind::AuthenticationRequired,
                    OpenAiAuthError::AuthenticationRequired,
                ));
            }
            let token = auth
                .exchange_code(&code, &verifier)
                .await
                .map_err(|error| auth_error(ProviderErrorKind::AuthenticationRequired, error))?;
            let record = record_from_token_response(token, None)
                .map_err(|error| auth_error(ProviderErrorKind::AuthenticationRequired, error))?;
            let account = record.account();
            auth.persist(current, record).await.map(|()| account)
        };

        Ok(AuthorizationSession {
            authorization_url,
            completion: Box::pin(completion),
        })
    }

    pub(crate) async fn access_token(&self) -> Result<String, ProviderError> {
        self.current_token(None).await
    }

    pub(crate) async fn account_id(&self) -> Option<String> {
        self.state
            .lock()
            .await
            .record
            .as_ref()
            .and_then(|record| record.account_id.clone())
    }

    pub(crate) async fn force_refresh(
        &self,
        failed_access_token: &str,
    ) -> Result<String, ProviderError> {
        self.current_token(Some(failed_access_token)).await
    }

    async fn current_token(&self, rejected: Option<&str>) -> Result<String, ProviderError> {
        // Serialize keyring writes with disconnect, including the network
        // refresh that precedes persistence. A late 401 must recheck state.
        let state = self.state.lock_arc().await;
        let current = state.record.as_ref().ok_or_else(|| {
            auth_error(
                ProviderErrorKind::AuthenticationRequired,
                OpenAiAuthError::AuthenticationRequired,
            )
        })?;
        let refresh = rejected.map_or_else(
            || current.needs_refresh(),
            |failed| failed == current.access_token,
        );
        if !refresh {
            return Ok(current.access_token.clone());
        }
        let updated = self
            .refresh_record(current)
            .await
            .map_err(|error| auth_error(ProviderErrorKind::AuthenticationRequired, error))?;
        let token = updated.access_token.clone();
        self.persist(state, updated).await.map(|()| token)
    }

    async fn refresh_record(
        &self,
        stale: &CredentialRecord,
    ) -> Result<CredentialRecord, OpenAiAuthError> {
        let Some(refresh_token) = &stale.refresh_token else {
            return Err(OpenAiAuthError::AuthenticationRequired);
        };
        let token = self.exchange_refresh_token(refresh_token).await?;
        record_from_token_response(token, Some(stale))
    }

    async fn exchange_code(
        &self,
        code: &str,
        verifier: &str,
    ) -> Result<TokenResponse, OpenAiAuthError> {
        let body = form_body([
            ("grant_type", "authorization_code"),
            ("client_id", OAUTH_CLIENT_ID),
            ("code", code),
            ("redirect_uri", redirect_uri().as_str()),
            ("code_verifier", verifier),
        ]);
        self.token_request(body).await
    }

    async fn exchange_refresh_token(
        &self,
        refresh_token: &str,
    ) -> Result<TokenResponse, OpenAiAuthError> {
        let body = form_body([
            ("grant_type", "refresh_token"),
            ("client_id", OAUTH_CLIENT_ID),
            ("refresh_token", refresh_token),
        ]);
        self.token_request(body).await
    }

    async fn token_request(&self, body: Vec<u8>) -> Result<TokenResponse, OpenAiAuthError> {
        let request = http::request(
            Method::POST,
            TOKEN_URL,
            &[
                ("Accept", "application/json"),
                ("Content-Type", "application/x-www-form-urlencoded"),
            ],
            body,
            Duration::from_secs(30),
        )
        .map_err(|error| OpenAiAuthError::TokenExchange(error.to_string()))?;
        let mut response = http::send(self.client.as_ref(), request)
            .await
            .map_err(OpenAiAuthError::TokenExchange)?;
        let status = response.status();
        let body = http::read_limited(response.body_mut(), MAX_ERROR_BODY)
            .await
            .map_err(|error| OpenAiAuthError::TokenExchange(error.to_string()))?;
        if !status.is_success() {
            return Err(OpenAiAuthError::TokenExchange(oauth_error_message(
                status.as_u16(),
                &body,
            )));
        }

        serde_json::from_slice(&body)
            .map_err(|error| OpenAiAuthError::TokenExchange(error.to_string()))
    }

    async fn persist(
        &self,
        mut state: MutexGuardArc<AuthState>,
        record: CredentialRecord,
    ) -> Result<(), ProviderError> {
        let value = serde_json::to_string(&record).map_err(|error| {
            auth_error(
                ProviderErrorKind::Other,
                OpenAiAuthError::StoredCredentials(error.to_string()),
            )
        })?;
        let store = Arc::clone(&self.store);
        // A dropped model request can leave a blocking keyring call running.
        // Keep the lock in that call until its write and state update finish.
        smol::unblock(move || {
            store.save(&value).map_err(|error| {
                auth_error(
                    ProviderErrorKind::CredentialStore,
                    OpenAiAuthError::CredentialStore(error),
                )
            })?;
            state.revision = state.revision.wrapping_add(1);
            state.record = Some(record);
            Ok(())
        })
        .await
    }

    async fn sign_out_inner(&self) -> Result<(), ProviderError> {
        let mut state = self.state.lock_arc().await;
        let store = Arc::clone(&self.store);
        smol::unblock(move || {
            state.revision = state.revision.wrapping_add(1);
            state.record = None;
            let result = store.delete();
            drop(state);
            result.map_err(|error| {
                auth_error(
                    ProviderErrorKind::CredentialStore,
                    OpenAiAuthError::CredentialStore(error),
                )
            })
        })
        .await
    }
}

impl ProviderAuthenticator for OpenAiAuth {
    fn restore(&self) -> AuthenticationFuture<Option<ProviderAccount>> {
        let auth = self.clone();
        Box::pin(async move { auth.restore_inner().await })
    }

    fn begin_login(&self) -> AuthenticationFuture<AuthorizationSession> {
        let auth = self.clone();
        Box::pin(async move { auth.begin_login_inner().await })
    }

    fn sign_out(&self) -> AuthenticationFuture<()> {
        let auth = self.clone();
        Box::pin(async move { auth.sign_out_inner().await })
    }
}

async fn bind_callback_listener() -> Result<TcpListener, OpenAiAuthError> {
    TcpListener::bind(("127.0.0.1", CALLBACK_PORT))
        .await
        .map_err(|error| OpenAiAuthError::CallbackListener(error.to_string()))
}

async fn wait_for_callback(
    listener: TcpListener,
    expected_state: &str,
) -> Result<String, OpenAiAuthError> {
    // One deadline covers stray requests and clients that connect but
    // never finish sending the request line.
    let callback = async {
        loop {
            let (stream, _) = listener
                .accept()
                .await
                .map_err(|error| OpenAiAuthError::CallbackRejected(error.to_string()))?;
            // A browser may open a speculative socket before sending the
            // redirect on another connection. Bound its share of the deadline.
            let idle = smol::Timer::after(CALLBACK_REQUEST_TIMEOUT).map(|_| Ok(None));
            if let Some(code) =
                smol::future::or(callback_request(stream, expected_state), idle).await?
            {
                return Ok(code);
            }
        }
    };
    let timeout =
        smol::Timer::after(CALLBACK_TIMEOUT).map(|_| Err(OpenAiAuthError::CallbackTimeout));
    smol::future::or(timeout, callback).await
}

async fn callback_request(
    mut stream: TcpStream,
    expected_state: &str,
) -> Result<Option<String>, OpenAiAuthError> {
    use futures_util::io::AsyncReadExt as _;

    let mut line = String::new();
    let mut reader = BufReader::new((&mut stream).take(MAX_CALLBACK_LINE));
    if reader.read_line(&mut line).await.is_err() || !line.ends_with('\n') {
        return Ok(None);
    }
    let mut fields = line.split_ascii_whitespace();
    let (Some("GET"), Some(target)) = (fields.next(), fields.next()) else {
        return Ok(None);
    };
    let Ok(url) = Url::parse(&format!("http://localhost{target}")) else {
        return Ok(None);
    };
    if url.path() != CALLBACK_PATH {
        let _ = write_callback_response(&mut stream, "404 Not Found", "Not found.").await;
        return Ok(None);
    }

    let query = url
        .query_pairs()
        .collect::<std::collections::HashMap<_, _>>();
    if query
        .get("state")
        .is_none_or(|callback_state| callback_state != expected_state)
    {
        // A tab from a previous attempt must not cancel the current login.
        let _ = write_callback_response(
            &mut stream,
            "400 Bad Request",
            "This sign-in link is no longer active. Use the latest tab opened by Magenta.",
        )
        .await;
        return Ok(None);
    }
    if query.contains_key("error") {
        write_callback_response(&mut stream, "400 Bad Request", "Sign-in was not completed.")
            .await?;
        return Err(OpenAiAuthError::CallbackRejected(
            "authorization was denied".to_owned(),
        ));
    }
    let code = query
        .get("code")
        .filter(|code| !code.is_empty())
        .ok_or_else(|| {
            OpenAiAuthError::CallbackRejected("authorization code is missing".to_owned())
        })?;
    write_callback_response(
        &mut stream,
        "200 OK",
        "Response received. Return to Magenta to check your sign-in.",
    )
    .await?;
    Ok(Some(code.as_ref().to_owned()))
}

async fn write_callback_response(
    stream: &mut TcpStream,
    status: &str,
    message: &str,
) -> Result<(), OpenAiAuthError> {
    let body = format!(
        concat!(
            "<!doctype html><html><body ",
            "style=\"font-family:sans-serif;background:#090e0f;color:#d9f9ff\">",
            "<p>{}</p></body></html>"
        ),
        message
    );
    let response = format!(
        concat!(
            "HTTP/1.1 {}\r\n",
            "Content-Type: text/html; charset=utf-8\r\n",
            "Content-Length: {}\r\n",
            "Cache-Control: no-store\r\n",
            "Connection: close\r\n",
            "\r\n",
            "{}"
        ),
        status,
        body.len(),
        body
    );
    stream
        .write_all(response.as_bytes())
        .await
        .map_err(|error| OpenAiAuthError::CallbackRejected(error.to_string()))
}
