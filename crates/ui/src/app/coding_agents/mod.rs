//! Explicitly launched CLI sessions live at window scope, independently of
//! account state, chat tabs and the built-in `AgentFS` command boundary.
mod changes;
#[cfg(all(test, unix))]
#[path = "../../../test/app/agent_fixture.rs"]
mod fixture;
mod launcher;
mod render;
mod session;
mod terminal;
mod transcript;
mod workspace;

use gpui_kit::{App, Global, Pixels, ScrollHandle, Size, component::input::TextareaState};
use magenta_agents::{
    Answer, Bookmark, Choice, Control, Decision, Event, Input as Command, Launch, Library, Profile,
    Transport,
};
use std::path::{Path, PathBuf};

use super::*;
use crate::components::{MessageMarkdown, tabbable_button};
use launcher::Launcher;
use session::{Session, State};

struct Location(PathBuf);
impl Global for Location {}

/// Use the same private desktop profile as the other local project tools.
pub fn set_coding_agent_profile(directory: &Path, cx: &mut App) {
    cx.set_global(Location(directory.join("coding-agents-v1.json")));
}

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct FoldAgents;
#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct SendToAgent;
#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct SwitchAgentView;

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    let scope = Some("CodingAgents || (CodingAgents > Input)");
    cx.bind_keys([
        KeyBinding::new("escape", FoldAgents, scope),
        KeyBinding::new(
            "pageup",
            gpui_kit::component::input::MovePageUp,
            Some("AgentDecision"),
        ),
        KeyBinding::new(
            "pagedown",
            gpui_kit::component::input::MovePageDown,
            Some("AgentDecision"),
        ),
        KeyBinding::new(
            "alt-g",
            SwitchAgentView,
            Some("TerminalSession || (TerminalSession > Input)"),
        ),
        KeyBinding::new(
            if cfg!(target_os = "macos") {
                "cmd-enter"
            } else {
                "ctrl-enter"
            },
            SendToAgent,
            scope,
        ),
    ]);
}

#[derive(Default)]
pub(super) struct Desk {
    panel: Option<Panel>,
    launcher: Option<Launcher>,
    interrupted: Option<Box<Launcher>>,
    active: Option<u64>,
    next: u64,
    sessions: Vec<Session>,
    library: Library,
    loaded: bool,
    saving: Option<Task<()>>,
    closing: Option<Task<()>>,
    storage_error: bool,
}

struct Panel {
    focus: FocusHandle,
    previous: Option<FocusHandle>,
}

pub(super) struct Row<'a> {
    pub id: u64,
    pub name: &'a str,
    pub folder: &'a Path,
    pub disambiguator: Option<u64>,
    pub attention: bool,
    pub busy: bool,
    pub status: &'static str,
    pub unread: bool,
}

impl Row<'_> {
    pub fn suffix(&self) -> String {
        if let Some(id) = self.disambiguator {
            format!(" #{id}")
        } else {
            String::new()
        }
    }
}

impl Desk {
    pub const fn closing(&self) -> bool {
        self.closing.is_some()
    }

    pub fn shutdown(&mut self) -> impl std::future::Future<Output = ()> + use<> {
        self.launcher = None;
        self.panel = None;
        let closing = self.closing.take();
        let waits = self
            .sessions
            .drain(..)
            .map(|s| s.control.shutdown())
            .collect::<Vec<_>>();
        let save = self.saving.take();
        async move {
            if let Some(job) = closing {
                job.await;
            }
            for wait in waits {
                wait.await;
            }
            if let Some(job) = save {
                job.await;
            }
        }
    }

    pub const fn visible(&self) -> bool {
        self.panel.is_some()
    }
    fn session(&self) -> Option<&Session> {
        let id = self.active?;
        self.sessions.iter().find(|s| s.id == id)
    }
    fn current(&mut self) -> Option<&mut Session> {
        let id = self.active?;
        self.sessions.iter_mut().find(|s| s.id == id)
    }

    pub fn rows(&self) -> impl Iterator<Item = Row<'_>> {
        self.sessions.iter().map(|s| Row {
            id: s.id,
            name: &s.launch.profile().name,
            folder: s.launch.folder(),
            disambiguator: self
                .sessions
                .iter()
                .any(|other| {
                    other.id != s.id
                        && other.launch.folder().file_name() == s.launch.folder().file_name()
                })
                .then_some(s.id),
            attention: !s.pending.is_empty(),
            busy: s.state.busy(),
            status: s.status(),
            unread: s.unread,
        })
    }

    // Leaving an unconfirmed replacement keeps the original input entity,
    // its folder, review and any unsaved custom profile fields.
    fn keep_launcher(&mut self) {
        if let Some(original) = self.interrupted.take() {
            self.launcher = Some(*original);
        }
    }

    pub fn using_folder(&self, folder: &Path) -> bool {
        self.sessions
            .iter()
            .any(|s| s.launch.folder() == folder && s.state != State::Exited)
            || self.launcher.as_ref().is_some_and(|form| {
                form.verifying.is_some() && form.folder.as_deref() == Some(folder)
            })
    }

    pub fn attention(&self) -> Option<u64> {
        self.rows().find(|row| row.attention).map(|row| row.id)
    }

    fn load(&mut self, cx: &App) {
        if !self.loaded {
            self.loaded = true;
            if let Some(location) = cx.try_global::<Location>() {
                match Library::read(&location.0) {
                    Ok(data) => self.library = data,
                    Err(_) => self.storage_error = true,
                }
            }
        }
    }

    fn save(&mut self, previous: Library, cx: &Context<'_, MainView>) {
        let Some(location) = cx.try_global::<Location>() else {
            return;
        };
        if self.storage_error || self.library == previous {
            return;
        }
        let path = location.0.clone();
        let library = self.library.clone();
        let last_write = self.saving.take();
        self.saving = Some(cx.spawn(async move |view, cx| {
            if let Some(job) = last_write {
                job.await;
            }
            let result = cx
                .background_executor()
                .spawn(async move { library.write(&path, &previous) })
                .await;
            if result.is_err() {
                _ = view.update(cx, |main, cx| {
                    main.coding_agents.storage_error = true;
                    cx.notify();
                });
            }
        }));
    }
}

impl MainView {
    /// The last window can disappear before app-quit observers run. Keep
    /// its owner alive until child processes and queued library writes finish.
    pub(super) fn close_agent_sessions(&mut self, window: &Window, cx: &Context<'_, Self>) {
        let desk = &mut self.coding_agents;
        if desk.closing() {
            return;
        }
        desk.launcher = None;
        desk.interrupted = None;
        desk.panel = None;
        if desk.sessions.is_empty() && desk.saving.is_none() {
            return;
        }
        let finished = desk.shutdown();
        desk.closing = Some(cx.spawn_in(window, async move |main, window| {
            finished.await;
            _ = main.update_in(window, |main, window, cx| {
                main.coding_agents.closing = None;
                main.close_if_run_work_done(window);
                cx.notify();
            });
        }));
    }

    pub(super) fn open_coding_agents(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_open_dialog(cx) {
            return;
        }
        if self.resume_agent_setup(window, cx) {
            return;
        }
        let folder = self.finder_project(cx).map(|(_, folder)| folder);
        self.start_agent_setup(folder, String::new(), window, cx);
    }

    fn resume_agent_setup(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        if self.coding_agents.launcher.is_none()
            || (!self.coding_agents.visible() && !self.show_agents(window, cx))
        {
            return false;
        }
        self.reveal_agent(window, cx);
        let desk = &mut self.coding_agents;
        desk.keep_launcher();
        desk.active = None;
        if let Some(form) = &mut desk.launcher
            && form.review.is_none()
            && form.custom.is_none()
        {
            form.discover(&desk.library);
        }
        if let Some(panel) = &desk.panel {
            panel.focus.focus(window, cx);
        }
        cx.notify();
        true
    }

    pub(super) fn start_agent_setup(
        &mut self,
        folder: Option<PathBuf>,
        draft: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.coding_agents.visible() && !self.show_agents(window, cx) {
            return;
        }
        self.reveal_agent(window, cx);
        let desk = &mut self.coding_agents;
        desk.active = None;
        desk.keep_launcher();
        if let Some(mut old) = desk.launcher.take()
            && (old.review.is_some()
                || old.custom.is_some()
                || old.build.is_some()
                || !old.draft.read(cx).value().is_empty())
        {
            old.verifying = None;
            desk.interrupted = Some(Box::new(old));
        }
        desk.launcher = Some(Launcher::new(folder, draft, &desk.library, window, cx));
        if let Some(panel) = &desk.panel {
            panel.focus.focus(window, cx);
        }
        cx.notify();
    }

    fn show_agents(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> bool {
        if !self.can_open_dialog(cx) {
            return false;
        }
        self.close_thread_find(false, window, cx);
        self.coding_agents.load(cx);
        self.coding_agents.panel = Some(Panel {
            focus: cx.focus_handle(),
            previous: window.focused(cx),
        });
        self.update_composer_availability(cx);
        true
    }

    pub(super) fn visit_agent(&mut self, id: u64, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.coding_agents.sessions.iter().any(|s| s.id == id) {
            return;
        }
        if !self.coding_agents.visible() && !self.show_agents(window, cx) {
            return;
        }
        self.coding_agents.keep_launcher();
        if let Some(launcher) = &mut self.coding_agents.launcher {
            launcher.verifying = None;
        }
        self.reveal_agent(window, cx);
        self.coding_agents.active = Some(id);
        if let Some(session) = self.coding_agents.current() {
            session.unread = false;
            session.focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn fold_agents(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(panel) = self.coding_agents.panel.take() {
            self.coding_agents.keep_launcher();
            if let Some(launcher) = &mut self.coding_agents.launcher {
                launcher.verifying = None;
            }
            self.update_composer_availability(cx);
            panel
                .previous
                .unwrap_or_else(|| self.focus_handle.clone())
                .focus(window, cx);
            cx.notify();
        }
    }

    fn remove_agent(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let desk = &mut self.coding_agents;
        desk.sessions.retain(|s| Some(s.id) != desk.active);
        if let Some(id) = desk.sessions.last().map(|s| s.id) {
            self.visit_agent(id, window, cx);
        } else {
            desk.active = None;
            self.fold_agents(window, cx);
        }
    }
}
