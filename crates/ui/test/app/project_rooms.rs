use super::*;
use crate::app::rooms::{set_project_room_profile, window_for};
use magenta_application::rooms::{RoomBinding, RoomClient};
use std::path::PathBuf;

struct Fixture {
    _dir: tempfile::TempDir,
    profile: PathBuf,
    project: PathBuf,
    ports: Arc<TestPorts>,
    room: WindowHandle<Root>,
    main: Entity<MainView>,
}

impl Fixture {
    fn host(cx: &mut TestAppContext) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let profile = temp.path().join("app");
        let project = temp.path().join("private-checkout");
        std::fs::create_dir(&project).unwrap();
        let ports = connected();
        let (_, main) = setup_files(cx, &ports);
        cx.update(|cx| {
            set_project_room_profile(profile.clone(), cx);
            main.update(cx, |main, cx| {
                main.launch_room(project.clone(), cx).unwrap();
            });
        });
        cx.run_until_parked();
        let room = cx.update(|cx| window_for(&project, cx));
        let mut visual = VisualTestContext::from_window(room.into(), cx);
        click(&mut visual, "room-name");
        visual.simulate_input("Taylor");
        click(&mut visual, "room-title");
        visual.simulate_input("Shared project");
        click(&mut visual, "room-host");
        assert!(visual.debug_bounds("room-people").is_some());
        Self {
            _dir: temp,
            profile,
            project,
            ports,
            room,
            main,
        }
    }

    fn client(&self) -> RoomClient {
        RoomClient::from_credentials(
            RoomBinding::load(&self.profile, &self.project)
                .unwrap()
                .unwrap()
                .credentials,
        )
    }

    fn join_reviewer(&self, cx: &TestAppContext) -> (WindowHandle<Root>, RoomClient) {
        let mut visual = VisualTestContext::from_window(self.room.into(), cx);
        click(&mut visual, "room-people");
        click(&mut visual, "room-invite-reviewer");
        let project = self.project.with_file_name("teammate");
        std::fs::create_dir(&project).unwrap();
        cx.update(|cx| {
            self.main.update(cx, |main, cx| {
                main.launch_room(project.clone(), cx).unwrap();
            });
        });
        cx.run_until_parked();
        let handle = cx.update(|cx| window_for(&project, cx));
        let mut guest = VisualTestContext::from_window(handle.into(), cx);
        click(&mut guest, "room-name");
        guest.simulate_input("Robin");
        click(&mut guest, "room-join");
        assert!(guest.debug_bounds("room-local").is_none());
        click(&mut guest, "room-import");
        assert_eq!(
            TaskStore::load(self.ports.as_ref(), &project)
                .unwrap()
                .tasks()
                .len(),
            0
        );
        click(&mut guest, "room-preview-confirm");
        assert_eq!(
            TaskStore::load(self.ports.as_ref(), &project)
                .unwrap()
                .tasks()
                .len(),
            1
        );
        let member = RoomBinding::load(&self.profile, &project)
            .unwrap()
            .unwrap()
            .credentials;
        (handle, RoomClient::from_credentials(member))
    }

    fn share(&self, cx: &TestAppContext) {
        self.ports
            .update(&self.project, Change::Create("Plan the migration".into()))
            .unwrap();
        let mut visual = VisualTestContext::from_window(self.room.into(), cx);
        click(&mut visual, "room-local");
        click(&mut visual, "room-choose-1");
        assert_eq!(self.client().poll().unwrap().task_events, []);
        click(&mut visual, "room-preview-confirm");
        assert!(visual.debug_bounds("room-import").is_some());
    }
}

#[gpui_kit::test]
fn project_rooms_share_after_preview_and_reopen_with_private_access(cx: &mut TestAppContext) {
    let fixture = Fixture::host(cx);
    fixture.share(cx);
    let client = fixture.client();
    let snapshot = client.poll().unwrap();
    assert_eq!(snapshot.task_events.len(), 1);
    assert_eq!(snapshot.project, "Shared project");
    assert!(!snapshot.task_events[0].packet.contains("private-checkout"));
    let mut visual = VisualTestContext::from_window(fixture.room.into(), cx);
    click(&mut visual, "room-people");
    click(&mut visual, "room-invite-viewer");
    click(&mut visual, "room-leave");
    assert!(visual.debug_bounds("room-resume").is_some());
    assert!(client.poll().is_err());
    click(&mut visual, "room-resume");
    assert!(visual.debug_bounds("room-import").is_some());
    assert_eq!(client.poll().unwrap(), snapshot);
    click(&mut visual, "room-leave");
    assert_eq!(fixture.ports.requests.load(Ordering::SeqCst), 0);
}

#[gpui_kit::test]
fn project_rooms_agent_replies_require_prompt_and_post_confirmation(cx: &mut TestAppContext) {
    use magenta_application::rooms::{AgentRole, Participant, PresenceTarget, RoomAction};
    let fixture = Fixture::host(cx);
    fixture.share(cx);
    let owner = fixture.client();
    let snapshot = owner.poll().unwrap();
    fixture
        .ports
        .streams
        .lock()
        .push_back(response("Check rollback first."));
    let request = RoomAction::SendMessage {
        task_id: snapshot.task_events[0].task_id.clone(),
        recipient: Participant {
            member_id: snapshot.member.id.clone(),
            agent: Some(AgentRole::Reviewer),
        },
        agent: Some(AgentRole::Planner),
        reply_to: None,
        text: "@reviewer check the rollout".into(),
    };
    assert_eq!(owner.send(request).unwrap(), 2);
    heartbeat(cx);
    let mut visual = VisualTestContext::from_window(fixture.room.into(), cx);
    click(&mut visual, "room-people");
    click(&mut visual, "room-share-activity");
    click(&mut visual, "room-messages");
    click(&mut visual, "room-reply-2");
    assert!(visual.debug_bounds("room-send").is_none());
    click(&mut visual, "room-as-reviewer");
    assert_eq!(fixture.ports.requests.load(Ordering::SeqCst), 0);
    click(&mut visual, "room-run-agent");
    assert_eq!(fixture.ports.requests.load(Ordering::SeqCst), 1);
    heartbeat(cx);
    let pending = owner.poll().unwrap();
    assert_eq!(pending.messages.len(), 1);
    assert_eq!(pending.presence.len(), 1);
    assert_eq!(
        pending.presence[0].participant,
        pending.messages[0].recipient
    );
    assert_eq!(
        pending.presence[0].target,
        PresenceTarget::AgentStep {
            task_id: pending.task_events[0].task_id.clone(),
            step: "Waiting for owner review".into(),
        }
    );
    click(&mut visual, "room-post-agent");
    heartbeat(cx);
    let posted = owner.poll().unwrap();
    assert_eq!(posted.presence, []);
    let messages = posted.messages;
    assert_eq!(messages.len(), 2);
    assert_eq!(messages[1].author, messages[0].recipient);
    assert_eq!(messages[1].recipient, messages[0].author);
    assert_eq!(messages[1].thread_id, 2);
    assert_eq!(messages[1].text, "Check rollback first.");
    click(&mut visual, "room-leave");
}

#[gpui_kit::test]
fn project_rooms_review_a_selected_git_diff_and_reopen_its_thread(cx: &mut TestAppContext) {
    let fixture = Fixture::host(cx);
    fixture.share(cx);
    let owner = fixture.client();
    fixture
        .ports
        .checkout_changes
        .lock()
        .push(RepositoryChange {
            path: "src/api.rs".into(),
            original_path: None,
            staged: None,
            unstaged: Some(RepositoryChangeKind::Modified),
        });
    *fixture.ports.checkout_patch.lock() = "@@ -1 +1 @@\n-before\n+after".into();
    let mut visual = VisualTestContext::from_window(fixture.room.into(), cx);
    click(&mut visual, "room-review");
    click(&mut visual, "room-share-diff");
    click(&mut visual, "room-unstaged-0");
    assert_eq!(owner.poll().unwrap().diffs, []);
    click(&mut visual, "room-publish-diff");
    click(&mut visual, "room-line-3");
    click(&mut visual, "room-add-finding");
    visual.simulate_input("Missing error handling");
    click(&mut visual, "room-send");
    let snapshot = owner.poll().unwrap();
    assert_eq!(snapshot.findings[0].range.start, 3);
    assert_eq!(snapshot.findings[0].version, snapshot.diffs[0].version);
    click(&mut visual, "room-comment-3");
    visual.simulate_input("Added a test.");
    click(&mut visual, "room-send");
    click(&mut visual, "room-resolve-3");
    assert!(owner.poll().unwrap().findings[0].resolved);
    click(&mut visual, "room-resolve-3");
    let thread = &owner.poll().unwrap().findings[0];
    assert!(!thread.resolved);
    assert_eq!(thread.replies[0].text, "Added a test.");
    click(&mut visual, "room-leave");
}

fn heartbeat(cx: &TestAppContext) {
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn project_rooms_follow_is_opt_in_and_clears_on_edit_or_revocation(cx: &mut TestAppContext) {
    use magenta_application::rooms::{PresenceTarget, RoomAction, SharedDiff};
    let fixture = Fixture::host(cx);
    fixture.share(cx);
    let owner = fixture.client();
    let task_id = owner.poll().unwrap().task_events[0].task_id.clone();
    owner
        .send(RoomAction::PublishDiff {
            diff: SharedDiff {
                task_id,
                path: "src/task.rs".into(),
                version: "first".into(),
                text: format!("+{}\n{}", "abcdefgh".repeat(30), "+test\n".repeat(90)),
            },
            expected_version: None,
        })
        .unwrap();
    let (handle, guest) = fixture.join_reviewer(cx);
    let mut host = VisualTestContext::from_window(fixture.room.into(), cx);
    let mut teammate = VisualTestContext::from_window(handle.into(), cx);
    heartbeat(cx);
    click(&mut host, "room-review");
    click(&mut host, "room-file-0");
    click(&mut host, "room-line-2");
    heartbeat(cx);
    assert_eq!(guest.poll().unwrap().presence, []);
    click(&mut host, "room-people");
    click(&mut host, "room-share-activity");
    click(&mut host, "room-review");
    click(&mut host, "room-file-0");
    click(&mut host, "room-line-2");
    heartbeat(cx);
    heartbeat(cx);
    assert!(
        matches!(&guest.poll().unwrap().presence[0].target,PresenceTarget::Diff{range:Some(lines),..} if lines.start==2)
    );
    click(&mut teammate, "room-people");
    assert!(teammate.debug_bounds("room-invite-reviewer").is_none());
    click(&mut teammate, "room-follow-0");
    click(&mut teammate, "room-review");
    assert!(teammate.debug_bounds("room-following").is_some());
    assert!(teammate.debug_bounds("room-share-diff").is_none());
    click(&mut teammate, "room-file-0");
    click(&mut teammate, "room-follow-line-2");
    assert!(teammate.debug_bounds("room-add-finding").is_none());
    // Reopening clears the host selection. The follower can still read the
    // entire diff, including long lines, without moving the local review.
    click(&mut host, "room-file-0");
    heartbeat(cx);
    heartbeat(cx);
    let first = teammate.debug_bounds("room-follow-line-1").unwrap();
    let point = first.origin + gpui_kit::point(px(18.), px(9.));
    for (x, y) in [(-160., 0.), (0., -2400.)] {
        teammate.simulate_event(gpui_kit::ScrollEvent {
            position: point,
            delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(x), px(y))),
            ..Default::default()
        });
        teammate.run_until_parked();
        if x < 0. {
            assert!(teammate.debug_bounds("room-follow-line-1").unwrap().left() < first.left());
        }
    }
    assert!(teammate.debug_bounds("room-follow-line-91").is_some());
    let local = teammate.debug_bounds("room-line-1").unwrap();
    // The center of this long row is outside the clipped viewport.
    teammate.simulate_click(
        local.origin + gpui_kit::point(px(18.), px(9.)),
        gpui_kit::Modifiers::default(),
    );
    teammate.run_until_parked();
    click(&mut teammate, "room-add-finding");
    assert!(teammate.debug_bounds("room-following").is_none());
    click(&mut teammate, "room-compose-cancel");
    click(&mut teammate, "room-people");
    click(&mut teammate, "room-follow-0");
    owner.revoke(&guest.credentials().member_id).unwrap();
    heartbeat(cx);
    assert!(teammate.debug_bounds("room-following").is_none());
    assert!(teammate.debug_bounds("room-lobby").is_some());
    click(&mut host, "room-leave");
}
