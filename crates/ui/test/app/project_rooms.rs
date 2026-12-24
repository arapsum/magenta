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
    _main: Entity<MainView>,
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
                main.launch_room(project.clone(), cx).unwrap()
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
            _main: main,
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

    fn share(&self, cx: &mut TestAppContext) {
        self.ports
            .update(&self.project, Change::Create("Plan the migration".into()))
            .unwrap();
        let mut visual = VisualTestContext::from_window(self.room.into(), cx);
        click(&mut visual, "room-local");
        click(&mut visual, "room-choose-1");
        assert!(self.client().poll().unwrap().task_events.is_empty());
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
