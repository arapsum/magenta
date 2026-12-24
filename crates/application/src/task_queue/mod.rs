//! Local orchestration for worktrees, `AgentFS` review and project integration.
mod worktrees;

use std::{
    collections::BTreeSet,
    ops::Bound::{Included, Unbounded},
    path::{Path, PathBuf},
    sync::Arc,
};

use magenta_core::{
    RepositoryAccess, RepositoryError, RepositoryErrorKind, WorktreeCreation,
    project_tasks::{
        BoardError, Change as BoardChange, ProjectTask, Stage, TaskBoard, TaskStore, TaskVersion,
    },
    task_queue::{Change, Item, ItemVersion, Review, State},
};

use crate::{ProjectCatalog, RunWorkspaceAgent};

#[derive(Clone)]
pub struct TaskQueue {
    root: PathBuf,
    task_id: u64,
    task_version: TaskVersion,
    store: Arc<dyn TaskStore>,
    git: Arc<dyn RepositoryAccess>,
    catalog: ProjectCatalog,
    agent: Option<RunWorkspaceAgent>,
}

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Board(#[from] BoardError),
    #[error("This work item changed. Refresh the queue to continue.")]
    Stale,
    #[error("Add the original repository folder to Projects again to continue.")]
    Project,
    #[error("Resolve the worktree’s agent edits in Review inbox before continuing.")]
    Review,
    #[error("Couldn’t open this worktree in Projects.")]
    Registration,
    #[error("Check out a local branch with a commit before creating a build worktree.")]
    Target,
    #[error("Your system clock prevented this claim from being recorded.")]
    Clock,
    #[error("{0}")]
    Git(String),
}

impl From<RepositoryError> for Error {
    fn from(error: RepositoryError) -> Self {
        Self::Git(match error.kind {
            RepositoryErrorKind::GitUnavailable => "Install Git to use build worktrees.".into(),
            RepositoryErrorKind::NotRepository
            | RepositoryErrorKind::WorkspaceIsNotRepositoryRoot => {
                "Open the Git repository root as a project to use build worktrees.".into()
            }
            _ => error.source.to_string(),
        })
    }
}

impl TaskQueue {
    #[must_use]
    pub fn new(
        root: PathBuf,
        task: &ProjectTask,
        store: Arc<dyn TaskStore>,
        git: Arc<dyn RepositoryAccess>,
        catalog: ProjectCatalog,
        agent: Option<RunWorkspaceAgent>,
    ) -> Self {
        Self {
            root,
            task_id: task.id(),
            task_version: task.version(),
            store,
            git,
            catalog,
            agent,
        }
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    #[must_use]
    pub const fn task_id(&self) -> u64 {
        self.task_id
    }

    /// # Errors
    /// Returns an error when the approved task was removed or the library is unreadable.
    pub async fn load(&self) -> Result<TaskBoard, Error> {
        let root = self.root.clone();
        let store = self.store.clone();
        let board = smol::unblock(move || store.load(&root)).await?;
        self.current_task(&board)?;
        Ok(board)
    }

    /// # Errors
    /// Rejects stale versions, validation errors and Git transitions that need their own checks.
    pub async fn edit(&self, change: Change) -> Result<TaskBoard, Error> {
        if !matches!(
            change,
            Change::Add(_)
                | Change::Edit(..)
                | Change::Remove(_)
                | Change::Reclaim(_)
                | Change::ReturnToBuild(_)
                | Change::RecordTest(..)
        ) {
            return Err(Error::Stale);
        }
        self.save(change).await
    }

    async fn save(&self, change: Change) -> Result<TaskBoard, Error> {
        let root = self.root.clone();
        let store = self.store.clone();
        let task = self.task_version;
        Ok(smol::unblock(move || store.update(&root, BoardChange::Queue(task, change))).await?)
    }

    fn current_task<'a>(&self, board: &'a TaskBoard) -> Result<&'a ProjectTask, Error> {
        board
            .tasks()
            .iter()
            .find(|task| task.version() == self.task_version && task.stage() == Stage::Approved)
            .ok_or(Error::Stale)
    }

    fn current_item<'a>(
        &self,
        board: &'a TaskBoard,
        version: ItemVersion,
    ) -> Result<&'a Item, Error> {
        self.current_task(board)?
            .queue()
            .item(version.id)
            .filter(|item| item.version() == version)
            .ok_or(Error::Stale)
    }

    async fn check_project(&self) -> Result<(), Error> {
        if self
            .catalog
            .is_registered_root(&self.root)
            .await
            .unwrap_or(false)
        {
            Ok(())
        } else {
            Err(Error::Project)
        }
    }

    fn check_creation(&self, creation: &WorktreeCreation) -> Result<(), Error> {
        if creation.root == self.root {
            Ok(())
        } else {
            Err(Error::Stale)
        }
    }

    async fn check_review(&self, worktree: &WorktreeCreation) -> Result<(), Error> {
        if let Some(agent) = &self.agent {
            agent
                .ensure_review_available(&worktree.destination)
                .await
                .map_err(|_| Error::Review)?;
        }
        Ok(())
    }
}

#[must_use]
pub fn build_draft(task: &ProjectTask, item: &Item) -> String {
    format!(
        "Implement this work item in the attached worktree. Verify the acceptance checks and leave edits for review.\n\n## Project brief\n\n{}\n\n## Work item\n\n{}\n\n{}",
        task.brief(),
        item.definition().title,
        item.definition().instructions,
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overlap {
    pub task_id: u64,
    pub item_id: u64,
    pub title: String,
    pub paths: BTreeSet<PathBuf>,
}

/// Compare changed paths, including both ends of renames and file/directory overlaps.
#[must_use]
pub fn overlaps(board: &TaskBoard, task_id: u64, item_id: u64, current: &Review) -> Vec<Overlap> {
    board
        .tasks()
        .iter()
        .flat_map(|task| {
            task.queue().items().iter().filter_map(move |other| {
                if task.id() == task_id && other.id() == item_id {
                    return None;
                }
                let (State::Reviewing(_, review) | State::Approved(_, review, _)) = other.state()
                else {
                    return None;
                };
                let paths = current
                    .paths
                    .iter()
                    .filter(|path| path_overlaps(path, &review.paths))
                    .cloned()
                    .collect::<BTreeSet<_>>();
                (!paths.is_empty()).then(|| Overlap {
                    task_id: task.id(),
                    item_id: other.id(),
                    title: other.definition().title.clone(),
                    paths,
                })
            })
        })
        .collect()
}

fn path_overlaps(path: &Path, other: &BTreeSet<PathBuf>) -> bool {
    path.ancestors().any(|ancestor| other.contains(ancestor))
        || other
            .range::<Path, _>((Included(path), Unbounded))
            .next()
            .is_some_and(|candidate| candidate.starts_with(path))
}

#[cfg(test)]
#[path = "../../test/task_queue.rs"]
mod tests;
