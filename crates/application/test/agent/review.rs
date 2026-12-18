use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use magenta_core::{
    AgentDataFuture, AgentSession, AgentSessionState, AgentSessionStore, MessageId,
    WorkspaceFuture, WorkspaceMutation, WorkspaceOperation, WorkspacePreview,
};

use super::*;

struct ReviewWorkspace {
    has_changes: bool,
}

impl WorkspaceAccess for ReviewWorkspace {
    fn prepare(
        &self,
        _: PathBuf,
        _: WorkspaceOperation,
        _: bool,
    ) -> WorkspaceFuture<WorkspacePreview> {
        unreachable!("review lifecycle tests do not execute workspace tools")
    }

    fn commit(&self, _: PathBuf, _: WorkspaceMutation) -> WorkspaceFuture<String> {
        unreachable!("review lifecycle tests do not commit workspace tools")
    }
}

impl WorkspaceSessionAccess for ReviewWorkspace {
    fn ensure_session_available(&self, _: PathBuf) -> WorkspaceFuture<()> {
        Box::pin(async { Ok(()) })
    }

    fn start_session(&self, _: PathBuf, _: String) -> WorkspaceFuture<PathBuf> {
        Box::pin(async { Ok(PathBuf::from("review.db")) })
    }

    fn session_has_changes(&self, _: PathBuf, _: String) -> WorkspaceFuture<bool> {
        let has_changes = self.has_changes;
        Box::pin(async move { Ok(has_changes) })
    }

    fn apply_session(&self, _: PathBuf, _: String) -> WorkspaceFuture<Vec<String>> {
        Box::pin(async { Ok(Vec::new()) })
    }

    fn discard_session(&self, _: PathBuf, _: String) -> WorkspaceFuture<()> {
        Box::pin(async { Ok(()) })
    }
}

#[derive(Default)]
struct ReviewStore {
    states: Mutex<Vec<AgentSessionState>>,
    fail_write: std::sync::atomic::AtomicBool,
}

impl AgentSessionStore for ReviewStore {
    fn create_session(&self, _: PathBuf, _: AgentSession) -> AgentDataFuture<()> {
        Box::pin(async { Ok(()) })
    }

    fn set_session_state(
        &self,
        _: PathBuf,
        _: String,
        state: AgentSessionState,
    ) -> AgentDataFuture<()> {
        if self
            .fail_write
            .swap(false, std::sync::atomic::Ordering::SeqCst)
        {
            return Box::pin(async {
                Err(magenta_core::StorageError::new(
                    magenta_core::StorageErrorKind::Unavailable,
                    std::io::Error::other("write failed"),
                ))
            });
        }
        self.states.lock().unwrap().push(state);
        Box::pin(async { Ok(()) })
    }

    fn session(&self, _: PathBuf, _: String) -> AgentDataFuture<Option<AgentSession>> {
        Box::pin(async { Ok(None) })
    }
}

fn controller(has_changes: bool) -> (AgentApprovalController, Arc<ReviewStore>) {
    let store = Arc::new(ReviewStore::default());
    let review = AgentReviewHandle::new(
        Arc::new(ReviewWorkspace { has_changes }),
        store.clone(),
        PathBuf::from("workspace"),
        "session".to_owned(),
        MessageId::new(7),
    );
    let (sender, _receiver) = async_channel::unbounded();
    (AgentApprovalController::live(sender, Some(review)), store)
}

#[test]
fn review_is_not_pending_until_staged_changes_are_confirmed() {
    smol::block_on(async {
        let (controller, store) = controller(true);

        assert!(!controller.has_pending_workspace_review());
        controller.finish_workspace_review().await.unwrap();
        assert!(controller.has_pending_workspace_review());
        assert_eq!(
            *store.states.lock().unwrap(),
            vec![AgentSessionState::AwaitingReview]
        );
    });
}

#[test]
fn an_empty_review_session_is_discarded_without_prompting() {
    smol::block_on(async {
        let (controller, store) = controller(false);

        controller.finish_workspace_review().await.unwrap();
        assert!(!controller.has_pending_workspace_review());
        assert_eq!(
            *store.states.lock().unwrap(),
            vec![AgentSessionState::Discarded]
        );
    });
}

#[test]
fn a_failed_decision_write_can_only_retry_persistence() {
    smol::block_on(async {
        let (controller, store) = controller(true);
        assert!(controller.apply_workspace_changes().await.is_err());
        controller.finish_workspace_review().await.unwrap();
        store
            .fail_write
            .store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(controller.apply_workspace_changes().await.is_err());
        assert_eq!(
            controller.unsaved_review_decision(),
            Some(AgentSessionState::Applied)
        );
        assert!(controller.apply_workspace_changes().await.is_err());
        assert!(controller.discard_workspace_changes().await.is_err());

        controller.finish_workspace_review().await.unwrap();
        assert_eq!(controller.unsaved_review_decision(), None);
        assert!(!controller.has_pending_workspace_review());
        assert!(controller.apply_workspace_changes().await.is_err());
        assert_eq!(
            *store.states.lock().unwrap(),
            vec![
                AgentSessionState::AwaitingReview,
                AgentSessionState::Applied
            ]
        );
    });
}

#[test]
fn recovery_checks_the_entire_session_id() {
    use super::recovery::session_message_id;
    assert_eq!(
        session_message_id("conversation-3-message-7-attempt-128-1", 3),
        Some(MessageId::new(7))
    );
    for id in [
        "conversation-30-message-7-attempt-128-1",
        "conversation-3-message-7",
        "conversation-3-message-7-attempt-123-1/../../bad",
        "conversation-3-message-+7-attempt-128-1",
        "conversation-3-message-7-attempt--1",
        "conversation-3-message-7-attempt-123-",
    ] {
        assert_eq!(session_message_id(id, 3), None, "{id}");
    }
}

#[test]
fn an_unverified_review_can_only_be_rechecked_or_discarded() {
    smol::block_on(async {
        let store = Arc::new(ReviewStore::default());
        let controller = AgentApprovalController::interrupted(
            Arc::new(ReviewWorkspace { has_changes: true }),
            store.clone(),
            PathBuf::from("workspace"),
            "session".to_owned(),
            MessageId::new(7),
        );
        assert!(controller.is_recovered_review());
        assert!(!controller.decide("old-tool", magenta_core::AgentApprovalDecision::Reject));
        assert!(controller.finish_workspace_review().await.is_err());
        assert!(controller.finish_workspace_review().await.is_err());
        assert!(!controller.has_pending_workspace_review());
        assert!(controller.apply_workspace_changes().await.is_err());
        assert!(
            controller
                .preview_workspace_change("src/main.rs".to_owned())
                .await
                .is_err()
        );
        controller.discard_workspace_changes().await.unwrap();
        assert_eq!(
            *store.states.lock().unwrap(),
            vec![AgentSessionState::Discarded]
        );
    });
}
