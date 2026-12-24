//! Local work items derived from one approved project task.
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::{WorktreeCreation, WorktreeHead};

pub const MAX_ITEMS: usize = 128;
const MAX_PATHS: usize = 1024;

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Queue {
    last_id: u64,
    items: Vec<Item>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub title: String,
    pub instructions: String,
    pub prerequisites: BTreeSet<u64>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    id: u64,
    revision: u64,
    definition: Definition,
    state: State,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ItemVersion {
    pub id: u64,
    pub revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub claimant: String,
    pub claimed_at_ms: i64,
    pub worktree: WorktreeCreation,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub tip: String,
    pub paths: BTreeSet<PathBuf>,
    pub test: Option<TestResult>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TestResult {
    pub command: String,
    pub outcome: TestOutcome,
    pub notes: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum TestOutcome {
    Passed,
    Failed,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum State {
    Unclaimed,
    Provisioning(Claim),
    Building(Claim),
    Reviewing(Claim, Review),
    Approved(Claim, Review, WorktreeHead),
    Integrated(Claim, Review, WorktreeHead, String),
}

impl State {
    #[must_use]
    pub const fn claim(&self) -> Option<&Claim> {
        match self {
            Self::Unclaimed => None,
            Self::Provisioning(claim)
            | Self::Building(claim)
            | Self::Reviewing(claim, _)
            | Self::Approved(claim, ..)
            | Self::Integrated(claim, ..) => Some(claim),
        }
    }

    #[must_use]
    pub const fn review(&self) -> Option<&Review> {
        match self {
            Self::Reviewing(_, review)
            | Self::Approved(_, review, _)
            | Self::Integrated(_, review, ..) => Some(review),
            _ => None,
        }
    }

    #[must_use]
    pub const fn is_integrated(&self) -> bool {
        matches!(self, Self::Integrated(..))
    }
}

impl Item {
    #[must_use]
    pub const fn id(&self) -> u64 {
        self.id
    }

    #[must_use]
    pub const fn version(&self) -> ItemVersion {
        ItemVersion {
            id: self.id,
            revision: self.revision,
        }
    }

    #[must_use]
    pub const fn definition(&self) -> &Definition {
        &self.definition
    }

    #[must_use]
    pub const fn state(&self) -> &State {
        &self.state
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Change {
    Add(Definition),
    Edit(ItemVersion, Definition),
    Remove(ItemVersion),
    Claim(ItemVersion, Claim),
    WorktreeReady(ItemVersion),
    Reclaim(ItemVersion),
    Submit(ItemVersion, Review),
    ReturnToBuild(ItemVersion),
    RecordTest(ItemVersion, TestResult),
    Approve(ItemVersion, WorktreeHead),
    Integrate(ItemVersion, String),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum QueueError {
    #[error("This work item changed. Refresh the queue to continue.")]
    Conflict,
    #[error("Every prerequisite must be another work item in this queue.")]
    MissingPrerequisite,
    #[error("These prerequisites would create a dependency cycle.")]
    Cycle,
    #[error("Finish and integrate the prerequisites before claiming this work item.")]
    Blocked,
    #[error("Record a passing result for the current worktree commit before approving.")]
    TestsRequired,
    #[error("This item is still a prerequisite for another work item.")]
    InUse,
    #[error("This task has claimed work. Reclaim or complete the work before deleting the task.")]
    ActiveClaims,
    #[error("The queue has reached its work item limit.")]
    Full,
    #[error("Enter a title up to 160 characters and instructions up to 32 KiB.")]
    InvalidDefinition,
    #[error("Enter a claimant name up to 80 characters.")]
    InvalidClaimant,
    #[error("Enter the test command or check and keep notes under 8 KiB.")]
    InvalidTest,
    #[error("The worktree, revision or changed paths could not be recorded.")]
    InvalidChange,
}

impl Queue {
    #[must_use]
    pub const fn is_unused(&self) -> bool {
        self.last_id == 0
    }

    #[must_use]
    pub fn can_delete(&self) -> bool {
        self.items
            .iter()
            .all(|item| matches!(item.state, State::Unclaimed | State::Integrated(..)))
    }

    #[must_use]
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    #[must_use]
    pub fn item(&self, id: u64) -> Option<&Item> {
        self.index(id).map(|index| &self.items[index])
    }

    pub fn unfinished_prerequisites<'a>(
        &'a self,
        item: &'a Item,
    ) -> impl Iterator<Item = &'a Item> {
        item.definition
            .prerequisites
            .iter()
            .filter_map(|id| self.item(*id))
            .filter(|dependency| !dependency.state.is_integrated())
    }

    fn index(&self, id: u64) -> Option<usize> {
        self.items.binary_search_by_key(&id, Item::id).ok()
    }

    /// Check persisted state, dependency graph and worktree identity.
    ///
    /// # Errors
    /// Rejects invalid work items and impossible states.
    pub fn validate(&self) -> Result<(), QueueError> {
        if self.items.len() > MAX_ITEMS {
            return Err(QueueError::Full);
        }
        let mut previous = 0;
        let mut destinations = BTreeSet::new();
        let mut branches = BTreeSet::new();
        for item in &self.items {
            if item.id <= previous || item.id > self.last_id {
                return Err(QueueError::InvalidChange);
            }
            previous = item.id;
            item.definition.validate()?;
            if let Some(claim) = item.state.claim() {
                claim.validate()?;
                if !destinations.insert(&claim.worktree.destination)
                    || !branches.insert(&claim.worktree.branch)
                    || self.unfinished_prerequisites(item).next().is_some()
                {
                    return Err(QueueError::InvalidChange);
                }
            }
            if let Some(review) = item.state.review() {
                review.validate()?;
            }
            match &item.state {
                State::Approved(claim, review, target) => validate_approval(claim, review, target)?,
                State::Integrated(claim, review, target, oid) => {
                    validate_approval(claim, review, target)?;
                    if !is_oid(oid) {
                        return Err(QueueError::InvalidChange);
                    }
                }
                _ => (),
            }
        }
        self.validate_graph()
    }

    /// Apply a change to the version inspected by the caller.
    ///
    /// # Errors
    /// Rejects stale, blocked, invalid or cyclic changes.
    pub fn apply(&mut self, change: Change) -> Result<(), QueueError> {
        match change {
            Change::Add(definition) => self.add(definition),
            Change::Edit(version, definition) => self.edit(version, definition),
            Change::Remove(version) => self.remove(version),
            change => self.transition(change),
        }
    }

    fn add(&mut self, definition: Definition) -> Result<(), QueueError> {
        definition.validate()?;
        if self.items.len() == MAX_ITEMS {
            return Err(QueueError::Full);
        }
        let id = self.last_id.checked_add(1).ok_or(QueueError::Full)?;
        if definition.prerequisites.contains(&id) {
            return Err(QueueError::Cycle);
        }
        if definition
            .prerequisites
            .iter()
            .any(|id| self.item(*id).is_none())
        {
            return Err(QueueError::MissingPrerequisite);
        }
        self.items.push(Item {
            id,
            revision: 0,
            definition,
            state: State::Unclaimed,
        });
        self.last_id = id;
        Ok(())
    }

    fn edit(&mut self, version: ItemVersion, definition: Definition) -> Result<(), QueueError> {
        definition.validate()?;
        let index = self.version_index(version)?;
        if self.items[index].state != State::Unclaimed {
            return Err(QueueError::Conflict);
        }
        let revision = version.revision.checked_add(1).ok_or(QueueError::Full)?;
        let previous = std::mem::replace(&mut self.items[index].definition, definition);
        if let Err(error) = self.validate_graph() {
            self.items[index].definition = previous;
            return Err(error);
        }
        self.items[index].revision = revision;
        Ok(())
    }

    fn remove(&mut self, version: ItemVersion) -> Result<(), QueueError> {
        let index = self.version_index(version)?;
        if self.items[index].state != State::Unclaimed {
            return Err(QueueError::Conflict);
        }
        if self
            .items
            .iter()
            .any(|item| item.definition.prerequisites.contains(&version.id))
        {
            return Err(QueueError::InUse);
        }
        self.items.remove(index);
        Ok(())
    }

    fn version_index(&self, expected: ItemVersion) -> Result<usize, QueueError> {
        self.index(expected.id)
            .filter(|index| self.items[*index].revision == expected.revision)
            .ok_or(QueueError::Conflict)
    }

    fn transition(&mut self, change: Change) -> Result<(), QueueError> {
        let version = match &change {
            Change::Claim(version, _)
            | Change::WorktreeReady(version)
            | Change::Reclaim(version)
            | Change::Submit(version, _)
            | Change::ReturnToBuild(version)
            | Change::RecordTest(version, _)
            | Change::Approve(version, _)
            | Change::Integrate(version, _) => *version,
            _ => return Err(QueueError::Conflict),
        };
        let index = self.version_index(version)?;
        let item = &self.items[index];
        let revision = item.revision.checked_add(1).ok_or(QueueError::Full)?;
        let next = match (change, &item.state) {
            (Change::Claim(_, claim), State::Unclaimed) => {
                claim.validate()?;
                if self.unfinished_prerequisites(item).next().is_some() {
                    return Err(QueueError::Blocked);
                }
                if self
                    .items
                    .iter()
                    .filter_map(|item| item.state.claim())
                    .any(|other| {
                        claim.worktree.destination == other.worktree.destination
                            || claim.worktree.branch == other.worktree.branch
                    })
                {
                    return Err(QueueError::Conflict);
                }
                State::Provisioning(claim)
            }
            (Change::WorktreeReady(_), State::Provisioning(claim))
            | (Change::ReturnToBuild(_), State::Reviewing(claim, _) | State::Approved(claim, ..)) => {
                State::Building(claim.clone())
            }
            (
                Change::Reclaim(_),
                State::Provisioning(_) | State::Building(_) | State::Reviewing(..),
            ) => State::Unclaimed,
            (Change::Submit(_, review), State::Building(claim)) => {
                review.validate()?;
                if review.test.is_some() || review.tip == claim.worktree.head.oid {
                    return Err(QueueError::InvalidChange);
                }
                State::Reviewing(claim.clone(), review)
            }
            (Change::RecordTest(_, test), State::Reviewing(claim, review)) => {
                test.validate()?;
                let mut review = review.clone();
                review.test = Some(test);
                State::Reviewing(claim.clone(), review)
            }
            (
                Change::Approve(_, target),
                State::Reviewing(claim, review) | State::Approved(claim, review, _),
            ) => {
                validate_approval(claim, review, &target)?;
                State::Approved(claim.clone(), review.clone(), target)
            }
            (Change::Integrate(_, oid), State::Approved(claim, review, target))
                if is_oid(&oid) && oid != target.oid =>
            {
                State::Integrated(claim.clone(), review.clone(), target.clone(), oid)
            }
            _ => return Err(QueueError::Conflict),
        };
        self.items[index].revision = revision;
        self.items[index].state = next;
        Ok(())
    }

    fn validate_graph(&self) -> Result<(), QueueError> {
        let mut dependents = BTreeMap::<u64, Vec<u64>>::new();
        let mut remaining = BTreeMap::new();
        for item in &self.items {
            remaining.insert(item.id, item.definition.prerequisites.len());
            for dependency in &item.definition.prerequisites {
                if self.item(*dependency).is_none() {
                    return Err(QueueError::MissingPrerequisite);
                }
                dependents.entry(*dependency).or_default().push(item.id);
            }
        }
        let mut ready = remaining
            .iter()
            .filter_map(|(&id, &count)| (count == 0).then_some(id))
            .collect::<VecDeque<_>>();
        let mut visited = 0;
        while let Some(id) = ready.pop_front() {
            visited += 1;
            for dependent in dependents.get(&id).into_iter().flatten() {
                let degree = remaining
                    .get_mut(dependent)
                    .ok_or(QueueError::InvalidChange)?;
                *degree -= 1;
                if *degree == 0 {
                    ready.push_back(*dependent);
                }
            }
        }
        if visited == self.items.len() {
            Ok(())
        } else {
            Err(QueueError::Cycle)
        }
    }
}

impl Definition {
    fn validate(&self) -> Result<(), QueueError> {
        if printable(&self.title, 160) && self.instructions.len() <= 32 * 1024 {
            Ok(())
        } else {
            Err(QueueError::InvalidDefinition)
        }
    }
}

impl Claim {
    fn validate(&self) -> Result<(), QueueError> {
        if !printable(&self.claimant, 80) {
            return Err(QueueError::InvalidClaimant);
        }
        let worktree = &self.worktree;
        if self.claimed_at_ms < 0
            || !local_root(&worktree.root)
            || !local_root(&worktree.destination)
            || worktree.destination.starts_with(&worktree.root)
            || worktree.root.starts_with(&worktree.destination)
            || !printable(&worktree.branch, 240)
            || !is_oid(&worktree.head.oid)
        {
            return Err(QueueError::InvalidChange);
        }
        Ok(())
    }
}

impl Review {
    #[must_use]
    pub fn tests_passed(&self) -> bool {
        self.test
            .as_ref()
            .is_some_and(|test| test.outcome == TestOutcome::Passed)
    }

    fn validate(&self) -> Result<(), QueueError> {
        if !is_oid(&self.tip)
            || self.paths.is_empty()
            || self.paths.len() > MAX_PATHS
            || self.paths.iter().any(|path| !review_path(path))
        {
            return Err(QueueError::InvalidChange);
        }
        if let Some(test) = &self.test {
            test.validate()?;
        }
        Ok(())
    }
}

impl TestResult {
    fn validate(&self) -> Result<(), QueueError> {
        if printable(&self.command, 512) && self.notes.len() <= 8 * 1024 {
            Ok(())
        } else {
            Err(QueueError::InvalidTest)
        }
    }
}

fn validate_approval(
    claim: &Claim,
    review: &Review,
    target: &WorktreeHead,
) -> Result<(), QueueError> {
    if !review.tests_passed() {
        return Err(QueueError::TestsRequired);
    }
    if !is_oid(&target.oid)
        || target
            .branch
            .as_ref()
            .is_none_or(|name| !printable(name, 240))
        || target.branch != claim.worktree.head.branch
    {
        return Err(QueueError::InvalidChange);
    }
    Ok(())
}

fn printable(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= max && !text.chars().any(char::is_control)
}

fn is_oid(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn local_root(path: &Path) -> bool {
    path.is_absolute()
        && path
            .to_str()
            .is_some_and(|text| !text.chars().any(char::is_control))
        && !path
            .components()
            .any(|part| matches!(part, Component::ParentDir | Component::CurDir))
}

fn review_path(path: &Path) -> bool {
    path.to_str()
        .is_some_and(|text| !text.is_empty() && !text.chars().any(char::is_control))
        && path.components().all(
            |part| matches!(part, Component::Normal(name) if !name.eq_ignore_ascii_case(".git")),
        )
}

#[cfg(test)]
#[path = "../test/task_queue.rs"]
mod tests;
