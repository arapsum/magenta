use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use magenta_core::{
    Project, RepositoryBranchDiff, RepositoryBranchFile, RepositoryWorktree, WorktreeAvailability,
    WorktreeChange, WorktreeCreateRequest, WorktreeCreation, WorktreeHead,
    project_tasks::{BoardError, TaskBoard},
    task_queue::{Change, Claim, ItemVersion, Review, State},
};

use super::{Error, TaskQueue, build_draft};

impl TaskQueue {
    /// # Errors
    /// Returns an error when the original project is unavailable.
    pub async fn open_project(&self) -> Result<Project, Error> {
        self.catalog
            .open_registered(self.root.clone())
            .await
            .map_err(|_| Error::Project)
    }

    /// Prepare a claim and show its branch, commit and path before creating a worktree.
    ///
    /// # Errors
    /// Returns errors for invalid claims, blocked prerequisites and unavailable Git checkouts.
    pub async fn prepare_claim(
        &self,
        version: ItemVersion,
        claimant: String,
        custom_destination: Option<PathBuf>,
    ) -> Result<Claim, Error> {
        self.check_project().await?;
        let board = self.load().await?;
        let item = self.current_item(&board, version)?;
        if *item.state() != State::Unclaimed {
            return Err(Error::Stale);
        }
        let claimed_at_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .and_then(|elapsed| i64::try_from(elapsed.as_millis()).ok())
            .ok_or(Error::Clock)?;
        let suffix = format!(
            "{}-{}-{}-{claimed_at_ms}",
            self.task_id(),
            version.id,
            version.revision
        );
        let destination =
            custom_destination.map_or_else(|| destination(&self.root, &suffix), Ok)?;
        let worktree = self
            .git
            .prepare_worktree(
                self.root.clone(),
                WorktreeCreateRequest {
                    branch: format!("magenta/task-{suffix}"),
                    destination,
                },
            )
            .await?;
        if worktree.head.branch.is_none() {
            return Err(Error::Target);
        }
        let claim = Claim {
            claimant,
            claimed_at_ms,
            worktree,
        };
        let mut queue = self.current_task(&board)?.queue().clone();
        queue
            .apply(Change::Claim(version, claim.clone()))
            .map_err(BoardError::from)?;
        Ok(claim)
    }

    /// Reserve the claim first, then create the reviewed worktree.
    ///
    /// # Errors
    /// Returns a conflict for a stale or already claimed item, or an error if Git
    /// could not create the worktree. Resume setup uses the saved reservation.
    pub async fn claim(&self, version: ItemVersion, claim: Claim) -> Result<TaskBoard, Error> {
        self.check_project().await?;
        self.check_creation(&claim.worktree)?;
        let board = self.save(Change::Claim(version, claim)).await?;
        let item = self
            .current_task(&board)?
            .queue()
            .item(version.id)
            .ok_or(Error::Stale)?;
        self.resume_claim(item.version()).await
    }

    /// Resume a reserved claim after a failed setup or restart.
    ///
    /// # Errors
    /// Rejects a stale claim or an unavailable worktree.
    pub async fn resume_claim(&self, version: ItemVersion) -> Result<TaskBoard, Error> {
        self.check_project().await?;
        let board = self.load().await?;
        let State::Provisioning(claim) = self.current_item(&board, version)?.state() else {
            return Err(Error::Stale);
        };
        self.check_creation(&claim.worktree)?;
        if let Err(error) = self.git.create_worktree(claim.worktree.clone()).await
            && !self.created_checkout(&claim.worktree).await
        {
            return Err(error.into());
        }
        self.save(Change::WorktreeReady(version)).await
    }

    async fn created_checkout(&self, creation: &WorktreeCreation) -> bool {
        let Ok(entries) = self.git.worktrees(self.root.clone()).await else {
            return false;
        };
        let finished = entries.into_iter().any(|entry| {
            entry.path == creation.destination
                && entry.branch.as_deref() == Some(&creation.branch)
                && entry.head.as_deref() == Some(&creation.head.oid)
                && entry.is_available()
        });
        finished
            && self
                .git
                .status(creation.destination.clone())
                .await
                .is_ok_and(|status| status.changes.is_empty())
    }

    /// Open the worktree through the normal Projects catalog and prepare an unsent draft.
    ///
    /// # Errors
    /// Returns an error when the claim is stale or the checkout is unavailable.
    pub async fn open_build(&self, version: ItemVersion) -> Result<(Project, String), Error> {
        self.check_project().await?;
        let board = self.load().await?;
        let task = self.current_task(&board)?;
        let item = self.current_item(&board, version)?;
        if matches!(item.state(), State::Provisioning(_)) {
            return Err(Error::Stale);
        }
        let claim = item.state().claim().ok_or(Error::Stale)?;
        let path = self.resolve_checkout(&claim.worktree).await?;
        let projects = self.catalog.list().await.map_err(|_| Error::Registration)?;
        let project = if projects.iter().any(|project| project.root == path) {
            self.catalog.open_registered(path).await
        } else {
            self.catalog.add_canonical(path).await
        }
        .map_err(|_| Error::Registration)?;
        Ok((project, build_draft(task, item)))
    }

    /// Recheck the work item, branch and folder after the owner reviews a CLI launch.
    /// # Errors
    /// Rejects a reclaimed, submitted or replaced checkout.
    pub async fn check_build_checkout(&self, version: ItemVersion) -> Result<PathBuf, Error> {
        self.check_project().await?;
        let board = self.load().await?;
        let State::Building(claim) = self.current_item(&board, version)?.state() else {
            return Err(Error::Stale);
        };
        self.resolve_checkout(&claim.worktree).await
    }

    async fn resolve_checkout(&self, creation: &WorktreeCreation) -> Result<PathBuf, Error> {
        self.check_creation(creation)?;
        Ok(self
            .git
            .resolve_worktree(
                self.root.clone(),
                RepositoryWorktree {
                    path: creation.destination.clone(),
                    branch: Some(creation.branch.clone()),
                    head: None,
                    current: false,
                    locked: false,
                    availability: WorktreeAvailability::Available,
                },
            )
            .await?)
    }

    /// Submit a clean worktree's committed change for independent integration review.
    ///
    /// # Errors
    /// Returns errors for unresolved agent reviews, uncommitted work and stale claims.
    pub async fn submit(&self, version: ItemVersion) -> Result<TaskBoard, Error> {
        self.check_project().await?;
        let board = self.load().await?;
        let State::Building(claim) = self.current_item(&board, version)?.state() else {
            return Err(Error::Stale);
        };
        self.check_creation(&claim.worktree)?;
        self.check_review(&claim.worktree).await?;
        let change = self.git.worktree_change(claim.worktree.clone()).await?;
        let paths = touched_paths(&change);
        self.save(Change::Submit(
            version,
            Review {
                tip: change.tip,
                paths,
                test: None,
            },
        ))
        .await
    }

    /// Load the files from the pinned review commit.
    ///
    /// # Errors
    /// Returns errors if the worktree or review version changed.
    pub async fn review_files(&self, version: ItemVersion) -> Result<WorktreeChange, Error> {
        self.check_project().await?;
        let board = self.load().await?;
        let item = self.current_item(&board, version)?;
        let (worktree, review) = pending_review(item.state())?;
        self.checked_change(worktree, review).await
    }

    async fn checked_change(
        &self,
        worktree: &WorktreeCreation,
        review: &Review,
    ) -> Result<WorktreeChange, Error> {
        self.check_creation(worktree)?;
        let change = self.git.worktree_change(worktree.clone()).await?;
        if change.tip == review.tip && touched_paths(&change) == review.paths {
            Ok(change)
        } else {
            Err(Error::Stale)
        }
    }

    /// Load an exact file diff for an integration review.
    ///
    /// # Errors
    /// Returns errors if the worktree or review version changed.
    pub async fn review_diff(
        &self,
        version: ItemVersion,
        file: RepositoryBranchFile,
    ) -> Result<RepositoryBranchDiff, Error> {
        self.check_project().await?;
        let board = self.load().await?;
        let (worktree, review) = pending_review(self.current_item(&board, version)?.state())?;
        self.check_creation(worktree)?;
        Ok(self
            .git
            .worktree_change_diff(worktree.clone(), review.tip.clone(), file)
            .await?)
    }

    /// Capture the target branch and commit the owner will see at approval.
    ///
    /// # Errors
    /// Returns an error if the target or review can't be verified.
    pub async fn review_target(&self, version: ItemVersion) -> Result<WorktreeHead, Error> {
        self.check_project().await?;
        let board = self.load().await?;
        let (worktree, review) = pending_review(self.current_item(&board, version)?.state())?;
        self.checked_change(worktree, review).await?;
        let target = self.git.integration_target(self.root.clone()).await?;
        if target.branch != worktree.head.branch {
            return Err(Error::Git(
                "Check out the project branch this worktree was created from.".into(),
            ));
        }
        Ok(target)
    }

    /// Save the exact owner approval before writing the patch to the project.
    ///
    /// # Errors
    /// Returns errors if either side changed, the review has no passing result,
    /// or Git can't apply the approved patch. A saved approval remains visible.
    pub async fn approve_and_apply(
        &self,
        version: ItemVersion,
        target: WorktreeHead,
    ) -> Result<TaskBoard, Error> {
        self.check_project().await?;
        let board = self.load().await?;
        let (worktree, review) = pending_review(self.current_item(&board, version)?.state())?;
        self.checked_change(worktree, review).await?;
        self.check_review(worktree).await?;
        let updated = self.save(Change::Approve(version, target.clone())).await?;
        self.git
            .apply_worktree_change(worktree.clone(), review.tip.clone(), target)
            .await?;
        Ok(updated)
    }

    /// Verify the patch in the committed project tree and release its dependents.
    ///
    /// # Errors
    /// Returns errors for stale approval, changed branches and missing committed changes.
    pub async fn finish_integration(&self, version: ItemVersion) -> Result<TaskBoard, Error> {
        self.check_project().await?;
        let board = self.load().await?;
        let State::Approved(claim, review, target) = self.current_item(&board, version)?.state()
        else {
            return Err(Error::Stale);
        };
        self.check_creation(&claim.worktree)?;
        let commit = self
            .git
            .verify_worktree_integration(claim.worktree.clone(), review.tip.clone(), target.clone())
            .await?;
        self.save(Change::Integrate(version, commit)).await
    }
}

const fn pending_review(state: &State) -> Result<(&WorktreeCreation, &Review), Error> {
    match state {
        State::Reviewing(claim, review) | State::Approved(claim, review, _) => {
            Ok((&claim.worktree, review))
        }
        _ => Err(Error::Stale),
    }
}

fn touched_paths(change: &WorktreeChange) -> BTreeSet<PathBuf> {
    change
        .files
        .iter()
        .flat_map(|file| std::iter::once(&file.path).chain(file.original_path.iter()))
        .cloned()
        .collect()
}

fn destination(root: &Path, suffix: &str) -> Result<PathBuf, Error> {
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or(Error::Target)?;
    let end = name.floor_char_boundary(name.len().min(96));
    Ok(root.with_file_name(format!("{}-build-{suffix}", &name[..end])))
}
