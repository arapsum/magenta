use super::*;
use gpui_kit::PathPromptOptions;
use magenta_application::task_queue::TaskQueue;
use magenta_core::task_queue::ItemVersion;

pub(super) struct Launcher {
    pub folder: Option<PathBuf>,
    pub draft: Entity<TextareaState>,
    pub profiles: Vec<(Profile, Option<PathBuf>)>,
    pub review: Option<Launch>,
    pub resume: Option<Bookmark>,
    pub error: Option<String>,
    pub custom: Option<Custom>,
    pub terminal: bool,
    pub build: Option<(TaskQueue, ItemVersion)>,
    pub verifying: Option<Task<()>>,
}

pub(super) struct Custom {
    pub name: Entity<InputState>,
    pub program: Entity<InputState>,
    pub args: Entity<TextareaState>,
    pub terminal: bool,
}

impl Launcher {
    pub fn new(
        folder: Option<PathBuf>,
        draft: String,
        library: &Library,
        window: &mut Window,
        cx: &mut Context<'_, MainView>,
    ) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .placeholder("Optional first message…")
        });
        input.update(cx, |v, cx| v.set_value(draft, window, cx));
        let mut launcher = Self {
            folder,
            draft: input,
            profiles: vec![],
            review: None,
            resume: None,
            error: None,
            custom: None,
            terminal: library
                .preferred()
                .is_some_and(|p| p.transport == Transport::Terminal),
            build: None,
            verifying: None,
        };
        launcher.discover(library);
        launcher
    }

    pub fn discover(&mut self, library: &Library) {
        self.profiles = library
            .profiles()
            .iter()
            .cloned()
            .chain(magenta_agents::builtins())
            .map(|p| {
                let path = p.locate();
                (p, path)
            })
            .collect();
        self.profiles
            .sort_by_key(|(p, path)| (path.is_none(), library.preferred() != Some(p)));
    }

    pub fn reset(&mut self) {
        self.verifying = None;
        self.error = None;
        self.resume = None;
        self.review = None;
        self.custom = None;
    }

    pub fn prepare(&mut self, profile: &Profile, bookmark: Option<Bookmark>) {
        self.reset();
        if let Some(saved) = &bookmark {
            self.folder = Some(saved.folder.clone());
        }
        let Some(folder) = &self.folder else {
            self.error = Some("Choose a project folder first.".into());
            return;
        };
        match profile.prepare(folder) {
            Ok(launch)
                if bookmark.as_ref().is_some_and(|b| {
                    b.executable != launch.executable() || b.folder != launch.folder()
                }) =>
            {
                self.error =
                    Some("The saved executable or checkout moved. Start a new session.".into());
            }
            Ok(launch) => {
                self.review = Some(launch);
                self.resume = bookmark;
            }
            Err(error) => self.error = Some(error.to_string()),
        }
    }
}

impl MainView {
    pub(super) fn choose_agent_folder(&self, window: &Window, cx: &Context<'_, Self>) {
        let Some(launcher) = &self.coding_agents.launcher else {
            return;
        };
        let target = launcher.draft.clone();
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose working folder".into()),
        });
        cx.spawn_in(window, async move |view, window| {
            let result = picker.await;
            _ = view.update_in(window, |main, _, cx| {
                if let Some(form) = &mut main.coding_agents.launcher
                    && form.draft == target
                {
                    match result {
                        Ok(Ok(Some(paths))) => {
                            form.reset();
                            form.folder = paths.into_iter().next();
                        }
                        Ok(Ok(None)) => (),
                        _ => form.error = Some("Couldn’t open the folder picker.".into()),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn custom_agent(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(launcher) = &mut self.coding_agents.launcher {
            launcher.reset();
            let name = cx.new(|cx| InputState::new(window, cx).placeholder("Profile name"));
            name.focus_handle(cx).focus(window, cx);
            launcher.custom = Some(Custom {
                name,
                program: cx
                    .new(|cx| InputState::new(window, cx).placeholder("Absolute executable path")),
                args: cx.new(|cx| {
                    TextareaState::new(window, cx)
                        .rows(3)
                        .placeholder("One argument per line")
                }),
                terminal: launcher.terminal,
            });
            cx.notify();
        }
    }

    pub(super) fn save_custom_agent(&mut self, cx: &mut Context<'_, Self>) {
        let desk = &mut self.coding_agents;
        let Some(form) = &mut desk.launcher else {
            return;
        };
        let Some(fields) = &form.custom else {
            return;
        };
        let profile = Profile {
            name: fields.name.read(cx).value().trim().to_owned(),
            program: fields.program.read(cx).value().trim().into(),
            arguments: fields
                .args
                .read(cx)
                .value()
                .lines()
                .map(str::to_owned)
                .collect(),
            transport: if fields.terminal {
                Transport::Terminal
            } else {
                Transport::Acp
            },
        };
        let previous = desk.library.clone();
        if !profile.program.is_absolute() || profile.locate().is_none() {
            form.error = Some("Enter the full path of an installed executable.".into());
        } else if desk.library.save_profile(profile).is_err() {
            form.error = Some(
                "Check the profile name and arguments. You can save up to 24 profiles.".into(),
            );
        } else {
            form.reset();
            form.discover(&desk.library);
            desk.save(previous, cx);
        }
        cx.notify();
    }

    pub(in crate::app) fn setup_build_agent(
        &mut self,
        workflow: TaskQueue,
        version: ItemVersion,
        folder: PathBuf,
        draft: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.start_agent_setup(Some(folder), draft, window, cx);
        if let Some(form) = &mut self.coding_agents.launcher {
            form.build = Some((workflow, version));
        }
    }

    pub(super) fn confirm_agent(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.coding_agents.interrupted.is_some() {
            return;
        }
        let Some(form) = &mut self.coding_agents.launcher else {
            return;
        };
        if form.verifying.is_some() {
            return;
        }
        let Some((workflow, version)) = form.build.clone() else {
            self.launch_agent(window, cx);
            return;
        };
        let Some(review) = form.review.clone() else {
            return;
        };
        let target = form.draft.clone();
        form.verifying = Some(cx.spawn_in(window, async move |view, window| {
            let result = workflow.check_build_checkout(version).await;
            _ = view.update_in(window, |main, window, cx| {
                let Some(form) = &mut main.coding_agents.launcher else {
                    return;
                };
                if form.draft != target || form.review.as_ref() != Some(&review) {
                    return;
                }
                form.verifying = None;
                if result.is_ok_and(|path| path == review.folder()) {
                    main.launch_agent(window, cx);
                } else {
                    let message = "Claim or checkout changed. Reopen the build queue item.";
                    form.error = Some(message.into());
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn launch_agent(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let desk = &mut self.coding_agents;
        if !desk.visible() || desk.active.is_some() {
            return;
        }
        let Some(form) = &mut desk.launcher else {
            return;
        };
        let Some(launch) = form.review.clone() else {
            return;
        };
        if desk.sessions.len() >= 8 {
            form.error =
                Some("Close a session before opening another. You can keep eight open.".into());
            cx.notify();
            return;
        }
        let resume = form.resume.as_ref().map(|b| b.session.clone());
        if let Some(id) = desk
            .sessions
            .iter()
            .find(|s| s.bookmark.is_some() && s.bookmark == form.resume && s.state != State::Exited)
            .map(|s| s.id)
        {
            self.visit_agent(id, window, cx);
            return;
        }
        let draft = form.draft.read(cx).value().to_string();
        desk.next += 1;
        let id = desk.next;
        let session = Session::start(id, launch, resume, draft, window, cx);
        desk.sessions.push(session);
        desk.launcher = None;
        self.visit_agent(id, window, cx);
    }
}
