mod storage;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use magenta_core::handoff::Packet;
use serde::{Deserialize, Serialize};

use super::review::Reviews;
use super::transport::{Operation, Request, Response};
use super::{
    AgentRole, FindingReply, MemberId, Participant, PresenceTarget, ReviewFinding, RoomAction,
    RoomError, RoomMember, RoomMessage, RoomPresence, RoomRole, RoomSnapshot, RoomTaskEvent,
    digest, hash_matches, is_hex, random_hex, valid_label, valid_text,
};

pub(super) use storage::RoomFile;

const MAX_MEMBERS: usize = 64;
const MAX_INVITES: usize = 64;
const MAX_TASK_EVENTS: usize = 512;
const MAX_MESSAGES: usize = 1024;
const MAX_AGENT_PER_THREAD: usize = 4;
const MAX_AGENT_PER_TASK: usize = 32;
const MAX_RECEIPTS: usize = 8192;
const INVITE_SECONDS: u64 = 24 * 60 * 60;
const PRESENCE_LIFETIME: Duration = Duration::from_secs(15);

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DiskRoom {
    pub(super) format: u8,
    pub(super) room_id: String,
    pub(super) endpoint: SocketAddr,
    pub(super) private_key: Vec<u8>,
    project: String,
    members: Vec<Membership>,
    invites: Vec<Invitation>,
    last_event: u64,
    task_events: Vec<RoomTaskEvent>,
    messages: Vec<RoomMessage>,
    reviews: Reviews,
    receipts: Vec<Receipt>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Membership {
    member: RoomMember,
    token_hash: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Invitation {
    token_hash: String,
    role: RoomRole,
    valid_until: u64,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    member_id: MemberId,
    request_id: String,
    action_hash: String,
    event: u64,
}

impl DiskRoom {
    pub(super) fn new(
        room_id: String,
        endpoint: SocketAddr,
        private_key: Vec<u8>,
        project: &str,
        owner: &str,
        member_id: MemberId,
        token: &str,
    ) -> Result<Self, RoomError> {
        if !valid_label(project.trim(), 256) || !valid_label(owner.trim(), 96) {
            return Err(RoomError::Invalid);
        }
        Ok(Self {
            format: 1,
            room_id,
            endpoint,
            private_key,
            project: project.trim().to_owned(),
            members: vec![Membership {
                member: RoomMember {
                    id: member_id,
                    name: owner.trim().to_owned(),
                    role: RoomRole::Owner,
                },
                token_hash: Some(digest(token)),
            }],
            invites: Vec::new(),
            last_event: 0,
            task_events: Vec::new(),
            messages: Vec::new(),
            reviews: Reviews::default(),
            receipts: Vec::new(),
        })
    }

    pub(super) fn authenticate(&self, id: &str, token: &str) -> Result<RoomMember, RoomError> {
        if !is_hex(id, 32) || !is_hex(token, 64) {
            return Err(RoomError::Authentication);
        }
        let (member, token_hash) = self
            .members
            .iter()
            .find(|record| record.member.id == id)
            .and_then(|record| Some((&record.member, record.token_hash.as_deref()?)))
            .ok_or(RoomError::Authentication)?;
        if !hash_matches(token_hash, &digest(token)) {
            return Err(RoomError::Authentication);
        }
        Ok(member.clone())
    }

    fn task_exists(&self, task_id: &str) -> Result<(), RoomError> {
        if self
            .task_events
            .iter()
            .any(|event| event.task_id == task_id)
        {
            Ok(())
        } else {
            Err(RoomError::Conflict)
        }
    }

    fn invite(&mut self, role: RoomRole) -> Result<String, RoomError> {
        if role == RoomRole::Owner {
            return Err(RoomError::Forbidden);
        }
        let now = now_seconds();
        self.invites.retain(|invite| invite.valid_until > now);
        if self.invites.len() >= MAX_INVITES || self.members.len() >= MAX_MEMBERS {
            return Err(RoomError::Limit);
        }
        let token = random_hex::<32>()?;
        self.invites.push(Invitation {
            token_hash: digest(&token),
            role,
            valid_until: now + INVITE_SECONDS,
        });
        Ok(token)
    }

    fn join(&mut self, invite: &str, name: &str) -> Result<Response, RoomError> {
        if !is_hex(invite, 64) {
            return Err(RoomError::Authentication);
        }
        let hash = digest(invite);
        let now = now_seconds();
        let index = self
            .invites
            .iter()
            .position(|invite| invite.valid_until > now && hash_matches(&invite.token_hash, &hash))
            .ok_or(RoomError::Authentication)?;
        if !valid_label(name.trim(), 96) {
            return Err(RoomError::Invalid);
        }
        if self.members.len() >= MAX_MEMBERS {
            return Err(RoomError::Limit);
        }
        let id = random_hex::<16>()?;
        let token = random_hex::<32>()?;
        let role = self.invites.swap_remove(index).role;
        self.members.push(Membership {
            member: RoomMember {
                id: id.clone(),
                name: name.trim().to_owned(),
                role,
            },
            token_hash: Some(digest(&token)),
        });
        Ok(Response::Joined {
            member_id: id,
            token,
        })
    }

    fn revoke(&mut self, member_id: &str) -> Result<(), RoomError> {
        let record = self
            .members
            .iter_mut()
            .find(|record| record.member.id == member_id)
            .ok_or(RoomError::Conflict)?;
        if record.member.role == RoomRole::Owner {
            return Err(RoomError::Forbidden);
        }
        record.token_hash = None;
        Ok(())
    }

    fn active(&self, member_id: &str) -> Option<&RoomMember> {
        self.members
            .iter()
            .find(|record| record.member.id == member_id && record.token_hash.is_some())
            .map(|record| &record.member)
    }

    fn publish_task(
        &mut self,
        id: u64,
        member: &RoomMember,
        task_id: String,
        revision_id: String,
        packet: String,
    ) -> Result<u64, RoomError> {
        if !member.role.may_contribute() {
            return Err(RoomError::Forbidden);
        }
        if !is_hex(&task_id, 32) || !is_hex(&revision_id, 64) || packet.len() > 256 * 1024 {
            return Err(RoomError::Invalid);
        }
        let parsed = Packet::parse(&packet).map_err(|_| RoomError::Invalid)?;
        if parsed.task_id() != task_id || parsed.revision_id() != revision_id {
            return Err(RoomError::Invalid);
        }
        let mut history = self
            .task_events
            .iter()
            .rev()
            .filter(|event| event.task_id == task_id);
        if let Some(event) = history
            .clone()
            .find(|event| event.revision_id == revision_id)
        {
            return Ok(event.id);
        }
        if let Some(latest) = history.next() {
            let previous = Packet::parse(&latest.packet).map_err(|_| RoomError::Storage)?;
            if previous.brief() != parsed.brief()
                || previous.entries().len() >= parsed.entries().len()
                || !previous
                    .entries()
                    .zip(parsed.entries())
                    .all(|(prior, next)| prior == next)
            {
                return Err(RoomError::Conflict);
            }
        }
        if self.task_events.len() >= MAX_TASK_EVENTS {
            return Err(RoomError::Limit);
        }
        self.task_events.push(RoomTaskEvent {
            id,
            author: member.clone(),
            task_id,
            revision_id,
            packet,
        });
        Ok(id)
    }

    fn message(&mut self, mut message: RoomMessage) -> Result<(), RoomError> {
        self.task_exists(&message.task_id)?;
        if !valid_text(&message.text, 8192) || message.author == message.recipient {
            return Err(RoomError::Invalid);
        }
        let recipient = self
            .active(&message.recipient.member_id)
            .ok_or(RoomError::Conflict)?;
        if !recipient.role.supports(message.recipient.agent) {
            return Err(RoomError::Forbidden);
        }
        if let Some(reply_to) = message.reply_to {
            let original = self
                .messages
                .iter()
                .find(|item| {
                    (item.id, &item.task_id, &item.author, &item.recipient)
                        == (
                            reply_to,
                            &message.task_id,
                            &message.recipient,
                            &message.author,
                        )
                })
                .ok_or(RoomError::Forbidden)?;
            message.thread_id = original.thread_id;
        }
        if self.messages.len() >= MAX_MESSAGES {
            return Err(RoomError::Limit);
        }
        if message.author.agent.is_some() {
            let agent_messages = self
                .messages
                .iter()
                .filter(|item| item.task_id == message.task_id && item.author.agent.is_some());
            if agent_messages
                .clone()
                .filter(|item| item.thread_id == message.thread_id)
                .count()
                >= MAX_AGENT_PER_THREAD
                || agent_messages
                    .filter(|item| item.author.member_id == message.author.member_id)
                    .count()
                    >= MAX_AGENT_PER_TASK
            {
                return Err(RoomError::Limit);
            }
        }
        self.messages.push(message);
        Ok(())
    }

    fn apply(&mut self, member: &RoomMember, action: RoomAction) -> Result<u64, RoomError> {
        let id = self.last_event.checked_add(1).ok_or(RoomError::Limit)?;
        match action {
            RoomAction::PublishTask {
                task_id,
                revision_id,
                packet,
            } => {
                let event = self.publish_task(id, member, task_id, revision_id, packet)?;
                if event != id {
                    return Ok(event);
                }
            }
            RoomAction::SendMessage {
                task_id,
                recipient,
                agent,
                reply_to,
                text,
            } => self.message(RoomMessage {
                id,
                author: member.participant(agent)?,
                recipient,
                task_id,
                reply_to,
                thread_id: id,
                text,
            })?,
            RoomAction::PublishDiff {
                diff,
                expected_version,
            } => {
                if !member.role.may_contribute() {
                    return Err(RoomError::Forbidden);
                }
                self.task_exists(&diff.task_id)?;
                self.reviews.publish(diff, expected_version.as_deref())?;
            }
            RoomAction::AddFinding {
                task_id,
                path,
                version,
                range,
                agent,
                text,
            } => {
                if !member.role.may_review() || agent == Some(AgentRole::Planner) {
                    return Err(RoomError::Forbidden);
                }
                self.reviews.add(ReviewFinding {
                    id,
                    author: member.participant(agent)?,
                    task_id,
                    path,
                    original_version: version.clone(),
                    version,
                    range,
                    original_range: range,
                    text,
                    resolved: false,
                    outdated: false,
                    replies: Vec::new(),
                })?;
            }
            RoomAction::SetFindingResolved {
                finding_id,
                resolved,
            } => {
                if !member.role.may_review() {
                    return Err(RoomError::Forbidden);
                }
                self.reviews.resolve(finding_id, resolved)?;
            }
            RoomAction::ReplyFinding { finding_id, text } => {
                if !member.role.may_review() {
                    return Err(RoomError::Forbidden);
                }
                self.reviews.reply(
                    finding_id,
                    FindingReply {
                        id,
                        author: member.participant(None)?,
                        text,
                    },
                )?;
            }
            RoomAction::SetPresence { .. } => return Err(RoomError::Invalid),
        }
        self.last_event = id;
        Ok(id)
    }
}

pub(super) struct Session {
    disk: DiskRoom,
    file: RoomFile,
    presence: HashMap<Participant, (Instant, PresenceTarget)>,
}

impl Session {
    pub(super) fn new(disk: DiskRoom, file: RoomFile) -> Self {
        Self {
            disk,
            file,
            presence: HashMap::new(),
        }
    }

    pub(super) fn handle(&mut self, request: Request) -> Result<Response, RoomError> {
        match request {
            Request::Join {
                room_id,
                invite,
                name,
            } => {
                if room_id != self.disk.room_id {
                    return Err(RoomError::Authentication);
                }
                self.update(|next| next.join(&invite, &name))
            }
            Request::Member {
                room_id,
                member_id,
                token,
                operation,
            } => {
                if room_id != self.disk.room_id {
                    return Err(RoomError::Authentication);
                }
                let member = self.disk.authenticate(&member_id, &token)?;
                self.handle_member(&member, operation)
            }
        }
    }

    fn handle_member(
        &mut self,
        member: &RoomMember,
        operation: Operation,
    ) -> Result<Response, RoomError> {
        match operation {
            Operation::Poll => Ok(Response::Snapshot(Box::new(self.snapshot(member)))),
            Operation::Invite(role) => {
                Self::check_owner(member)?;
                let token = self.update(|next| next.invite(role))?;
                Ok(Response::Invite(token))
            }
            Operation::Revoke(member_id) => {
                Self::check_owner(member)?;
                self.update(|next| next.revoke(&member_id))?;
                self.presence
                    .retain(|participant, _| participant.member_id != member_id);
                Ok(Response::Revoked)
            }
            Operation::Send { request_id, action } => {
                self.submit(member, request_id, action).map(Response::Event)
            }
        }
    }

    const fn check_owner(member: &RoomMember) -> Result<(), RoomError> {
        match member.role {
            RoomRole::Owner => Ok(()),
            _ => Err(RoomError::Forbidden),
        }
    }

    fn update<T>(
        &mut self,
        change: impl FnOnce(&mut DiskRoom) -> Result<T, RoomError>,
    ) -> Result<T, RoomError> {
        let mut next = self.disk.clone();
        let result = change(&mut next)?;
        self.file.save(&next)?;
        self.disk = next;
        Ok(result)
    }

    fn submit(
        &mut self,
        member: &RoomMember,
        request_id: String,
        action: RoomAction,
    ) -> Result<u64, RoomError> {
        if !is_hex(&request_id, 32) {
            return Err(RoomError::Invalid);
        }
        if let RoomAction::SetPresence { agent, target } = action {
            self.set_presence(member, agent, target)?;
            return Ok(0);
        }
        let action_hash = digest(serde_json::to_vec(&action).map_err(|_| RoomError::Invalid)?);
        if let Some(receipt) = self
            .disk
            .receipts
            .iter()
            .find(|item| item.member_id == member.id && item.request_id == request_id)
        {
            return if receipt.action_hash == action_hash {
                Ok(receipt.event)
            } else {
                Err(RoomError::Conflict)
            };
        }
        if self.disk.receipts.len() >= MAX_RECEIPTS {
            return Err(RoomError::Limit);
        }

        self.update(|next| {
            let event = next.apply(member, action)?;
            next.receipts.push(Receipt {
                member_id: member.id.clone(),
                request_id,
                action_hash,
                event,
            });
            Ok(event)
        })
    }

    fn set_presence(
        &mut self,
        member: &RoomMember,
        agent: Option<AgentRole>,
        target: Option<PresenceTarget>,
    ) -> Result<(), RoomError> {
        let participant = member.participant(agent)?;
        if let Some(target) = target {
            match &target {
                PresenceTarget::Diff {
                    task_id,
                    path,
                    version,
                    range,
                } => self
                    .disk
                    .reviews
                    .check_range(task_id, path, version, *range)?,
                PresenceTarget::AgentStep { task_id, step } => {
                    if agent.is_none() || !valid_label(step, 256) {
                        return Err(RoomError::Invalid);
                    }
                    self.disk.task_exists(task_id)?;
                }
            }
            self.presence.insert(participant, (Instant::now(), target));
        } else {
            self.presence.remove(&participant);
        }
        Ok(())
    }

    fn snapshot(&mut self, member: &RoomMember) -> RoomSnapshot {
        self.presence.retain(|_, (updated, target)| {
            updated.elapsed() < PRESENCE_LIFETIME
                && match target {
                    PresenceTarget::Diff {
                        task_id,
                        path,
                        version,
                        range,
                    } => self
                        .disk
                        .reviews
                        .check_range(task_id, path, version, *range)
                        .is_ok(),
                    PresenceTarget::AgentStep { .. } => true,
                }
        });
        RoomSnapshot {
            room_id: self.disk.room_id.clone(),
            project: self.disk.project.clone(),
            member: member.clone(),
            members: self
                .disk
                .members
                .iter()
                .filter(|record| record.token_hash.is_some())
                .map(|record| record.member.clone())
                .collect(),
            task_events: self.disk.task_events.clone(),
            messages: self
                .disk
                .messages
                .iter()
                .filter(|message| {
                    message.author.member_id == member.id
                        || message.recipient.member_id == member.id
                })
                .cloned()
                .collect(),
            diffs: self.disk.reviews.diffs.clone(),
            findings: self.disk.reviews.findings.clone(),
            presence: self
                .presence
                .iter()
                .map(|(participant, (_, target))| RoomPresence {
                    participant: participant.clone(),
                    target: target.clone(),
                })
                .collect(),
        }
    }
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
