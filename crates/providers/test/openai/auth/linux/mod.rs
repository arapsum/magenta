mod live;

use std::{
    io::Write as _,
    os::unix::fs::PermissionsExt as _,
    path::Path,
    process::{Command, Stdio},
};

use futures_util::io::AsyncReadExt as _;
use magenta_core::ModelCatalog as _;

use super::*;
use crate::OpenAiProvider;

const PHASE: &str = "MAGENTA_TEST_SECRET_SERVICE_PHASE";
const TEST: &str = "openai::auth::tests::linux::linux_keyring_lifecycle";

// No service directories: a credential lookup must fail until we explicitly
// start the disposable daemon. Do not let the host session activate anything.
const PRIVATE_BUS: &str = r#"<busconfig>
    <type>session</type>
    <listen>unix:tmpdir=/tmp</listen>
    <auth>EXTERNAL</auth>
    <policy context="default">
        <allow send_destination="*" />
        <allow receive_sender="*" />
        <allow own="*" />
    </policy>
</busconfig>"#;

#[test]
#[ignore = "requires Linux D-Bus, GNOME Keyring and loopback sockets"]
fn linux_keyring_lifecycle() {
    run_isolated(TEST, run_phase);
}

fn run_isolated(test: &str, run: fn(&str, &Path)) {
    if let Ok(phase) = std::env::var(PHASE) {
        let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
        let runtime = std::path::PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap());
        assert_eq!(
            std::fs::read_to_string(home.join("private.conf")).unwrap(),
            PRIVATE_BUS
        );
        assert_eq!(runtime.parent(), Some(home.as_path()));
        run(&phase, &runtime);
        std::fs::write(home.join(phase), b"ok").unwrap();
        return;
    }
    let password = random_urlsafe(32);
    let profile = tempfile::Builder::new()
        .permissions(std::fs::Permissions::from_mode(0o700))
        .tempdir()
        .unwrap();
    let config = profile.path().join("private.conf");
    std::fs::write(&config, PRIVATE_BUS).unwrap();
    for phase in ["login", "restore", "disconnect", "signed-out"] {
        let runtime = tempfile::tempdir_in(profile.path()).unwrap();
        let browser =
            (test == live::TEST && phase == "login").then(|| live::browser_socket(runtime.path()));
        let timeout = if browser.is_some() { "400s" } else { "90s" };
        let mut child = Command::new("dbus-run-session")
            .arg(format!("--config-file={}", config.display()))
            .args(["--", "timeout", timeout])
            .arg(std::env::current_exe().unwrap())
            .args(["--exact", test, "--ignored", "--nocapture"])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", profile.path())
            .env("XDG_CONFIG_HOME", profile.path().join("config"))
            .env("XDG_DATA_HOME", profile.path().join("data"))
            .env("XDG_RUNTIME_DIR", runtime.path())
            .env(PHASE, phase)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(password.as_bytes())
            .unwrap();
        if let Some(socket) = browser {
            live::open_browser(&socket);
        }
        let status = child.wait().unwrap();
        assert!(status.success(), "{phase} exited with {status}");
        assert!(
            profile.path().join(phase).is_file(),
            "missing {phase} result"
        );
    }
}

fn start_keyring(runtime: &Path) {
    // The parent supplies one random unlock password over a private pipe.
    let status = Command::new("gnome-keyring-daemon")
        .args(["--unlock", "--components=secrets", "--control-directory"])
        .arg(runtime.join("keyring"))
        .stdin(Stdio::inherit())
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success());
    assert!(
        Command::new("gdbus")
            .args([
                "wait",
                "--session",
                "--timeout=10",
                "org.freedesktop.secrets"
            ])
            .status()
            .unwrap()
            .success()
    );
}

fn run_phase(phase: &str, runtime: &Path) {
    let provider =
        OpenAiProvider::with_client(http_client::FakeHttpClient::create(|request| async move {
            Ok(mock_http(request).await)
        }));
    assert_eq!(
        smol::block_on(provider.restore()).unwrap_err().kind,
        ProviderErrorKind::CredentialStore
    );
    start_keyring(runtime);
    smol::block_on(async {
        match phase {
            "login" => {
                assert!(provider.restore().await.unwrap().is_none());
                let session = provider.begin_login().await.unwrap();
                let url = Url::parse(&session.authorization_url).unwrap();
                let state = url.query_pairs().find(|(key, _)| key == "state").unwrap().1;
                let (account, ()) = smol::future::zip(session.completion, callback(&state)).await;
                assert_eq!(account.unwrap().provider, openai_provider());
                assert_eq!(provider.auth.access_token().await.unwrap(), "sample-access");
            }
            "restore" => {
                assert!(provider.restore().await.unwrap().is_some());
                assert_eq!(provider.models().await.unwrap().len(), 1);
                assert_eq!(
                    provider.auth.access_token().await.unwrap(),
                    "refreshed-access"
                );
            }
            "disconnect" => {
                assert!(provider.restore().await.unwrap().is_some());
                assert_eq!(
                    provider.auth.access_token().await.unwrap(),
                    "refreshed-access"
                );
                let pending = provider.begin_login().await.unwrap();
                let url = Url::parse(&pending.authorization_url).unwrap();
                let state = url.query_pairs().find(|(key, _)| key == "state").unwrap().1;
                provider.sign_out().await.unwrap();
                let (result, ()) = smol::future::zip(pending.completion, callback(&state)).await;
                assert_eq!(
                    result.unwrap_err().kind,
                    ProviderErrorKind::AuthenticationRequired
                );
                assert!(provider.auth.access_token().await.is_err());
            }
            "signed-out" => {
                assert!(provider.restore().await.unwrap().is_none());
                provider.sign_out().await.unwrap();
            }
            _ => unreachable!(),
        }
    });
}

async fn callback(state: &str) {
    let rejected = send_callback("previous-attempt").await;
    assert!(rejected.starts_with("HTTP/1.1 400"));
    assert!(rejected.contains("no longer active"));
    let response = send_callback(state).await;
    assert!(response.starts_with("HTTP/1.1 200"));
    assert!(response.contains("Cache-Control: no-store"));
    assert!(response.contains("Return to Magenta to check your sign-in"));
}

async fn send_callback(state: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", CALLBACK_PORT))
        .await
        .unwrap();
    stream.write_all(
        format!("GET {CALLBACK_PATH}?code=test-code&state={state} HTTP/1.1\r\nHost: localhost\r\n\r\n").as_bytes()
    ).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response
}

async fn mock_http(
    mut request: http_client::Request<http_client::AsyncBody>,
) -> http_client::Response<http_client::AsyncBody> {
    let mut status = 200;
    let json = match request.uri().path() {
        "/oauth/token" => {
            let body = http::read_limited(request.body_mut(), 4096).await.unwrap();
            let fields =
                url::form_urlencoded::parse(&body).collect::<std::collections::HashMap<_, _>>();
            match fields["grant_type"].as_ref() {
                "authorization_code" => {
                    assert_eq!(fields["code"], "test-code");
                    assert_eq!(fields["redirect_uri"], redirect_uri());
                    assert!(!fields["code_verifier"].is_empty());
                    serde_json::json!({"access_token":"sample-access","refresh_token":"sample-refresh","expires_in":3600})
                }
                "refresh_token" => {
                    assert_eq!(fields["refresh_token"], "sample-refresh");
                    serde_json::json!({"access_token":"refreshed-access","expires_in":3600})
                }
                _ => unreachable!(),
            }
        }
        "/backend-api/codex/models" => match request.headers()["authorization"].to_str().unwrap() {
            "Bearer sample-access" => {
                status = 401;
                serde_json::json!({})
            }
            "Bearer refreshed-access" => {
                serde_json::json!({"models":[{"slug":"test-model","visibility":"list"}]})
            }
            _ => unreachable!(),
        },
        _ => unreachable!(),
    };
    http_client::Response::builder()
        .status(status)
        .body(http_client::AsyncBody::from(json.to_string()))
        .unwrap()
}
