use std::{
    collections::{BTreeMap, HashSet},
    io,
    path::{Path, PathBuf},
};

use magenta_core::{
    AgentSession, AgentSessionState, Conversation, ConversationMode, ConversationSummary,
    MessageId, MessageRole, MessageStatus, StorageError, StoredMessage, WorkspaceError,
};

use super::{AgentApprovalController, RunWorkspaceAgent};

/// Existing history and a review-only controller. There is no provider stream.
pub struct RecoveredWorkspaceReview {
    pub conversation: Conversation,
    pub assistant: StoredMessage,
    pub controller: AgentApprovalController,
}

/// Isolate a project whose session database cannot be read from the rest of history.
#[derive(Default)]
pub struct WorkspaceReviewRecovery {
    pub reviews: Vec<RecoveredWorkspaceReview>,
    pub unavailable_projects: Vec<PathBuf>,
}

impl RunWorkspaceAgent {
    /// Discover unresolved edits after history has recovered interrupted turns.
    /// A failed overlay check still yields a controller for retry or discard.
    /// No provider, indexer, tool execution or approval replay is involved.
    pub async fn recover_workspace_reviews(
        &self,
        summaries: &[ConversationSummary],
    ) -> WorkspaceReviewRecovery {
        let mut result = WorkspaceReviewRecovery::default();
        let Some((workspace, store)) = &self.workspace_sessions else {
            return result;
        };
        // A folder can be absent from the project shortcuts, or from disk.
        // Use its saved path verbatim to find its local session database.
        let mut projects = BTreeMap::<_, HashSet<_>>::new();
        for summary in summaries {
            if summary.mode == ConversationMode::Agent
                && let Some(root) = &summary.workspace_root
            {
                projects.entry(root).or_default().insert(summary.id);
            }
        }
        for (root, conversations) in projects {
            let Ok(sessions) = store.pending_sessions(root.clone()).await else {
                result.unavailable_projects.push(root.clone());
                continue;
            };
            for session in sessions {
                if !conversations.contains(&session.conversation_id) {
                    continue;
                }
                let (conversation, assistant) = match self.review_target(root, &session).await {
                    Ok(Some(target)) => target,
                    Ok(None) => continue,
                    Err(_) => {
                        result.unavailable_projects.push(root.clone());
                        break;
                    }
                };
                let controller = AgentApprovalController::interrupted(
                    workspace.clone(),
                    store.clone(),
                    root.clone(),
                    session.id,
                    assistant.message.id,
                );
                if controller.finish_workspace_review().await.is_ok()
                    && !controller.has_pending_workspace_review()
                {
                    // An interrupted read-only response has no edits to review.
                    continue;
                }
                result.reviews.push(RecoveredWorkspaceReview {
                    conversation,
                    assistant,
                    controller,
                });
            }
        }
        result
    }

    // Failed restores (including missing folders) do not own a live overlay.
    // Check the durable records too before creating a new turn in this project.
    pub(crate) async fn ensure_review_available(&self, root: &Path) -> Result<(), WorkspaceError> {
        let Some((workspace, store)) = &self.workspace_sessions else {
            return Ok(());
        };
        workspace
            .ensure_session_available(root.to_path_buf())
            .await?;
        let sessions = store
            .pending_sessions(root.to_path_buf())
            .await
            .map_err(WorkspaceError::new)?;
        for session in sessions {
            if self
                .review_target(root, &session)
                .await
                .map_err(WorkspaceError::new)?
                .is_some()
            {
                return Err(WorkspaceError::new(io::Error::other(
                    "project has an unfinished file review",
                )));
            }
        }
        Ok(())
    }

    async fn review_target(
        &self,
        root: &Path,
        session: &AgentSession,
    ) -> Result<Option<(Conversation, StoredMessage)>, StorageError> {
        if !matches!(
            session.state,
            AgentSessionState::Running | AgentSessionState::AwaitingReview
        ) {
            return Ok(None);
        }
        let Some(message_id) = session_message_id(&session.id, session.conversation_id.0) else {
            return Ok(None);
        };
        let target = self
            .store
            .workspace_review_target(session.conversation_id, message_id)
            .await?;
        Ok(target.filter(|(conversation, assistant)| {
            conversation.id == session.conversation_id
                && conversation.mode == ConversationMode::Agent
                && conversation.workspace_root.as_deref() == Some(root)
                && assistant.message.id == message_id
                && assistant.message.conversation_id == conversation.id
                && assistant.message.role == MessageRole::Assistant
                && assistant.message.status != MessageStatus::Streaming
        }))
    }
}

// Session IDs are the existing durable link to the assistant. Check every
// component before passing the ID to the adapter. Never open an arbitrary
// agentfs_path from the project database or guess the last assistant.
pub(super) fn session_message_id(id: &str, conversation_id: u64) -> Option<MessageId> {
    let rest = id.strip_prefix(&format!("conversation-{conversation_id}-message-"))?;
    let (message, attempt) = rest.split_once("-attempt-")?;
    let (nanos, counter) = attempt.split_once('-')?;
    for number in [message, nanos, counter] {
        if !number.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
    }
    nanos.parse::<u128>().ok()?;
    counter.parse::<u64>().ok()?;
    Some(MessageId(message.parse().ok()?))
}
