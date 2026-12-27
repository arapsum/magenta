use std::{cmp::Reverse, collections::HashMap, path::Path};

use magenta_application::AgentApprovalController;
use magenta_core::{AgentOwnerQuestion, ConversationId, MessageId, MessageSequence, Timestamp};

use super::{ResponseRun, ResponseRunCoordinator, RunSaveState};
use crate::components::conversation::{WorkspaceReviewAction, WorkspaceReviewStatus};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct ReviewTarget {
    pub(in crate::app) conversation: ConversationId,
    pub(in crate::app) message: MessageId,
    pub(in crate::app) sequence: Option<MessageSequence>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::app) enum ReviewState {
    Approval,
    Question,
    DecisionUnsaved,
    ResponseUnsaved,
    ReviewFailed,
    PendingEdits,
    CheckingEdits,
    RecordingDecision,
    SavingResponse,
    Running,
    Waiting,
}

impl ReviewState {
    pub(in crate::app) const fn label(self) -> &'static str {
        match self {
            Self::Approval => "Permission needed",
            Self::Question => "Question for you",
            Self::DecisionUnsaved => "Decision not saved",
            Self::ResponseUnsaved => "Response not saved",
            Self::ReviewFailed => "Review needs retry",
            Self::PendingEdits => "Edits need review",
            Self::CheckingEdits => "Updating review",
            Self::RecordingDecision => "Resolving review",
            Self::SavingResponse => "Saving response",
            Self::Running => "Responding",
            Self::Waiting => "Waiting for earlier review",
        }
    }

    pub(in crate::app) const fn needs_attention(self) -> bool {
        matches!(
            self,
            Self::Approval
                | Self::Question
                | Self::DecisionUnsaved
                | Self::ResponseUnsaved
                | Self::ReviewFailed
                | Self::PendingEdits
        )
    }
}

#[derive(Clone, Copy)]
enum ReviewOperation<'a> {
    File {
        tool: &'a str,
        path: &'a str,
        numbered: bool,
    },
    Command(&'a str),
}

pub(in crate::app) struct ReviewItem<'a> {
    pub(in crate::app) target: ReviewTarget,
    pub(in crate::app) state: ReviewState,
    pub(in crate::app) title: &'a str,
    pub(in crate::app) project: Option<&'a Path>,
    provider: &'a str,
    also_unsaved: bool,
    question: Option<&'a AgentOwnerQuestion>,
    operation: Option<ReviewOperation<'a>>,
    created_at: Timestamp,
}

impl ReviewItem<'_> {
    /// Disclose the shortest unambiguous path, even when a sibling is idle.
    pub(in crate::app) fn project_suffix<'p, 'q>(
        root: &'p Path,
        peers: &(impl Iterator<Item = &'q Path> + Clone),
    ) -> &'p Path {
        root.ancestors()
            .skip(1)
            .filter_map(|parent| root.strip_prefix(parent).ok())
            .find(|suffix| {
                !peers
                    .clone()
                    .any(|other| other != root && other.ends_with(suffix))
            })
            .unwrap_or(root)
    }

    /// The saved response owns this identity even if another provider is active.
    pub(in crate::app) fn origin(
        &self,
        items: &[Self],
        projects: &[magenta_core::Project],
    ) -> String {
        let peers = items
            .iter()
            .filter_map(|item| item.project)
            .chain(projects.iter().map(|p| p.root.as_path()));
        let project = self.project.map_or_else(
            || "No project".into(),
            |root| Self::project_suffix(root, &peers).to_string_lossy(),
        );
        format!("{project} · {}", self.provider)
    }

    pub(in crate::app) fn activity_label(
        &self,
        items: &[Self],
        projects: &[magenta_core::Project],
    ) -> String {
        format!(
            "{} · {} · {}",
            self.with_operation(self.state.label().to_owned()),
            self.origin(items, projects),
            self.title
        )
    }

    pub(in crate::app) fn with_operation(&self, label: String) -> String {
        match self.operation {
            Some(ReviewOperation::File {
                tool,
                path,
                numbered,
            }) => {
                if numbered {
                    format!("#{} · {tool} · {path} · {label}", self.target.message.0)
                } else {
                    format!("{tool} · {path} · {label}")
                }
            }
            Some(ReviewOperation::Command(program)) => {
                format!("{program} · #{} · {label}", self.target.message.0)
            }
            None => label,
        }
    }

    pub(in crate::app) fn label(&self) -> String {
        self.with_operation(self.status_label())
    }

    pub(in crate::app) fn status_label(&self) -> String {
        let state = self.state.label();
        self.question
            .and_then(|question| question.prompt.lines().next())
            .map_or_else(
                || {
                    if self.also_unsaved {
                        format!("{state} · Response not saved")
                    } else {
                        state.to_owned()
                    }
                },
                |prompt| format!("{state} · {prompt}"),
            )
    }
}

impl ResponseRun {
    fn review_operation(&self, numbered: bool) -> Option<ReviewOperation<'_>> {
        let (_, request) = self.pending_approval.as_ref()?;
        match &request.subject {
            magenta_core::AgentApprovalSubject::Workspace { path, .. } => {
                Some(ReviewOperation::File {
                    tool: &request.tool_name,
                    path,
                    numbered,
                })
            }
            // Command arguments stay in the review, even for identical programs.
            magenta_core::AgentApprovalSubject::Command(cmd) if numbered => {
                Some(ReviewOperation::Command(
                    Path::new(&cmd.program)
                        .file_name()
                        .and_then(std::ffi::OsStr::to_str)
                        .unwrap_or("Command"),
                ))
            }
            magenta_core::AgentApprovalSubject::Command(_) => None,
        }
    }

    pub(in crate::app) const fn review_target(&self) -> ReviewTarget {
        ReviewTarget {
            conversation: self.conversation.id,
            message: self.assistant_id(),
            sequence: self.assistant.sequence,
        }
    }

    pub(in crate::app) fn inbox_state(&self) -> Option<ReviewState> {
        if self.is_awaiting_approval() {
            return Some(ReviewState::Approval);
        }
        if self.owner_question().is_some() {
            return Some(ReviewState::Question);
        }
        if self.is_active() {
            return Some(ReviewState::Running);
        }
        if let Some(status) = self.workspace_review_status {
            return Some(match status {
                WorkspaceReviewStatus::Running(WorkspaceReviewAction::Finish) => {
                    ReviewState::CheckingEdits
                }
                WorkspaceReviewStatus::Running(_) => ReviewState::RecordingDecision,
                WorkspaceReviewStatus::Failed(_) if self.saving_review_decision() => {
                    ReviewState::DecisionUnsaved
                }
                WorkspaceReviewStatus::Failed(_) => ReviewState::ReviewFailed,
            });
        }
        if self.has_workspace_review() {
            return Some(ReviewState::PendingEdits);
        }
        match self.save_state {
            RunSaveState::Pending | RunSaveState::Saving => Some(ReviewState::SavingResponse),
            RunSaveState::Failed => Some(ReviewState::ResponseUnsaved),
            RunSaveState::Saved => None,
        }
    }

    fn saving_review_decision(&self) -> bool {
        self.controller
            .as_ref()
            .and_then(AgentApprovalController::unsaved_review_decision)
            .is_some()
    }
}

impl ResponseRunCoordinator {
    pub(in crate::app) fn has_attention(&self) -> bool {
        self.runs
            .values()
            .any(|run| run.inbox_state().is_some_and(ReviewState::needs_attention))
    }

    pub(in crate::app) fn unread_conversations(&self) -> impl Iterator<Item = ConversationId> + '_ {
        self.unread
            .iter()
            .rev()
            .map(|(conversation, _)| *conversation)
    }

    pub(in crate::app) fn inbox_items(&self) -> Vec<ReviewItem<'_>> {
        // Two chats can request the same file in the same project. Count only
        // pending permissions, once per collection, before formatting any row.
        let mut permissions = HashMap::new();
        if self.runs.len() > 1 {
            for run in self.runs.values().filter(|r| r.pending_approval.is_some()) {
                *permissions
                    .entry(run.conversation.workspace_root.as_deref())
                    .or_insert(0_usize) += 1;
            }
        }
        let active = self.runs.values().filter_map(|run| {
            let state = run.inbox_state()?;
            let project = run.conversation.workspace_root.as_deref();
            Some(ReviewItem {
                target: run.review_target(),
                state,
                title: &run.conversation.title,
                provider: &run.assistant.generation.provider.0,
                project,
                also_unsaved: run.is_unsaved() && state != ReviewState::ResponseUnsaved,
                question: run.owner_question(),
                operation: run.review_operation(permissions.get(&project).is_some_and(|&n| n > 1)),
                created_at: run.assistant.created_at,
            })
        });
        let waiting = self
            .queued_reviews
            .values()
            .flatten()
            .map(|queued| ReviewItem {
                target: ReviewTarget {
                    conversation: queued.conversation.id,
                    message: queued.assistant.message.id,
                    sequence: Some(queued.assistant.sequence),
                },
                state: ReviewState::Waiting,
                title: &queued.conversation.title,
                provider: &queued.assistant.generation.provider.0,
                project: queued.conversation.workspace_root.as_deref(),
                also_unsaved: false,
                question: None,
                operation: None,
                created_at: queued.assistant.created_at,
            });
        let mut items = active.chain(waiting).collect::<Vec<_>>();
        items.sort_unstable_by_key(|item| {
            (
                item.state,
                Reverse(item.created_at.0),
                item.target.conversation.0,
                item.target.message.0,
            )
        });
        items
    }

    pub(in crate::app) fn unavailable_review_projects(&self) -> &[std::path::PathBuf] {
        &self.unavailable_review_projects
    }
}
