use std::os::unix::net::UnixDatagram;

use super::*;

pub(super) const TEST: &str = "openai::auth::tests::linux::live::linux_live_sign_in";

#[test]
#[ignore = "interactive ChatGPT sign-in, requires MAGENTA_LIVE_AUTH=1 and a browser"]
fn linux_live_sign_in() {
    if std::env::var_os(PHASE).is_none() {
        assert_eq!(
            std::env::var("MAGENTA_LIVE_AUTH").as_deref(),
            Ok("1"),
            "set MAGENTA_LIVE_AUTH=1 to authorize an interactive test"
        );
    }
    run_isolated(TEST, live_phase);
}

// Only the parent has access to the desktop browser. Pass the authorization
// URL through a private socket so test output never contains the URL or state.
pub(super) fn browser_socket(runtime: &Path) -> UnixDatagram {
    let socket = UnixDatagram::bind(runtime.join("browser")).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    socket
}

pub(super) fn open_browser(socket: &UnixDatagram) {
    let mut bytes = [0_u8; 4096];
    let size = socket.recv(&mut bytes).unwrap();
    let url = std::str::from_utf8(&bytes[..size]).unwrap();
    assert!(
        url.strip_prefix(AUTHORIZE_URL)
            .is_some_and(|query| query.starts_with('?'))
    );
    let status = Command::new("xdg-open")
        .arg(url)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "could not open the sign-in browser");
    eprintln!("Finish signing in through the browser.");
}

fn checked<T>(result: Result<T, ProviderError>) -> T {
    result.unwrap_or_else(|error| {
        panic!(
            "provider operation failed: {:?} {:?}",
            error.kind, error.diagnostic
        )
    })
}

fn live_phase(phase: &str, runtime: &Path) {
    let provider = OpenAiProvider::new();
    assert!(
        matches!(smol::block_on(provider.restore()), Err(error) if error.kind == ProviderErrorKind::CredentialStore)
    );
    start_keyring(runtime);
    smol::block_on(async {
        let account = checked(provider.restore().await);
        match phase {
            "login" => {
                assert!(account.is_none());
                let session = checked(provider.begin_login().await);
                UnixDatagram::unbound()
                    .unwrap()
                    .send_to(
                        session.authorization_url.as_bytes(),
                        runtime.join("browser"),
                    )
                    .unwrap();
                checked(session.completion.await);
                assert_ne!(
                    checked(provider.models().await),
                    Vec::<magenta_core::ModelDescriptor>::new()
                );
                eprintln!("Sign-in and live model discovery passed.");
            }
            "restore" => {
                assert!(account.is_some());
                assert_ne!(
                    checked(provider.models().await),
                    Vec::<magenta_core::ModelDescriptor>::new()
                );
                eprintln!("Restored the account and fetched live models after restart.");
            }
            "disconnect" => {
                assert!(account.is_some());
                checked(provider.sign_out().await);
            }
            "signed-out" => {
                assert!(account.is_none());
                eprintln!("Confirmed sign-out after restart.");
            }
            _ => unreachable!(),
        }
    });
}
