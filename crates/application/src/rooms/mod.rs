//! Permissioned project rooms over a pinned TLS connection to a loopback host.
//! Call the blocking host and client methods from a background worker.

mod binding;
mod client;
mod review;
mod state;
mod storage;
mod transport;

use rand::TryRng as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use subtle::ConstantTimeEq as _;

pub use binding::RoomBinding;
pub use client::{RoomClient, RoomCredentials, RoomHost};

pub type MemberId = String;
pub type RoomId = String;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomRole {
    Owner,
    Viewer,
    Reviewer,
    Contributor,
}

impl RoomRole {
    #[must_use]
    pub const fn may_contribute(self) -> bool {
        matches!(self, Self::Owner | Self::Contributor)
    }

    #[must_use]
    pub const fn may_review(self) -> bool {
        matches!(self, Self::Owner | Self::Contributor | Self::Reviewer)
    }

    #[must_use]
    pub const fn supports(self, agent: Option<AgentRole>) -> bool {
        match agent {
            None => true,
            Some(AgentRole::Planner) => self.may_contribute(),
            Some(AgentRole::Reviewer) => self.may_review(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentRole {
    Planner,
    Reviewer,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomMember {
    pub id: MemberId,
    pub name: String,
    pub role: RoomRole,
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Participant {
    pub member_id: MemberId,
    pub agent: Option<AgentRole>,
}

impl RoomMember {
    fn participant(&self, agent: Option<AgentRole>) -> Result<Participant, RoomError> {
        if !self.role.supports(agent) {
            return Err(RoomError::Forbidden);
        }
        Ok(Participant {
            member_id: self.id.clone(),
            agent,
        })
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LineRange {
    /// One-based, inclusive.
    pub start: u32,
    /// One-based, inclusive.
    pub end: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SharedDiff {
    pub task_id: String,
    /// A project-relative label for text explicitly provided by the sender.
    pub path: String,
    pub version: String,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum PresenceTarget {
    Diff {
        task_id: String,
        path: String,
        version: String,
        range: Option<LineRange>,
    },
    AgentStep {
        task_id: String,
        step: String,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum RoomAction {
    PublishTask {
        task_id: String,
        revision_id: String,
        packet: String,
    },
    SendMessage {
        task_id: String,
        recipient: Participant,
        agent: Option<AgentRole>,
        reply_to: Option<u64>,
        text: String,
    },
    PublishDiff {
        diff: SharedDiff,
        expected_version: Option<String>,
    },
    AddFinding {
        task_id: String,
        path: String,
        version: String,
        range: LineRange,
        agent: Option<AgentRole>,
        text: String,
    },
    SetFindingResolved {
        finding_id: u64,
        resolved: bool,
    },
    ReplyFinding {
        finding_id: u64,
        text: String,
    },
    SetPresence {
        agent: Option<AgentRole>,
        target: Option<PresenceTarget>,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomTaskEvent {
    pub id: u64,
    pub author: RoomMember,
    pub task_id: String,
    pub revision_id: String,
    pub packet: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomMessage {
    pub id: u64,
    pub author: Participant,
    pub recipient: Participant,
    pub task_id: String,
    pub reply_to: Option<u64>,
    pub thread_id: u64,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewFinding {
    pub id: u64,
    pub author: Participant,
    pub task_id: String,
    pub path: String,
    pub version: String,
    pub range: LineRange,
    pub original_version: String,
    pub original_range: LineRange,
    pub text: String,
    pub resolved: bool,
    pub outdated: bool,
    #[serde(default)]
    pub replies: Vec<FindingReply>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FindingReply {
    pub id: u64,
    pub author: Participant,
    pub text: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomPresence {
    pub participant: Participant,
    pub target: PresenceTarget,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomSnapshot {
    pub room_id: RoomId,
    pub project: String,
    pub member: RoomMember,
    pub members: Vec<RoomMember>,
    pub task_events: Vec<RoomTaskEvent>,
    pub messages: Vec<RoomMessage>,
    pub diffs: Vec<SharedDiff>,
    pub findings: Vec<ReviewFinding>,
    pub presence: Vec<RoomPresence>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum RoomError {
    #[error("Couldn’t connect to the project room. Check the local host or private tunnel.")]
    Unavailable,
    #[error("The room credentials or invitation are invalid, expired, or revoked.")]
    Authentication,
    #[error("Your role does not allow this room action.")]
    Forbidden,
    #[error("The room action contains invalid or unsupported data.")]
    Invalid,
    #[error("The room state changed. Refresh it before retrying.")]
    Conflict,
    #[error("This project room or exchange has reached its size limit.")]
    Limit,
    #[error("Couldn’t open or save the project room in the local profile.")]
    Storage,
}

fn random_hex<const N: usize>() -> Result<String, RoomError> {
    let mut bytes = [0; N];
    rand::rngs::SysRng
        .try_fill_bytes(&mut bytes)
        .map_err(|_| RoomError::Storage)?;
    Ok(hex::encode(bytes))
}

fn is_hex(text: &str, len: usize) -> bool {
    text.len() == len
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn digest(bytes: impl AsRef<[u8]>) -> String {
    hex::encode(Sha256::digest(bytes.as_ref()))
}

fn hash_matches(expected: &str, actual: &str) -> bool {
    bool::from(expected.as_bytes().ct_eq(actual.as_bytes()))
}

fn valid_text(text: &str, max: usize) -> bool {
    text.len() <= max && !text.trim().is_empty() && !text.contains('\0')
}

fn valid_label(text: &str, max: usize) -> bool {
    valid_text(text, max) && !text.chars().any(char::is_control)
}

#[cfg(test)]
mod tests;
