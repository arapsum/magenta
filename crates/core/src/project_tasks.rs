//! Project-scoped work with a local human owner and two text-only agents.
//!
//! The durable stage follows from the accepted steps. An interrupted generation
//! leaves the previous stage available for an explicit retry.
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::GenerationConfig;
use crate::task_queue::{Queue, QueueError};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Contribution {
    pub generation: GenerationConfig,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum Step {
    Plan(Contribution),
    Review(Contribution),
    RequestChanges(String),
    Approve,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stage {
    NeedsPlan,
    NeedsReview,
    NeedsDecision,
    Approved,
}

impl Stage {
    fn advance(self, step: &Step) -> Result<Self, BoardError> {
        match (self, step) {
            (Self::NeedsPlan, Step::Plan(item)) | (Self::NeedsReview, Step::Review(item)) => {
                if item.text.trim().is_empty()
                    || item.text.len() > 1024 * 1024
                    || item.generation.provider.0.trim().is_empty()
                    || item.generation.model.0.trim().is_empty()
                {
                    return Err(BoardError::InvalidData);
                }
                Ok(if self == Self::NeedsPlan {
                    Self::NeedsReview
                } else {
                    Self::NeedsDecision
                })
            }
            (Self::NeedsDecision, Step::RequestChanges(text)) => {
                validate_input(text)?;
                Ok(Self::NeedsPlan)
            }
            (Self::NeedsDecision, Step::Approve) => Ok(Self::Approved),
            _ => Err(BoardError::Conflict),
        }
    }
}

fn validate_input(text: &str) -> Result<(), BoardError> {
    if text.trim().is_empty() || text.len() > 32 * 1024 {
        return Err(BoardError::InvalidInput);
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectTask {
    id: u64,
    #[serde(default)]
    portable_id: String,
    brief: String,
    steps: Vec<Step>,
    #[serde(default, skip_serializing_if = "Queue::is_unused")]
    queue: Queue,
}

impl ProjectTask {
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    #[must_use]
    pub fn portable_id(&self) -> &str {
        &self.portable_id
    }

    #[must_use]
    pub fn brief(&self) -> &str {
        &self.brief
    }

    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    #[must_use]
    pub const fn queue(&self) -> &Queue {
        &self.queue
    }

    #[must_use]
    pub fn stage(&self) -> Stage {
        match self.steps.last() {
            None | Some(Step::RequestChanges(_)) => Stage::NeedsPlan,
            Some(Step::Plan(_)) => Stage::NeedsReview,
            Some(Step::Review(_)) => Stage::NeedsDecision,
            Some(Step::Approve) => Stage::Approved,
        }
    }

    /// Bind delayed responses and human decisions to the version on screen.
    #[must_use]
    pub const fn version(&self) -> TaskVersion {
        TaskVersion {
            id: self.id,
            revision: self.steps.len(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TaskVersion {
    id: u64,
    revision: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    Create(String),
    Append(TaskVersion, Step),
    Delete(TaskVersion),
    Import(Option<TaskVersion>, crate::handoff::Packet),
    Queue(TaskVersion, crate::task_queue::Change),
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TaskBoard {
    last_id: u64,
    tasks: Vec<ProjectTask>,
}

impl TaskBoard {
    #[must_use]
    pub fn tasks(&self) -> &[ProjectTask] {
        &self.tasks
    }

    /// Validate a board loaded from disk, including every historical transition.
    ///
    /// # Errors
    /// Rejects malformed records, reordered IDs and impossible task histories.
    pub fn validate(&self) -> Result<(), BoardError> {
        let mut previous = 0;
        let mut ids = std::collections::BTreeSet::new();
        for task in &self.tasks {
            if task.id <= previous
                || task.id > self.last_id
                || (!task.portable_id.is_empty()
                    && (!crate::handoff::valid_id(&task.portable_id)
                        || !ids.insert(task.portable_id())))
                || validate_input(task.brief()).is_err()
                || (!task.queue.is_unused() && task.stage() != Stage::Approved)
                || task.queue.validate().is_err()
                || task
                    .steps
                    .iter()
                    .try_fold(Stage::NeedsPlan, Stage::advance)
                    .is_err()
            {
                return Err(BoardError::InvalidData);
            }
            previous = task.id;
        }
        Ok(())
    }

    /// # Errors
    /// Rejects invalid input, stale versions and actions outside the current stage.
    pub fn apply(&mut self, change: Change) -> Result<(), BoardError> {
        match change {
            Change::Create(brief) => {
                validate_input(&brief)?;
                self.last_id = self.last_id.checked_add(1).ok_or(BoardError::Write)?;
                self.tasks.push(ProjectTask {
                    id: self.last_id,
                    portable_id: crate::handoff::new_id(),
                    brief: brief.trim().to_owned(),
                    steps: Vec::new(),
                    queue: Queue::default(),
                });
            }
            Change::Import(expected, packet) => {
                if packet.preview(self)? != expected {
                    return Err(BoardError::Conflict);
                }
                let task = if let Some(version) = expected {
                    let index = self.position(version)?;
                    &mut self.tasks[index]
                } else {
                    self.apply(Change::Create(packet.brief().to_owned()))?;
                    let task = self.tasks.last_mut().ok_or(BoardError::Write)?;
                    packet.task_id().clone_into(&mut task.portable_id);
                    task
                };
                let extra = packet.new_steps(task.steps.len());
                task.steps.extend(extra);
            }
            Change::Append(expected, step) => {
                let index = self.position(expected)?;
                let task = &mut self.tasks[index];
                task.stage().advance(&step)?;
                task.steps.push(step);
            }
            Change::Delete(expected) => {
                let index = self.position(expected)?;
                if !self.tasks[index].queue.can_delete() {
                    return Err(QueueError::ActiveClaims.into());
                }
                self.tasks.remove(index);
            }
            Change::Queue(expected, change) => {
                let index = self.position(expected)?;
                let task = &mut self.tasks[index];
                if task.stage() != Stage::Approved {
                    return Err(BoardError::Conflict);
                }
                task.queue.apply(change)?;
            }
        }
        Ok(())
    }

    /// Assign portable IDs to pre-handoff records under the store's writer lock.
    pub fn upgrade_ids(&mut self) -> bool {
        let mut changed = false;
        for task in &mut self.tasks {
            if task.portable_id.is_empty() {
                task.portable_id = crate::handoff::new_id();
                changed = true;
            }
        }
        changed
    }

    fn position(&self, expected: TaskVersion) -> Result<usize, BoardError> {
        self.tasks
            .iter()
            .position(|task| task.version() == expected)
            .ok_or(BoardError::Conflict)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum BoardError {
    #[error(transparent)]
    Queue(#[from] QueueError),
    #[error("This handoff is invalid, incomplete or larger than 256 KiB.")]
    InvalidPacket,
    #[error(
        "This handoff looks like it contains a local path or secret. Remove sensitive text first."
    )]
    Sensitive,
    #[error(
        "This revision is already saved, conflicts with local work or belongs to an approved task."
    )]
    RevisionConflict,
    #[error("Couldn’t load project tasks.")]
    Read,
    #[error("Couldn’t save project tasks. Check the local data folder and try again.")]
    Write,
    #[error("The local task library is invalid or uses an unsupported version.")]
    InvalidData,
    #[error("Enter a brief or feedback between 1 byte and 32 KiB.")]
    InvalidInput,
    #[error("This task changed. Reopen project tasks to see the latest version.")]
    Conflict,
}

/// Private, per-project tasks. Call from a background worker.
pub trait TaskStore: Send + Sync {
    /// # Errors
    /// Returns an error when the library is unreadable or invalid.
    fn load(&self, project: &Path) -> Result<TaskBoard, BoardError>;

    /// Apply a change atomically and return the saved board for this project.
    ///
    /// # Errors
    /// Rejects conflicts, invalid data and failed writes.
    fn update(&self, project: &Path, change: Change) -> Result<TaskBoard, BoardError>;
}
