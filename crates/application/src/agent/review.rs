use std::{io, path::PathBuf, sync::Arc};

use async_channel::Sender;
use magenta_core::{
    AgentApprovalDecision, AgentSessionState, AgentSessionStore, MessageId, WorkspaceError,
    WorkspaceSessionAccess,
};
use smol::lock::Mutex;

use super::{ApprovalResponse, questions::OwnerQuestions};

#[derive(Clone)]
pub struct AgentApprovalController {
    // Restoring a review never recreates the agent's tool approval channel.
    sender: Option<Sender<ApprovalResponse>>,
    review: Option<AgentReviewHandle>,
    owner_questions: OwnerQuestions,
}

impl AgentApprovalController {
    pub(super) fn live(
        sender: Sender<ApprovalResponse>,
        review: Option<AgentReviewHandle>,
    ) -> Self {
        Self {
            sender: Some(sender),
            review,
            owner_questions: OwnerQuestions::default(),
        }
    }

    pub(super) fn interrupted(
        workspace: Arc<dyn WorkspaceSessionAccess>,
        store: Arc<dyn AgentSessionStore>,
        root: PathBuf,
        session_id: String,
        assistant_message_id: MessageId,
    ) -> Self {
        let review = AgentReviewHandle::with_phase(
            workspace,
            store,
            root,
            session_id,
            assistant_message_id,
            Phase::Interrupted,
        );
        Self {
            sender: None,
            review: Some(review),
            owner_questions: OwnerQuestions::default(),
        }
    }

    /// True only for a review rediscovered after startup. No agent is running.
    #[must_use]
    pub const fn is_recovered_review(&self) -> bool {
        self.sender.is_none()
    }

    /// Approved file and directory names verified against the saved overlay.
    #[must_use]
    pub fn recovered_workspace_paths(&self) -> Option<Arc<[String]>> {
        self.review.as_ref()?.state.try_lock()?.paths.clone()
    }

    /// Read a single verified file for the workbench without dispatching a tool.
    ///
    /// # Errors
    /// Returns an error if the path is outside the pending review or the
    /// original file or staged content can no longer be verified.
    pub async fn preview_workspace_change(
        &self,
        path: String,
    ) -> Result<Option<magenta_core::AgentWorkspaceChange>, WorkspaceError> {
        let review = self.review.as_ref().ok_or_else(no_review)?;
        {
            let state = review.state.try_lock().ok_or_else(no_review)?;
            if state.phase != Phase::Ready
                || !state
                    .paths
                    .as_ref()
                    .is_some_and(|paths| paths.contains(&path))
            {
                return Err(no_review());
            }
        }
        review
            .workspace
            .preview_session_change(review.root.clone(), review.session_id.clone(), path)
            .await
    }

    pub fn decide(&self, request_id: impl Into<String>, decision: AgentApprovalDecision) -> bool {
        self.sender.as_ref().is_some_and(|sender| {
            sender
                .try_send(ApprovalResponse {
                    request_id: request_id.into(),
                    decision,
                })
                .is_ok()
        })
    }

    /// Delivers a single reply to the matching question in this live run.
    #[must_use]
    pub fn reply_to_owner_question(&self, question: usize, reply: &str) -> bool {
        self.owner_questions.reply(question, reply)
    }

    pub(super) fn owner_questions(&self) -> OwnerQuestions {
        self.owner_questions.clone()
    }

    #[must_use]
    pub fn has_pending_workspace_review(&self) -> bool {
        self.review
            .as_ref()
            .is_some_and(AgentReviewHandle::is_pending)
    }

    #[must_use]
    pub fn is_workspace_review_for(&self, message_id: MessageId) -> bool {
        self.review
            .as_ref()
            .is_some_and(|review| review.is_pending() && review.assistant_message_id == message_id)
    }

    /// The host operation succeeded but its terminal database write needs retry.
    #[must_use]
    pub fn unsaved_review_decision(&self) -> Option<AgentSessionState> {
        let state = self.review.as_ref()?.state.try_lock()?;
        if let Phase::Saving(decision) = state.phase {
            Some(decision)
        } else {
            None
        }
    }

    /// Inspect a stopped response, or finish recording an earlier decision.
    ///
    /// # Errors
    /// Returns an error when the session cannot be inspected or persisted.
    pub async fn finish_workspace_review(&self) -> Result<(), WorkspaceError> {
        if let Some(review) = &self.review {
            review.finish().await?;
        }
        Ok(())
    }

    /// Apply the approved edits after a successful review check.
    ///
    /// # Errors
    /// Returns an error when the session is unavailable, the host has changed
    /// or the decision could not be saved.
    pub async fn apply_workspace_changes(&self) -> Result<Vec<String>, WorkspaceError> {
        let review = self.review.as_ref().ok_or_else(no_review)?;
        let mut state = review.state.lock().await;
        if state.phase != Phase::Ready {
            return Err(no_review());
        }
        let changes = review
            .workspace
            .apply_session(review.root.clone(), review.session_id.clone())
            .await?;
        review
            .save_decision(&mut state, AgentSessionState::Applied)
            .await?;
        drop(state);
        Ok(changes)
    }

    /// Discard pending edits, including a review whose inspection failed.
    ///
    /// # Errors
    /// Returns an error when the session cannot be closed or recorded.
    pub async fn discard_workspace_changes(&self) -> Result<(), WorkspaceError> {
        let review = self.review.as_ref().ok_or_else(no_review)?;
        let mut state = review.state.lock().await;
        review.discard(&mut state).await
    }
}

fn no_review() -> WorkspaceError {
    WorkspaceError::new(io::Error::other("no pending workspace review"))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Open,
    Interrupted,
    Ready,
    // Once the host operation succeeded, retry only the state write. This
    // prevents an I/O error from enabling a second Apply or a false Discard.
    Saving(AgentSessionState),
    Closed,
}

struct ReviewState {
    phase: Phase,
    paths: Option<Arc<[String]>>,
}

#[derive(Clone)]
pub struct AgentReviewHandle {
    workspace: Arc<dyn WorkspaceSessionAccess>,
    store: Arc<dyn AgentSessionStore>,
    root: PathBuf,
    pub(super) session_id: String,
    assistant_message_id: MessageId,
    state: Arc<Mutex<ReviewState>>,
}

impl AgentReviewHandle {
    pub(super) fn new(
        workspace: Arc<dyn WorkspaceSessionAccess>,
        store: Arc<dyn AgentSessionStore>,
        root: PathBuf,
        session_id: String,
        assistant_message_id: MessageId,
    ) -> Self {
        Self::with_phase(
            workspace,
            store,
            root,
            session_id,
            assistant_message_id,
            Phase::Open,
        )
    }

    fn with_phase(
        workspace: Arc<dyn WorkspaceSessionAccess>,
        store: Arc<dyn AgentSessionStore>,
        root: PathBuf,
        session_id: String,
        assistant_message_id: MessageId,
        phase: Phase,
    ) -> Self {
        Self {
            workspace,
            store,
            root,
            session_id,
            assistant_message_id,
            state: Arc::new(Mutex::new(ReviewState { phase, paths: None })),
        }
    }

    fn is_pending(&self) -> bool {
        self.state
            .try_lock()
            .is_some_and(|state| state.phase == Phase::Ready)
    }

    pub(super) async fn finish(&self) -> Result<(), WorkspaceError> {
        let mut state = self.state.lock().await;
        let has_changes = match state.phase {
            Phase::Ready | Phase::Closed => return Ok(()),
            Phase::Saving(decision) => return self.save_decision(&mut state, decision).await,
            Phase::Interrupted => {
                let paths = self
                    .workspace
                    .restore_session(self.root.clone(), self.session_id.clone())
                    .await?;
                state.phase = Phase::Open;
                let changed = !paths.is_empty();
                state.paths = Some(paths.into());
                changed
            }
            Phase::Open => {
                let changed = self
                    .workspace
                    .session_has_changes(self.root.clone(), self.session_id.clone())
                    .await?;
                if changed {
                    state.paths = self
                        .workspace
                        .review_session_paths(self.root.clone(), self.session_id.clone())
                        .await?
                        .map(Into::into);
                }
                changed
            }
        };
        if !has_changes {
            return self.discard(&mut state).await;
        }
        self.persist(AgentSessionState::AwaitingReview).await?;
        state.phase = Phase::Ready;
        drop(state);
        Ok(())
    }

    async fn discard(&self, state: &mut ReviewState) -> Result<(), WorkspaceError> {
        if matches!(state.phase, Phase::Saving(_) | Phase::Closed) {
            return Err(no_review());
        }
        // A missing project or unverifiable overlay never opened. It can
        // still be dismissed by retiring the durable session record alone.
        if state.phase != Phase::Interrupted {
            self.workspace
                .discard_session(self.root.clone(), self.session_id.clone())
                .await?;
        }
        self.save_decision(state, AgentSessionState::Discarded)
            .await
    }

    async fn save_decision(
        &self,
        state: &mut ReviewState,
        decision: AgentSessionState,
    ) -> Result<(), WorkspaceError> {
        state.phase = Phase::Saving(decision);
        self.persist(decision).await?;
        state.phase = Phase::Closed;
        Ok(())
    }

    async fn persist(&self, state: AgentSessionState) -> Result<(), WorkspaceError> {
        self.store
            .set_session_state(self.root.clone(), self.session_id.clone(), state)
            .await
            .map_err(WorkspaceError::new)
    }
}
