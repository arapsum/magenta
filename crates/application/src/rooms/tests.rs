use std::path::Path;
use std::thread;

use magenta_core::handoff::Packet;
use magenta_core::project_tasks::{Change, Contribution, Step, TaskBoard};
use magenta_core::{EffortLevel, GenerationConfig, ModelId, ProviderId};

use super::*;

fn create_room(profile: &Path) -> (RoomHost, RoomClient) {
    RoomHost::create(profile, "Updates", "Owner").expect("create project room")
}

fn join(host: &RoomHost, owner: &RoomClient, role: RoomRole, name: &str) -> RoomClient {
    let invite = owner.invite(role).expect("invite participant");
    RoomClient::join(host.endpoint(), &invite, name).expect("join project room")
}

fn task() -> (String, RoomAction) {
    let mut board = TaskBoard::default();
    board
        .apply(Change::Create("Implement task title validation".into()))
        .expect("new task");
    let action = revision(&board);
    (board.tasks()[0].portable_id().into(), action)
}

fn revision(board: &TaskBoard) -> RoomAction {
    let packet = Packet::from_task(&board.tasks()[0]).expect("valid packet");
    let task_id = packet.task_id().to_owned();
    RoomAction::PublishTask {
        task_id,
        revision_id: packet.revision_id().into(),
        packet: packet.encode().expect("portable packet"),
    }
}

fn participant(client: &RoomClient, agent: Option<AgentRole>) -> Participant {
    Participant {
        member_id: client.credentials().member_id.clone(),
        agent,
    }
}

fn message(
    task_id: &str,
    recipient: Participant,
    agent: Option<AgentRole>,
    reply_to: Option<u64>,
) -> RoomAction {
    RoomAction::SendMessage {
        task_id: task_id.into(),
        recipient,
        agent,
        reply_to,
        text: "Could you check the validation?".into(),
    }
}

#[test]
fn restart_waits_for_a_closing_listener_without_switching_ports() {
    let closing = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
    let endpoint = closing.local_addr().unwrap();
    let listener = thread::scope(|scope| {
        scope.spawn(move || {
            thread::sleep(std::time::Duration::from_millis(50));
            drop(closing);
        });
        client::bind(endpoint).unwrap()
    });
    assert_eq!(listener.local_addr().unwrap(), endpoint);
}

#[test]
fn single_use_invites_and_revocation_survive_restart() {
    let profile = tempfile::tempdir().unwrap();
    let (host, owner) = create_room(profile.path());
    let invite = owner.invite(RoomRole::Viewer).unwrap();
    let endpoint = host.endpoint();
    let (first, second) = thread::scope(|scope| {
        let first = scope.spawn(|| RoomClient::join(endpoint, &invite, "First teammate"));
        let second = scope.spawn(|| RoomClient::join(endpoint, &invite, "Second teammate"));
        (first.join().unwrap(), second.join().unwrap())
    });
    let ((Ok(viewer), Err(RoomError::Authentication))
    | (Err(RoomError::Authentication), Ok(viewer))) = (first, second)
    else {
        panic!("only one redemption should succeed");
    };

    let (_, publish) = task();
    owner.send(publish).unwrap();
    assert_eq!(viewer.poll().unwrap().member.role, RoomRole::Viewer);
    let stored = serde_json::to_string(viewer.credentials()).unwrap();
    let viewer = RoomClient::from_credentials(serde_json::from_str(&stored).unwrap());
    let storage_path = profile
        .path()
        .join("rooms")
        .join(format!("{}.json", owner.credentials().room_id));
    let state = std::fs::read_to_string(storage_path).unwrap();
    let token = serde_json::from_str::<serde_json::Value>(&stored).unwrap()["token"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(!state.contains(&token));
    assert!(!format!("{viewer:?}").contains(&token));
    assert!(
        !serde_json::to_string(&viewer.poll().unwrap())
            .unwrap()
            .contains(&token)
    );

    let owner_credential = owner.credentials().clone();
    assert!(matches!(
        RoomHost::resume(profile.path(), &owner_credential),
        Err(RoomError::Conflict)
    ));
    drop(host);
    assert_eq!(viewer.poll(), Err(RoomError::Unavailable));
    assert!(matches!(
        RoomHost::resume(profile.path(), viewer.credentials()),
        Err(RoomError::Forbidden)
    ));
    let host = RoomHost::resume(profile.path(), &owner_credential).unwrap();
    assert_eq!(host.endpoint(), endpoint);
    assert_eq!(viewer.poll().unwrap().task_events.len(), 1);
    owner.revoke(&viewer.credentials().member_id).unwrap();
    assert_eq!(viewer.poll(), Err(RoomError::Authentication));
    drop(host);
    let _host = RoomHost::resume(profile.path(), &owner_credential).unwrap();
    assert_eq!(viewer.poll(), Err(RoomError::Authentication));
    assert_eq!(owner.poll().unwrap().members.len(), 1);
}

#[test]
fn wrong_host_and_forged_member_are_rejected() {
    let profile = tempfile::tempdir().unwrap();
    let (host, owner) = create_room(profile.path());
    let (other, other_owner) = create_room(profile.path());
    assert_eq!(other_owner.poll().unwrap().members.len(), 1);
    let invite = owner.invite(RoomRole::Viewer).unwrap();
    assert!(matches!(
        RoomClient::join(other.endpoint(), &invite, "Outsider"),
        Err(RoomError::Authentication)
    ));
    let viewer = RoomClient::join(host.endpoint(), &invite, "Viewer").unwrap();
    let wrong = RoomClient::from_credentials(
        viewer
            .credentials()
            .clone()
            .with_endpoint(other.endpoint())
            .unwrap(),
    );
    assert_eq!(wrong.poll(), Err(RoomError::Authentication));

    let mut forged = serde_json::to_value(viewer.credentials()).unwrap();
    forged["member_id"] = owner.credentials().member_id.clone().into();
    let forged = RoomClient::from_credentials(serde_json::from_value(forged).unwrap());
    assert_eq!(forged.poll(), Err(RoomError::Authentication));

    let (_, publish) = task();
    assert_eq!(viewer.send(publish.clone()), Err(RoomError::Forbidden));
    owner.send(publish).unwrap();
    assert_eq!(other_owner.poll().unwrap().task_events, []);
    assert!(matches!(
        RoomClient::join("192.0.2.1:3030".parse().unwrap(), &invite, "Remote"),
        Err(RoomError::Invalid)
    ));
}

#[test]
fn task_revisions_and_addressed_messages_are_deduplicated_and_scoped() {
    let profile = tempfile::tempdir().unwrap();
    let (host, owner) = create_room(profile.path());
    let reviewer = join(&host, &owner, RoomRole::Reviewer, "Reviewer");
    let contributor = join(&host, &owner, RoomRole::Contributor, "Contributor");
    let viewer = join(&host, &owner, RoomRole::Viewer, "Viewer");
    let (task_id, publish) = task();
    let id = contributor.send(publish.clone()).unwrap();
    assert_eq!(contributor.send(publish).unwrap(), id);
    assert_eq!(reviewer.poll().unwrap().task_events.len(), 1);
    assert_eq!(reviewer.invite(RoomRole::Viewer), Err(RoomError::Forbidden));
    assert_eq!(
        viewer.send(message(
            &task_id,
            participant(&reviewer, None),
            Some(AgentRole::Planner),
            None
        )),
        Err(RoomError::Forbidden)
    );

    let action = message(
        &task_id,
        participant(&reviewer, None),
        Some(AgentRole::Planner),
        None,
    );
    let request_id = RoomClient::new_request_id().unwrap();
    let id = contributor.submit(&request_id, action.clone()).unwrap();
    let credentials = owner.credentials().clone();
    drop(host);
    let _host = RoomHost::resume(profile.path(), &credentials).unwrap();
    assert_eq!(contributor.submit(&request_id, action).unwrap(), id);
    assert_eq!(
        contributor.submit(
            &request_id,
            message(&task_id, participant(&reviewer, None), None, None)
        ),
        Err(RoomError::Conflict)
    );

    assert_eq!(owner.poll().unwrap().messages, []);
    assert_eq!(viewer.poll().unwrap().messages, []);
    let posted = reviewer.poll().unwrap().messages;
    assert_eq!(posted.len(), 1);
    assert_eq!(
        posted[0].author,
        participant(&contributor, Some(AgentRole::Planner))
    );
    assert_eq!(posted[0].recipient, participant(&reviewer, None));
    for inaccessible in [id, id + 1] {
        assert_eq!(
            viewer.send(message(
                &task_id,
                participant(&contributor, Some(AgentRole::Planner)),
                None,
                Some(inaccessible)
            )),
            Err(RoomError::Forbidden)
        );
    }
    let reply = reviewer
        .send(message(
            &task_id,
            participant(&contributor, Some(AgentRole::Planner)),
            None,
            Some(id),
        ))
        .unwrap();
    assert_eq!(contributor.poll().unwrap().messages[1].thread_id, id);

    let followup = message(
        &task_id,
        participant(&reviewer, None),
        Some(AgentRole::Planner),
        Some(reply),
    );
    for _ in 0..3 {
        contributor.send(followup.clone()).unwrap();
    }
    assert_eq!(contributor.send(followup), Err(RoomError::Limit));
}

#[test]
fn room_task_history_accepts_extensions_and_rejects_forks() {
    let profile = tempfile::tempdir().unwrap();
    let (_host, owner) = create_room(profile.path());
    let mut board = TaskBoard::default();
    board
        .apply(Change::Create("Validate task titles".into()))
        .unwrap();
    let initial = revision(&board);
    let first = owner.send(initial.clone()).unwrap();
    let mut fork = board.clone();
    let generation = GenerationConfig::new(
        ProviderId::new("mock"),
        ModelId::new("mock"),
        EffortLevel::None,
    );
    for (board, text) in [
        (&mut board, "Validate in the handler"),
        (&mut fork, "Validate in the service"),
    ] {
        board
            .apply(Change::Append(
                board.tasks()[0].version(),
                Step::Plan(Contribution {
                    generation: generation.clone(),
                    text: text.into(),
                }),
            ))
            .unwrap();
    }
    let extension = owner.send(revision(&board)).unwrap();
    assert!(extension > first);
    assert_eq!(owner.send(revision(&fork)), Err(RoomError::Conflict));
    assert_eq!(owner.send(initial).unwrap(), first);
    assert_eq!(owner.poll().unwrap().task_events.len(), 2);
}

fn diff(task_id: &str, version: &str, text: &str, expected_version: Option<&str>) -> RoomAction {
    RoomAction::PublishDiff {
        diff: SharedDiff {
            task_id: task_id.into(),
            path: "src/task.rs".into(),
            version: version.into(),
            text: text.into(),
        },
        expected_version: expected_version.map(str::to_owned),
    }
}

#[test]
fn reviews_carry_only_unique_ranges_and_follow_stops_on_revocation() {
    let profile = tempfile::tempdir().unwrap();
    let (host, owner) = create_room(profile.path());
    let reviewer = join(&host, &owner, RoomRole::Reviewer, "Reviewer");
    let viewer = join(&host, &owner, RoomRole::Viewer, "Viewer");
    let (task_id, publish) = task();
    owner.send(publish).unwrap();
    let draft = diff(&task_id, "v1", "intro\nvalidate title\nreturn\n", None);
    assert_eq!(reviewer.send(draft.clone()), Err(RoomError::Forbidden));
    owner.send(draft).unwrap();

    let range = LineRange { start: 2, end: 3 };
    let finding = RoomAction::AddFinding {
        task_id: task_id.clone(),
        path: "src/task.rs".into(),
        version: "v1".into(),
        range,
        agent: Some(AgentRole::Reviewer),
        text: "Check whitespace-only input.".into(),
    };
    assert_eq!(viewer.send(finding.clone()), Err(RoomError::Forbidden));
    let id = reviewer.send(finding).unwrap();
    let shared_range = RoomAction::SetPresence {
        agent: None,
        target: Some(PresenceTarget::Diff {
            task_id: task_id.clone(),
            path: "src/task.rs".into(),
            version: "v1".into(),
            range: Some(range),
        }),
    };
    reviewer.send(shared_range).unwrap();
    assert_eq!(viewer.poll().unwrap().presence.len(), 1);
    owner
        .send(diff(
            &task_id,
            "v2",
            "intro\nnew line\nvalidate title\nreturn\n",
            Some("v1"),
        ))
        .unwrap();
    let state = viewer.poll().unwrap();
    assert_eq!(state.presence, []);
    let current = &state.findings[0];
    assert_eq!(
        current.author,
        participant(&reviewer, Some(AgentRole::Reviewer))
    );
    assert_eq!(current.original_range, range);
    assert_eq!(current.original_version, "v1");
    assert_eq!(current.range, LineRange { start: 3, end: 4 });
    assert_eq!(current.version, "v2");
    assert!(!current.outdated);
    assert_eq!(
        owner.send(diff(&task_id, "other", "race", Some("v1"))),
        Err(RoomError::Conflict)
    );
    owner
        .send(diff(
            &task_id,
            "v3",
            "validate title\nreturn\nvalidate title\nreturn\n",
            Some("v2"),
        ))
        .unwrap();
    assert!(viewer.poll().unwrap().findings[0].outdated);
    let reply = RoomAction::ReplyFinding {
        finding_id: id,
        text: "I will check the updated range.".into(),
    };
    assert_eq!(viewer.send(reply.clone()), Err(RoomError::Forbidden));
    let reply_id = reviewer.send(reply).unwrap();
    for resolved in [true, false] {
        let decision = RoomAction::SetFindingResolved {
            finding_id: id,
            resolved,
        };
        assert_eq!(viewer.send(decision.clone()), Err(RoomError::Forbidden));
        reviewer.send(decision).unwrap();
        let room = viewer.poll().unwrap();
        assert_eq!(room.findings[0].resolved, resolved);
        assert_eq!(room.findings[0].replies[0].id, reply_id);
        assert_eq!(
            room.findings[0].replies[0].author,
            participant(&reviewer, None)
        );
    }

    reviewer
        .send(RoomAction::SetPresence {
            agent: Some(AgentRole::Reviewer),
            target: Some(PresenceTarget::AgentStep {
                task_id,
                step: "Checking validation".into(),
            }),
        })
        .unwrap();
    assert_eq!(viewer.poll().unwrap().presence.len(), 1);
    owner.revoke(&reviewer.credentials().member_id).unwrap();
    assert_eq!(viewer.poll().unwrap().presence, []);
    assert_eq!(reviewer.poll(), Err(RoomError::Authentication));
}

#[test]
fn credential_binding_is_private_and_project_scoped() {
    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile");
    let first_project = root.path().join("first");
    let second_project = root.path().join("second");
    std::fs::create_dir(&first_project).unwrap();
    std::fs::create_dir(&second_project).unwrap();
    let (host, owner) = create_room(&profile);
    let guest = join(&host, &owner, RoomRole::Viewer, "Guest");
    let binding = RoomBinding {
        credentials: owner.credentials().clone(),
        host: true,
    };
    let other = RoomBinding {
        credentials: guest.credentials().clone(),
        host: false,
    };
    assert!(
        RoomBinding::load(&profile, &first_project)
            .unwrap()
            .is_none()
    );
    binding.save(&profile, &first_project).unwrap();
    binding.save(&profile, &first_project).unwrap();
    assert_eq!(
        other.save(&profile, &first_project),
        Err(RoomError::Conflict)
    );
    assert!(
        RoomBinding::load(&profile, &second_project)
            .unwrap()
            .is_none()
    );
    let loaded = RoomBinding::load(&profile, &first_project)
        .unwrap()
        .unwrap();
    assert!(loaded.host);
    assert_eq!(
        RoomClient::from_credentials(loaded.credentials)
            .poll()
            .unwrap()
            .member
            .role,
        RoomRole::Owner
    );
    other.save(&profile, &second_project).unwrap();
    RoomBinding::forget(&profile, &first_project).unwrap();
    assert!(
        RoomBinding::load(&profile, &first_project)
            .unwrap()
            .is_none()
    );
    assert!(
        !RoomBinding::load(&profile, &second_project)
            .unwrap()
            .unwrap()
            .host
    );
    assert_eq!(
        RoomBinding::check_location(&first_project.join("profile"), &first_project),
        Err(RoomError::Invalid)
    );
    assert_eq!(
        binding.save(&first_project.join("profile"), &first_project),
        Err(RoomError::Invalid)
    );
    assert!(!first_project.join("profile").exists());
}

#[cfg(unix)]
#[test]
fn credential_binding_rejects_linked_and_non_private_files() {
    use std::os::unix::fs::{PermissionsExt as _, symlink};

    let root = tempfile::tempdir().unwrap();
    let profile = root.path().join("profile");
    let project = root.path().join("project");
    let escape = root.path().join("elsewhere");
    std::fs::create_dir(&project).unwrap();
    std::fs::create_dir(&escape).unwrap();
    let (_host, owner) = create_room(&profile);
    let binding = RoomBinding {
        credentials: owner.credentials().clone(),
        host: true,
    };
    let access = profile.join("room-access");
    symlink(&escape, &access).unwrap();
    assert_eq!(binding.save(&profile, &project), Err(RoomError::Storage));
    assert_eq!(std::fs::read_dir(&escape).unwrap().count(), 0);
    std::fs::remove_file(&access).unwrap();
    binding.save(&profile, &project).unwrap();
    let path = std::fs::read_dir(&access)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|ext| ext == "json"))
        .unwrap();
    assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!(
        access.metadata().unwrap().permissions().mode() & 0o777,
        0o700
    );
    let external = escape.join("copied.json");
    std::fs::rename(&path, &external).unwrap();
    symlink(&external, &path).unwrap();
    assert!(matches!(
        RoomBinding::load(&profile, &project),
        Err(RoomError::Storage)
    ));
    assert_eq!(
        RoomBinding::forget(&profile, &project),
        Err(RoomError::Storage)
    );
    assert!(external.exists());
}
