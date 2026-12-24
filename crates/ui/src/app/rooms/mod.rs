//! Project rooms use their own window. Only explicit operations move data
//! between a local project and the authenticated shared workspace.
mod agent;
mod connect;
mod diffs;
mod follow;
mod messages;
mod render;
mod reviews;
mod tasks;

use std::path::PathBuf;

use super::*;
use gpui_kit::{App, ClipboardItem, Global, assets::IconName as Glyph, component::Root};
use magenta_application::rooms::{
    RoomAction, RoomBinding, RoomClient, RoomError, RoomHost, RoomMember, RoomRole, RoomSnapshot,
};
use magenta_core::{
    handoff::Packet,
    project_tasks::{Change, TaskBoard, TaskStore},
};
use render::{button, heading, hint, role_label, section};

struct RoomWindows {
    profile: PathBuf,
    handles: HashMap<PathBuf, WindowHandle<Root>>,
}

impl Global for RoomWindows {}

#[cfg(test)]
pub(super) fn window_for(project: &std::path::Path, cx: &App) -> WindowHandle<Root> {
    cx.global::<RoomWindows>().handles[project]
}

/// Set the private app data directory once during desktop startup.
pub fn set_project_room_profile(profile: PathBuf, cx: &mut App) {
    cx.set_global(RoomWindows {
        profile,
        handles: HashMap::new(),
    });
}

impl MainView {
    pub(super) fn launch_room(
        &self,
        project: PathBuf,
        cx: &mut Context<'_, Self>,
    ) -> Result<(), &'static str> {
        let registry = cx
            .try_global::<RoomWindows>()
            .ok_or("The private room directory is unavailable.")?;
        let profile = registry.profile.clone();
        if let Some(handle) = registry.handles.get(&project).copied()
            && handle
                .update(cx, |_, window, _| window.activate_window())
                .is_ok()
        {
            return Ok(());
        }
        let local = Local {
            main: cx.weak_entity(),
            project: project.clone(),
            profile,
            tasks: self.task_store.clone(),
        };
        let mut options = gpui_kit::component::TitleBar::window_options();
        let bounds = gpui_kit::Bounds::centered(None, gpui_kit::size(px(982.), px(710.)), cx);
        options.window_bounds = Some(gpui_kit::WindowBounds::Windowed(bounds));
        options.window_min_size = Some(gpui_kit::size(px(660.), px(480.)));
        if let Some(titlebar) = &mut options.titlebar {
            titlebar.title = Some("Magenta · Project room".into());
        }
        let handle = cx
            .open_window(options, move |window, cx| {
                let view = cx.new(|cx| RoomWindow::new(local, window, cx));
                cx.new(|cx| Root::new(view, window, cx))
            })
            .map_err(|_| "Couldn’t open the project room window.")?;
        cx.global_mut::<RoomWindows>()
            .handles
            .insert(project, handle);
        Ok(())
    }
}

#[derive(Clone)]
struct Local {
    main: gpui_kit::WeakEntity<MainView>,
    profile: PathBuf,
    project: PathBuf,
    tasks: Arc<dyn TaskStore>,
}

struct RoomWindow {
    local: Local,
    name: Entity<InputState>,
    title: Entity<InputState>,
    port: Entity<InputState>,
    binding: Option<RoomBinding>,
    live: Option<Live>,
    job: Option<Task<()>>,
    sync: Option<Task<()>>,
    notice: Option<String>,
    error: Option<String>,
    confirm_forget: bool,
}

struct Live {
    host: Option<RoomHost>,
    client: RoomClient,
    snapshot: RoomSnapshot,
    page: Page,
    selected: Option<String>,
    preview: Option<tasks::Selection>,
    revoke: Option<String>,
    compose: Option<messages::Compose>,
    review: diffs::Review,
    activity: follow::Activity,
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Page {
    Tasks,
    Messages,
    Review,
    People,
}

impl Live {
    fn new(host: Option<RoomHost>, client: RoomClient, snapshot: RoomSnapshot) -> Self {
        let selected = snapshot.task_events.last().map(|e| e.task_id.clone());
        Self {
            host,
            client,
            snapshot,
            page: Page::Tasks,
            selected,
            preview: None,
            revoke: None,
            compose: None,
            review: diffs::Review::default(),
            activity: follow::Activity::default(),
        }
    }

    fn select(&mut self, id: Option<String>, page: Page) {
        self.review = diffs::Review::default();
        self.page = page;
        self.selected = id;
        self.preview = None;
        self.revoke = None;
    }

    fn refresh(&mut self, snapshot: RoomSnapshot) {
        if self.selected.is_none() {
            self.selected = snapshot.task_events.last().map(|e| e.task_id.clone());
        }
        self.snapshot = snapshot;
        self.validate_follow();
    }
}

impl RoomWindow {
    fn new(local: Local, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let mut this = Self {
            local,
            name: cx.new(|cx| InputState::new(window, cx).placeholder("Display name")),
            title: cx.new(|cx| InputState::new(window, cx).placeholder("Shared project name")),
            port: cx.new(|cx| InputState::new(window, cx).placeholder("Local port, if forwarded")),
            binding: None,
            live: None,
            job: None,
            sync: None,
            notice: None,
            error: None,
            confirm_forget: false,
        };
        cx.on_release(|room, cx| {
            if let Some(live) = room.live.take() {
                live.retire(cx);
            }
        })
        .detach();
        this.lookup(cx);
        this
    }

    // Serialize explicit operations per window. Polling is independent but
    // a late poll must never replace a newer state or revive a closed room.
    fn work<T: Send + 'static>(
        &mut self,
        cx: &mut Context<'_, Self>,
        job: impl Future<Output = Result<T, RoomError>> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<'_, Self>) + 'static,
    ) {
        if self.job.is_some() {
            return;
        }
        self.error = None;
        self.notice = None;
        self.sync = None;
        let background = cx.background_executor().spawn(job);
        self.job = Some(cx.spawn(async move |view, cx| {
            let result = background.await;
            _ = view.update(cx, |room, cx| {
                room.job = None;
                match result {
                    Ok(value) => done(room, value, cx),
                    Err(error) => {
                        if matches!(error, RoomError::Authentication | RoomError::Unavailable) {
                            room.disconnect(cx);
                        }
                        room.error = Some(error.to_string());
                    }
                }
                room.sync_later(cx);
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn sync_later(&mut self, cx: &Context<'_, Self>) {
        let Some(live) = &self.live else { return };
        let client = live.client.clone();
        let executor = cx.background_executor().clone();
        self.sync = Some(cx.spawn(async move |view, cx| {
            loop {
                executor.timer(Duration::from_secs(2)).await;
                let Ok(Some(actions)) =
                    view.read_with(cx, |room, _| room.live.as_ref().map(Live::announcements))
                else {
                    break;
                };
                let poll = client.clone();
                let result = executor
                    .spawn(async move { follow::sync(&poll, actions) })
                    .await;
                let running = view.update(cx, |room, cx| {
                    let Some(live) = &mut room.live else {
                        return false;
                    };
                    match result {
                        Ok(snapshot) if snapshot == live.snapshot => {}
                        Ok(snapshot) => {
                            live.refresh(snapshot);
                            cx.notify();
                        }
                        Err(error) => {
                            room.disconnect(cx);
                            room.error = Some(error.to_string());
                            cx.notify();
                            return false;
                        }
                    }
                    true
                });
                if !matches!(running, Ok(true)) {
                    break;
                }
            }
        }));
    }

    fn disconnect(&mut self, cx: &mut Context<'_, Self>) {
        self.sync = None;
        self.job = None;
        if let Some(live) = self.live.take() {
            live.retire(cx);
        }
        self.notice = None;
        self.error = None;
        self.confirm_forget = false;
        cx.notify();
    }

    fn publish(
        &mut self,
        action: RoomAction,
        cx: &mut Context<'_, Self>,
        done: impl FnOnce(&mut Live) + 'static,
    ) {
        let Some(live) = &self.live else { return };
        let client = live.client.clone();
        self.work(
            cx,
            async move {
                let key = RoomClient::new_request_id()?;
                // A dropped acknowledgement is safe to retry with the very same ID.
                if let Err(error) = client.submit(&key, action.clone()) {
                    if error != RoomError::Unavailable {
                        return Err(error);
                    }
                    client.submit(&key, action)?;
                }
                client.poll()
            },
            move |room, snapshot, _| {
                if let Some(live) = &mut room.live {
                    live.refresh(snapshot);
                    done(live);
                    room.notice = Some("Saved in the project room.".into());
                }
            },
        );
    }
}
