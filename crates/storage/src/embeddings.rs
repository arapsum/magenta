//! Lazy, local sentence embeddings. A cold model loads on a worker. Project
//! operations can use lexical matching throughout a download or offline retry.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use fastembed::{EmbeddingModel, TextEmbedding, TextInitOptions};
use magenta_core::{AgentDataFuture, EmbeddingProvider, StorageError, StorageErrorKind};
use parking_lot::Mutex;

const DIMENSIONS: usize = 384;
const RETRY_DELAY: Duration = Duration::from_secs(60);

#[derive(Default)]
enum ModelState<T> {
    #[default]
    Cold,
    Loading,
    RetryAfter(Instant),
    Ready(Arc<Mutex<T>>),
}

impl<T: Send + 'static> ModelState<T> {
    // Share one load across projects. Neither inference nor network I/O
    // holds the lock used to check readiness.
    fn get_or_start(
        state: &Arc<Mutex<Self>>,
        load: impl FnOnce() -> Result<T, StorageError> + Send + 'static,
    ) -> Option<Arc<Mutex<T>>> {
        let mut current = state.lock();
        match &*current {
            Self::Ready(model) => return Some(model.clone()),
            Self::Loading => return None,
            Self::RetryAfter(next) if Instant::now() < *next => return None,
            Self::RetryAfter(_) | Self::Cold => *current = Self::Loading,
        }
        drop(current);
        let state = state.clone();
        smol::unblock(move || {
            let next = match load() {
                Ok(model) => Self::Ready(Arc::new(Mutex::new(model))),
                Err(_) => {
                    tracing::warn!("Local embedding model unavailable, using text matching");
                    Self::RetryAfter(Instant::now() + RETRY_DELAY)
                }
            };
            *state.lock() = next;
        })
        .detach();
        None
    }
}

#[derive(Clone)]
pub struct LocalEmbeddingProvider {
    cache_directory: Arc<PathBuf>,
    model: Arc<Mutex<ModelState<TextEmbedding>>>,
}

impl LocalEmbeddingProvider {
    #[must_use]
    pub fn new(cache_directory: PathBuf) -> Self {
        Self {
            cache_directory: Arc::new(cache_directory),
            model: Arc::default(),
        }
    }
}

impl EmbeddingProvider for LocalEmbeddingProvider {
    fn dimensions(&self) -> usize {
        DIMENSIONS
    }

    fn embed(&self, texts: Vec<String>) -> AgentDataFuture<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Box::pin(async { Ok(Vec::new()) });
        }
        let cache_directory = Arc::clone(&self.cache_directory);
        let Some(model) =
            ModelState::get_or_start(&self.model, move || load_model(&cache_directory))
        else {
            return Box::pin(async {
                Err(super::failure(
                    StorageErrorKind::Unavailable,
                    "embedding model is not ready",
                ))
            });
        };
        Box::pin(smol::unblock(move || {
            model.lock().embed(texts, Some(32)).map_err(embedding_error)
        }))
    }
}

fn load_model(cache: &Path) -> Result<TextEmbedding, StorageError> {
    std::fs::create_dir_all(cache).map_err(super::unavailable)?;
    let options = TextInitOptions::new(EmbeddingModel::AllMiniLML6V2)
        .with_cache_dir(cache.to_path_buf())
        .with_show_download_progress(false)
        .with_intra_threads(2);
    TextEmbedding::try_new(options).map_err(embedding_error)
}

fn embedding_error(error: fastembed::Error) -> StorageError {
    StorageError::new(StorageErrorKind::Unavailable, error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn one_background_load_serves_all_callers_without_waiting() {
        let state = Arc::<Mutex<ModelState<usize>>>::default();
        let (release, wait) = mpsc::channel();
        assert!(
            ModelState::get_or_start(&state, move || {
                wait.recv_timeout(Duration::from_secs(5)).unwrap();
                Ok(42)
            })
            .is_none()
        );
        assert!(matches!(*state.lock(), ModelState::Loading));
        let another = state.clone();
        assert!(ModelState::get_or_start(&another, || panic!("duplicate load")).is_none());
        release.send(()).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(model) = ModelState::get_or_start(&another, || panic!("model lost")) {
                assert_eq!(*model.lock(), 42);
                break;
            }
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn failed_model_download_does_not_retry_for_every_source_file() {
        let state = Arc::new(Mutex::new(ModelState::<usize>::RetryAfter(
            Instant::now() + RETRY_DELAY,
        )));
        assert!(ModelState::get_or_start(&state, || panic!("retried too early")).is_none());
        assert!(matches!(*state.lock(), ModelState::RetryAfter(_)));
    }
}
