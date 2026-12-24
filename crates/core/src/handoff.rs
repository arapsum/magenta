//! A portable, text-only project task. Local approvals, model configuration,
//! credentials, workspace location and execution state have no wire fields.
use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};

use crate::{
    EffortLevel, GenerationConfig, ModelId, ProviderId,
    project_tasks::{BoardError, Contribution, ProjectTask, Stage, Step, TaskBoard, TaskVersion},
};

const LIMIT: usize = 256 * 1024;
const FORMAT: &str = "magenta.task/1";

pub(crate) fn new_id() -> String {
    hex::encode(rand::random::<[u8; 16]>())
}

pub(crate) fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

/// A guard for common paste mistakes. People still review all text before sharing.
#[must_use]
pub fn sensitive(text: &str) -> bool {
    static PRIVATE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(concat!(
            r#"(?i)file://|(?:^|[\s('/"\x60\[\{=:])(?:~[/\\]|[a-z]:[/\\]|/(?:home|users|root|private|tmp|var|run|mnt|media|etc|opt|volumes|workspaces?|srv|usr)/)"#,
            r"|-----BEGIN [A-Z ]*PRIVATE KEY-----|\b(?:sk-|gh[pousr]_|github_pat_|xox[baprs]-)[a-z0-9_-]{8,}",
            r#"|(?:api[-_]?key|token|password|secret|authorization)["']?\s*[:=]\s*\S+|\bbearer\s+[a-z0-9._-]+"#,
            r"|://[^\s/@:]+:[^\s/@]+@",
        )).expect("static sharing rules")
    });
    text.contains('\0') || PRIVATE.is_match(text)
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
enum Entry {
    Plan(String),
    Review(String),
    Feedback(String),
}

impl Entry {
    fn from_step(step: &Step) -> Option<Self> {
        match step {
            Step::Plan(item) => Some(Self::Plan(item.text.clone())),
            Step::Review(item) => Some(Self::Review(item.text.clone())),
            Step::RequestChanges(text) => Some(Self::Feedback(text.clone())),
            Step::Approve => None,
        }
    }

    fn parts(&self) -> (&'static str, &str) {
        match self {
            Self::Plan(body) => ("Plan", body),
            Self::Review(body) => ("Review", body),
            Self::Feedback(body) => ("Feedback", body),
        }
    }

    fn to_step(&self) -> Step {
        let imported = |text: &String| Contribution {
            text: text.clone(),
            generation: GenerationConfig::new(
                ProviderId::new("handoff"),
                ModelId::new("Imported"),
                EffortLevel::None,
            ),
        };
        match self {
            Self::Plan(text) => Step::Plan(imported(text)),
            Self::Review(text) => Step::Review(imported(text)),
            Self::Feedback(text) => Step::RequestChanges(text.clone()),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wire {
    format: String,
    task_id: String,
    revision_id: String,
    brief: String,
    entries: Vec<Entry>,
}

impl Wire {
    fn revision(&self) -> Result<String, BoardError> {
        let data = serde_json::to_vec(&(&self.format, &self.task_id, &self.brief, &self.entries))
            .map_err(|_| BoardError::InvalidPacket)?;
        Ok(hex::encode(Sha256::digest(data)))
    }

    fn checked(self) -> Result<Packet, BoardError> {
        if self.format != FORMAT
            || !valid_id(&self.task_id)
            || self.brief.len() > 32 * 1024
            || self.brief.trim().is_empty()
            || self.brief.trim() != self.brief
            || self.revision_id != self.revision()?
        {
            return Err(BoardError::InvalidPacket);
        }
        for (index, entry) in self.entries.iter().enumerate() {
            if !matches!(
                (index % 3, entry),
                (0, Entry::Plan(_)) | (1, Entry::Review(_)) | (2, Entry::Feedback(_))
            ) || entry.parts().1.trim().is_empty()
                || matches!(entry, Entry::Feedback(text) if text.len()>32*1024)
            {
                return Err(BoardError::InvalidPacket);
            }
        }
        if sensitive(&self.brief) || self.entries.iter().any(|entry| sensitive(entry.parts().1)) {
            return Err(BoardError::Sensitive);
        }
        let packet = Packet(self);
        packet.encode()?;
        Ok(packet)
    }
}

/// A validated snapshot. The revision identifies the text, not its author.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Packet(Wire);

impl Packet {
    /// # Errors
    /// Rejects oversized or sensitive snapshots.
    pub fn from_task(task: &ProjectTask) -> Result<Self, BoardError> {
        let mut wire = Wire {
            format: FORMAT.into(),
            task_id: task.portable_id().to_owned(),
            revision_id: String::new(),
            brief: task.brief().into(),
            entries: task.steps().iter().filter_map(Entry::from_step).collect(),
        };
        wire.revision_id = wire.revision()?;
        wire.checked()
    }

    /// # Errors
    /// Rejects unknown fields and malformed or unsafe snapshots.
    pub fn parse(text: &str) -> Result<Self, BoardError> {
        if text.len() > LIMIT {
            return Err(BoardError::InvalidPacket);
        }
        serde_json::from_str::<Wire>(text)
            .map_err(|_| BoardError::InvalidPacket)?
            .checked()
    }

    /// # Errors
    /// A packet must fit within the sharing limit.
    pub fn encode(&self) -> Result<String, BoardError> {
        serde_json::to_string(&self.0)
            .ok()
            .filter(|s| s.len() <= LIMIT)
            .ok_or(BoardError::InvalidPacket)
    }

    #[must_use]
    pub fn task_id(&self) -> &str {
        &self.0.task_id
    }

    #[must_use]
    pub fn revision_id(&self) -> &str {
        &self.0.revision_id
    }

    #[must_use]
    pub fn brief(&self) -> &str {
        &self.0.brief
    }

    pub fn entries(&self) -> impl ExactSizeIterator<Item = (&'static str, &str)> {
        self.0.entries.iter().map(Entry::parts)
    }

    /// Check that importing would only add new content. A preview is bound
    /// to the same local version again when the store takes its writer lock.
    ///
    /// # Errors
    /// Refuses repeated revisions, forks, rollbacks and changes after approval.
    pub fn preview(&self, board: &TaskBoard) -> Result<Option<TaskVersion>, BoardError> {
        let Some(task) = board
            .tasks()
            .iter()
            .find(|t| t.portable_id() == self.task_id())
        else {
            return Ok(None);
        };
        if task.stage() == Stage::Approved
            || task.brief() != self.brief()
            || task.steps().len() >= self.0.entries.len()
            || !self.0.entries.starts_with(
                &task
                    .steps()
                    .iter()
                    .filter_map(Entry::from_step)
                    .collect::<Vec<_>>(),
            )
        {
            return Err(BoardError::RevisionConflict);
        }
        Ok(Some(task.version()))
    }

    pub(crate) fn new_steps(&self, offset: usize) -> impl Iterator<Item = Step> + '_ {
        self.0.entries.iter().skip(offset).map(Entry::to_step)
    }
}

#[cfg(test)]
#[path = "../test/handoff.rs"]
mod tests;
