use super::*;

impl Launcher {
    pub(super) fn render(
        &self,
        desk: &Desk,
        compact: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let mut body = v_flex()
            .id("agent-setup")
            .w_full()
            .max_w(px(820.))
            .mx_auto()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .gap(px(12.))
            .p(px(if compact { 12. } else { 18. }));
        if let Some(original) = &desk.interrupted {
            return body
                .child(self.replacement(original, cx))
                .into_any_element();
        }
        if let Some(error) = &self.error {
            body = body.child(
                div()
                    .id("agent-setup-error")
                    .role(Role::Status)
                    .text_color(cx.theme().danger)
                    .child(error.clone()),
            );
        }
        if let Some(fields) = &self.custom {
            return body.child(custom(fields, cx)).into_any_element();
        }
        if let Some(launch) = &self.review {
            return body.child(self.confirm(launch, cx)).into_any_element();
        }
        let folder = self.folder.as_ref().map_or_else(
            || "Choose a project or worktree".to_owned(),
            |path| path.display().to_string(),
        );
        body = body
            .child(
                h_flex()
                    .flex_none()
                    .gap(px(10.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(section("Working folder"))
                            .child(hint(folder, cx)),
                    )
                    .child(button(
                        "agent-folder",
                        if self.build.is_some() {
                            "Build worktree"
                        } else {
                            "Choose…"
                        },
                        false,
                        self.build.is_none(),
                        cx,
                        |main, w, cx| main.choose_agent_folder(w, cx),
                    )),
            )
            .child(
                h_flex()
                    .flex_none()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(tab(false, self.terminal, cx))
                    .child(tab(true, self.terminal, cx))
                    .child(div().flex_1())
                    .child(button(
                        "agent-custom",
                        "Add profile",
                        false,
                        true,
                        cx,
                        MainView::custom_agent,
                    )),
            )
            .child(hint(
                if self.terminal {
                    "Interactive CLI with its own sign-in, commands and permissions."
                } else {
                    "Native messages, tools and approval requests. Only installed agents can start."
                },
                cx,
            ));
        body = body.child(self.profile_list(cx));
        if self.build.is_none() && !self.terminal && !desk.library.recent().is_empty() {
            body = body.child(section("Resume a session"));
            for (i, b) in desk.library.recent().iter().enumerate() {
                body = body.child(recent(i, b, cx));
            }
        }
        body.child(hint(
            "Missing a CLI? Install it separately, then reopen Coding agents or add its full path.",
            cx,
        ))
        .into_any_element()
    }

    fn replacement(&self, original: &Self, cx: &Context<'_, MainView>) -> AnyElement {
        let heading = "Replace your launch draft?";
        let folder = |form: &Self| {
            form.folder.as_deref().map_or_else(
                || "No folder selected".to_owned(),
                |path| path.display().to_string(),
            )
        };
        let current = format!("Current folder · {}", folder(original));
        let next = format!("New folder · {}", folder(self));
        let detail = "Replacing the draft discards unsaved text and launch settings.";
        v_flex()
            .id("agent-replacement")
            .role(Role::Group)
            .aria_label(format!("{heading} {current}. {next}. {detail}"))
            .gap(px(8.))
            .min_w_0()
            .flex_none()
            .child(section(heading))
            .child(hint(current, cx))
            .child(hint(next, cx))
            .child(hint(detail, cx).text_color(cx.theme().warning))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(button(
                        "agent-keep",
                        "Keep draft",
                        true,
                        true,
                        cx,
                        |main, w, cx| {
                            main.resume_agent_setup(w, cx);
                        },
                    ))
                    .child(button(
                        "agent-replace",
                        "Replace draft",
                        false,
                        true,
                        cx,
                        |main, w, cx| {
                            main.coding_agents.interrupted = None;
                            main.resume_agent_setup(w, cx);
                        },
                    )),
            )
            .into_any_element()
    }

    fn profile_list(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let mut list = v_flex()
            .flex_none()
            .min_w_0()
            .border_1()
            .rounded(px(9.))
            .overflow_hidden()
            .border_color(cx.theme().border);
        for (i, (profile, path)) in self
            .profiles
            .iter()
            .enumerate()
            .filter(|(_, (p, _))| (p.transport == Transport::Terminal) == self.terminal)
        {
            list = list.child(profile_row(i, profile, path.as_deref(), cx));
        }
        list.into_any_element()
    }

    fn confirm(&self, launch: &Launch, cx: &Context<'_, MainView>) -> AnyElement {
        let p = launch.profile();
        let terminal = p.transport == Transport::Terminal;
        let resume = self.resume.as_ref();
        let heading = if resume.is_some() { "Resume" } else { "Start" };
        let args = serde_json::to_string(&p.arguments).unwrap_or_default();
        let confirm = if self.verifying.is_some() {
            "Checking…"
        } else if resume.is_some() {
            "Trust and resume"
        } else {
            "Trust and start"
        };
        let warning = "This CLI uses its own account and permissions. It can read local data, run commands and edit files directly outside AgentFS. A worktree does not sandbox it.";
        let copy = "Copy this draft from the terminal footer. Starting won’t type it.";
        v_flex()
            .flex_none()
            .gap(px(12.))
            .min_w_0()
            .child(div().font_semibold().text_size(px(16.)).child(format!(
                "{heading} {} · {}",
                p.name,
                p.transport.label()
            )))
            .child(
                v_flex()
                    .id("agent-launch-summary")
                    .role(Role::Group)
                    .aria_label(format!(
                        "{heading} {} · {}. Executable {}. Arguments {args}. Working folder {}. {}",
                        p.name,
                        p.transport.label(),
                        launch.executable().display(),
                        launch.folder().display(),
                        resume.map_or_else(String::new, |b| format!("Session {}", b.session)),
                    ))
                    .flex_none()
                    .p(px(12.))
                    .gap(px(5.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .rounded(px(9.))
                    .child(section("Executable"))
                    .child(hint(launch.executable().display().to_string(), cx))
                    .when(!p.arguments.is_empty(), |col| {
                        col.child(section("Arguments")).child(hint(args, cx))
                    })
                    .child(section("Working folder"))
                    .child(hint(launch.folder().display().to_string(), cx))
                    .when_some(resume, |col, b| {
                        col.child(section("Session"))
                            .child(hint(b.session.clone(), cx))
                    }),
            )
            .child(
                div()
                    .id("agent-launch-warning")
                    .role(Role::Note)
                    .aria_label(format!(
                        "Only start agents and open folders you trust. {warning}"
                    ))
                    .text_color(cx.theme().warning)
                    .child("Only start agents and open folders you trust."),
            )
            .child(hint(warning, cx))
            .when(!terminal, |col| {
                col.child(section("First message"))
                    .child(
                        Textarea::new(&self.draft)
                            .w_full()
                            .aria_label("Optional first message"),
                    )
                    .child(launch_note(
                        "agent-first-message-note",
                        "You can edit this draft after connecting. Starting won’t send it.",
                        cx,
                    ))
            })
            .when(terminal && !self.draft.read(cx).value().is_empty(), |col| {
                col.child(launch_note("agent-copy-note", copy, cx))
            })
            .child(
                h_flex()
                    .gap(px(7.))
                    .justify_end()
                    .child(back(cx))
                    .child(button(
                        "agent-confirm",
                        confirm,
                        true,
                        self.verifying.is_none(),
                        cx,
                        MainView::confirm_agent,
                    )),
            )
            .into_any_element()
    }
}

fn launch_note(id: &'static str, text: &'static str, cx: &App) -> AnyElement {
    hint(text, cx)
        .id(id)
        .role(Role::Note)
        .aria_label(text)
        .into_any_element()
}

fn tab(terminal: bool, current: bool, cx: &Context<'_, MainView>) -> AnyElement {
    let (id, label) = if terminal {
        ("agent-terminal", "Terminal")
    } else {
        ("agent-native", "Native")
    };
    let tab = Button::new(id)
        .small()
        .ghost()
        .label(label)
        .accessibility_label(label)
        .selected(current == terminal)
        .debug_selector(move || id.into())
        .on_click(cx.listener(move |main, _, _, cx| {
            if let Some(form) = &mut main.coding_agents.launcher {
                form.terminal = terminal;
                form.reset();
                cx.notify();
            }
        }));
    tabbable_button(tab, true).into_any_element()
}

fn profile_row(
    index: usize,
    p: &Profile,
    path: Option<&Path>,
    cx: &Context<'_, MainView>,
) -> AnyElement {
    let profile = p.clone();
    let enabled = path.is_some();
    let name = p.name.clone();
    let caption = format!("{} · {}", p.transport.label(), p.program.display());
    let launch = Button::new(("agent-profile", index))
        .small()
        .ghost()
        .label(if enabled { "Review…" } else { "Missing" })
        .accessibility_label(format!("Review {name} {}", p.transport.label()))
        .disabled(!enabled)
        .on_click(cx.listener(move |main, _, _, cx| {
            if let Some(form) = &mut main.coding_agents.launcher {
                form.prepare(&profile, None);
                cx.notify();
            }
        }));
    h_flex()
        .flex_none()
        .gap(px(8.))
        .px(px(10.))
        .py(px(7.))
        .min_w_0()
        .border_b_1()
        .border_color(cx.theme().border.opacity(0.5))
        .child(Icon::new(Glyph::Bot).small().text_color(if enabled {
            cx.theme().magenta
        } else {
            cx.theme().muted_foreground
        }))
        .child(
            v_flex()
                .min_w_0()
                .flex_1()
                .child(div().font_medium().truncate().child(name.clone()))
                .child(hint(caption, cx).truncate()),
        )
        .child(tabbable_button(launch, enabled))
        .when(p.program.is_absolute(), |row| {
            row.child(tabbable_button(
                Button::new(("agent-remove", index))
                    .small()
                    .ghost()
                    .icon(IconName::Close)
                    .accessibility_label(format!("Remove profile {name}"))
                    .tooltip("Remove profile and its session shortcuts")
                    .on_click(cx.listener(move |main, _, _, cx| {
                        let desk = &mut main.coding_agents;
                        let old = desk.library.clone();
                        desk.library.remove_profile(&name);
                        if let Some(form) = &mut desk.launcher {
                            form.discover(&desk.library);
                        }
                        desk.save(old, cx);
                        cx.notify();
                    })),
                true,
            ))
        })
        .into_any_element()
}

fn recent(i: usize, b: &Bookmark, cx: &Context<'_, MainView>) -> AnyElement {
    let tip = format!(
        "{} · {} · {}",
        b.profile.name,
        b.folder.display(),
        b.session
    );
    let saved = b.clone();
    let forget = b.clone();
    let open = Button::new(("agent-resume", i))
        .small()
        .outline()
        .flex_1()
        .min_w_0()
        .accessibility_label(format!("Resume {tip}"))
        .tooltip(tip.clone())
        .child(div().min_w_0().truncate().child(tip))
        .on_click(cx.listener(move |main, _, _, cx| {
            if let Some(form) = &mut main.coding_agents.launcher {
                form.prepare(&saved.profile, Some(saved.clone()));
                cx.notify();
            }
        }));
    let remove = Button::new(("agent-forget", i))
        .small()
        .ghost()
        .icon(IconName::Close)
        .accessibility_label("Forget session shortcut")
        .tooltip("Forget shortcut · Keep CLI history")
        .on_click(cx.listener(move |main, _, _, cx| {
            let desk = &mut main.coding_agents;
            let old = desk.library.clone();
            desk.library.forget(&forget);
            desk.save(old, cx);
            cx.notify();
        }));
    h_flex()
        .flex_none()
        .min_w_0()
        .gap(px(6.))
        .child(tabbable_button(open, true))
        .child(tabbable_button(remove, true))
        .into_any_element()
}

fn back(cx: &Context<'_, MainView>) -> AnyElement {
    button("agent-back", "Back", false, true, cx, |main, _, cx| {
        if let Some(form) = &mut main.coding_agents.launcher {
            form.reset();
            cx.notify();
        }
    })
}

fn custom(fields: &launcher::Custom, cx: &Context<'_, MainView>) -> AnyElement {
    let warning = "Enter arguments literally without shell quoting. Saved locally in plain text. Keep keys and passwords out of profiles.";
    v_flex()
        .flex_none()
        .gap(px(10.))
        .child(section(if fields.terminal {
            "New terminal profile"
        } else {
            "New ACP profile"
        }))
        .child(hint(
            "Give this installation a unique name. Reusing a custom name replaces its profile.",
            cx,
        ))
        .child(Input::new(&fields.name).aria_label("Profile name"))
        .child(Input::new(&fields.program).aria_label("Executable path"))
        .child(Textarea::new(&fields.args).aria_label("One argument per line"))
        .child(hint(warning, cx))
        .child(
            h_flex()
                .gap(px(6.))
                .justify_end()
                .child(back(cx))
                .child(button(
                    "agent-save",
                    "Save profile",
                    true,
                    true,
                    cx,
                    |main, _, cx| main.save_custom_agent(cx),
                )),
        )
        .into_any_element()
}
