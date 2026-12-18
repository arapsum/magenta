use std::sync::{
    Mutex as StdMutex,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};

use futures_util::future::{Either, select};

use super::*;

struct TestStore {
    value: StdMutex<Option<String>>,
    pause_save: Option<(smol::channel::Sender<()>, smol::channel::Receiver<()>)>,
    read_only: AtomicBool,
    saves: AtomicUsize,
}

impl TestStore {
    fn new() -> Self {
        Self {
            value: StdMutex::new(Some(
                r#"{"access_token":"sample","refresh_token":"refresh"}"#.to_owned(),
            )),
            pause_save: None,
            read_only: AtomicBool::new(false),
            saves: AtomicUsize::new(0),
        }
    }

    fn auth(self: &Arc<Self>) -> OpenAiAuth {
        let client = http_client::FakeHttpClient::create(|_| async {
            Ok(http_client::Response::builder()
                .status(200)
                .body(http_client::AsyncBody::from(
                    r#"{"access_token":"rotated","expires_in":3600}"#.to_owned(),
                ))
                .unwrap())
        });
        OpenAiAuth::with_store(client, self.clone())
    }
}

impl CredentialStore for TestStore {
    fn load(&self) -> Result<Option<String>, String> {
        Ok(self.value.lock().unwrap().clone())
    }

    fn save(&self, value: &str) -> Result<(), String> {
        if self.read_only.load(Ordering::SeqCst) {
            return Err("locked".to_owned());
        }
        if let Some((started, release)) = &self.pause_save {
            started.send_blocking(()).unwrap();
            release.recv_blocking().unwrap();
        }
        self.saves.fetch_add(1, Ordering::SeqCst);
        *self.value.lock().unwrap() = Some(value.to_owned());
        Ok(())
    }

    fn delete(&self) -> Result<(), String> {
        if self.read_only.load(Ordering::SeqCst) {
            return Err("locked".to_owned());
        }
        self.value.lock().unwrap().take();
        Ok(())
    }
}

#[test]
fn disconnect_waits_for_a_canceled_refresh_to_finish_writing() {
    smol::block_on(async {
        let (started, waiting) = smol::channel::bounded(1);
        let (release, paused) = smol::channel::bounded(1);
        let store = Arc::new(TestStore {
            pause_save: Some((started, paused)),
            ..TestStore::new()
        });
        let auth = store.auth();
        auth.restore_inner().await.unwrap().unwrap();
        let mut refresh = Box::pin(auth.force_refresh("sample"));
        match select(waiting.recv().boxed(), refresh.as_mut()).await {
            Either::Left((ready, _)) => ready.unwrap(),
            Either::Right(_) => panic!("refresh returned before the keyring write"),
        }
        drop(refresh);
        let mut logout = Box::pin(auth.sign_out_inner());
        let pending = smol::future::poll_once(&mut logout).await.is_none();
        let serialized = auth.state.try_lock().is_none();
        release.send(()).await.unwrap();
        assert!(pending && serialized);
        logout.await.unwrap();
        assert_eq!(store.saves.load(Ordering::SeqCst), 1);
        assert!(store.load().unwrap().is_none());
        assert_eq!(
            auth.force_refresh("sample").await.unwrap_err().kind,
            ProviderErrorKind::AuthenticationRequired
        );
    });
}

#[test]
fn concurrent_rejections_only_rotate_the_same_token_once() {
    smol::block_on(async {
        let store = Arc::new(TestStore::new());
        let auth = store.auth();
        auth.restore_inner().await.unwrap().unwrap();
        let (first, second) = Box::pin(smol::future::zip(
            auth.force_refresh("sample"),
            auth.force_refresh("sample"),
        ))
        .await;
        assert_eq!(first.unwrap(), "rotated");
        assert_eq!(second.unwrap(), "rotated");
        assert_eq!(store.saves.load(Ordering::SeqCst), 1);
    });
}

#[test]
fn failed_keyring_writes_are_reported_and_disconnect_can_be_retried() {
    smol::block_on(async {
        let store = Arc::new(TestStore::new());
        let auth = store.auth();
        auth.restore_inner().await.unwrap().unwrap();
        store.read_only.store(true, Ordering::SeqCst);
        assert_eq!(
            auth.force_refresh("sample").await.unwrap_err().kind,
            ProviderErrorKind::CredentialStore
        );
        assert_eq!(auth.access_token().await.unwrap(), "sample");
        assert_eq!(
            auth.sign_out_inner().await.unwrap_err().kind,
            ProviderErrorKind::CredentialStore
        );
        assert!(auth.access_token().await.is_err());
        assert!(store.load().unwrap().is_some());
        store.read_only.store(false, Ordering::SeqCst);
        auth.sign_out_inner().await.unwrap();
        assert!(store.load().unwrap().is_none());
    });
}
