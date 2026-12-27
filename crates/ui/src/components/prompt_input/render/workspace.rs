use super::*;
use crate::components::visual::FloatingSurface as _;
use crate::components::visual::tabbable_button;
use gpui_kit::{Role, StatefulInteractiveElement as _, component::spinner::Spinner};

impl PromptComposer {
    pub(crate) fn code_preview(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let preview = self.preview.clone();
        let style = TextViewStyle {
            paragraph_gap: rems(0.45),
            is_dark: cx.theme().is_dark(),
            ..Default::default()
        };
        let scrollable = self.preview_line_count > 8;

        v_flex()
            .id("prompt-code-preview")
            .flex_none()
            .w_full()
            .gap(px(5.))
            .border_t_1()
            .border_color(cx.theme().border.opacity(0.72))
            .pt(px(7.))
            .child(
                h_flex()
                    .h(px(16.))
                    .items_center()
                    .text_size(px(10.))
                    .text_color(cx.theme().muted_foreground)
                    .child("Code preview"),
            )
            .child(
                div()
                    .w_full()
                    .when(scrollable, |this| this.h(px(192.)))
                    .child(
                        TextView::new(&preview)
                            .selectable(true)
                            .scrollable(scrollable)
                            .style(style)
                            .w_full()
                            .text_size(px(12.))
                            .line_height(px(18.))
                            .code_block_actions(|code_block, _window, app| {
                                let code_id = code_block.span.map_or(0, |span| span.start);
                                let language = code_block.lang().unwrap_or_else(|| "Code".into());
                                h_flex()
                                    .items_center()
                                    .gap(px(5.))
                                    .child(
                                        div()
                                            .text_size(px(10.))
                                            .text_color(app.theme().muted_foreground)
                                            .child(language),
                                    )
                                    .child(
                                        Clipboard::new(("copy-prompt-code", code_id))
                                            .value(code_block.code())
                                            .tooltip("Copy code"),
                                    )
                            }),
                    ),
            )
    }

    fn project_tools(&self, view: Entity<Self>, cx: &Context<'_, Self>) -> AnyElement {
        let files_view = view.clone();
        let changes_view = view;
        let narrow = self.narrow_layout;
        let utility_button = |id: &'static str, icon, label| {
            Button::new(id)
                .debug_selector(move || id.into())
                .ghost()
                .compact()
                .h(px(30.))
                .px(px(8.))
                .rounded(px(8.))
                .border_1()
                .border_color(cx.theme().transparent)
                .bg(cx.theme().transparent)
                .icon(icon)
                .tooltip(label)
                .accessibility_label(label)
                .when(!narrow, |button| button.label(label))
        };

        h_flex()
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .child(
                utility_button(
                    "prompt-open-files",
                    gpui_kit::assets::IconName::Files,
                    "Files",
                )
                .on_click(move |_, _, cx| {
                    files_view.update(cx, |composer, cx| {
                        composer.open_workspace_panel(PromptWorkspacePanel::Files, cx);
                    });
                })
                .map(|button| tabbable_button(button, true)),
            )
            .child(
                utility_button(
                    "prompt-open-changes",
                    gpui_kit::assets::IconName::GitCompare,
                    "Changes",
                )
                .on_click(move |_, _, cx| {
                    changes_view.update(cx, |composer, cx| {
                        composer.open_workspace_panel(PromptWorkspacePanel::Changes, cx);
                    });
                })
                .map(|button| tabbable_button(button, true)),
            )
            .into_any_element()
    }

    pub(super) fn workspace_rail(&self, view: Entity<Self>, cx: &Context<'_, Self>) -> AnyElement {
        let tools = self.project_tools(view.clone(), cx);
        h_flex()
            .w_full()
            .min_w_0()
            .id("project-tool-row")
            .debug_selector(|| "project-tool-row".into())
            .border_t_1()
            .border_color(cx.theme().input.opacity(0.65))
            .pt(px(8.))
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(px(6.))
            .child(
                h_flex()
                    .min_w_0()
                    .max_w_full()
                    .items_center()
                    .rounded(px(7.))
                    .border_1()
                    .border_color(cx.theme().input.opacity(0.7))
                    .pr(px(3.))
                    .bg(visual::surface(visual::SurfaceLevel::Raised, cx))
                    .child(self.workspace_button(view.clone(), cx))
                    .child(
                        Button::new("prompt-detach-project")
                            .ghost()
                            .compact()
                            .size(px(24.))
                            .p_0()
                            .icon(IconName::Close)
                            .text_color(cx.theme().muted_foreground)
                            .debug_selector(|| "prompt-detach-project".into())
                            .accessibility_label("Detach project")
                            .tooltip("Detach project")
                            .disabled(!self.can_change_project())
                            .on_click(move |_, _, cx| {
                                view.update(cx, |composer, cx| composer.detach_project(cx));
                            })
                            .map(|button| tabbable_button(button, self.can_change_project())),
                    ),
            )
            .child(
                h_flex()
                    .min_w_0()
                    .flex_wrap()
                    .gap(px(4.))
                    .items_center()
                    .text_color(cx.theme().secondary_foreground)
                    .child(tools)
                    .when(self.has_instruction_store(), |row| {
                        row.child(self.instruction_button(cx))
                    }),
            )
            .into_any_element()
    }

    pub(super) fn footer(
        &self,
        submit_view: Entity<Self>,
        generating: bool,
        blocker: Option<&'static str>,
        can_add_attachment: bool,
        beside: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let generation_controls =
            self.generation_controls(submit_view.clone(), generating, blocker, beside, cx);

        h_flex()
            .w_full()
            .min_h(px(30.))
            .items_center()
            .justify_between()
            .gap(px(10.))
            .child(self.utility_controls(submit_view, can_add_attachment, cx))
            .child(generation_controls)
            .into_any_element()
    }

    fn utility_controls(
        &self,
        view: Entity<Self>,
        can_add_attachment: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .text_color(cx.theme().secondary_foreground)
            .child(self.add_menu_button(view.clone(), can_add_attachment))
            .when(!self.narrow_layout, |this| {
                this.child(div().mx(px(3.)).w(px(1.)).h(px(16.)).bg(cx.theme().input))
                    .child(
                        Button::new("prompt-library-trigger")
                            .debug_selector(|| "prompt-library-trigger".into())
                            .accessibility_label("Open prompt library")
                            .tooltip("Prompt library")
                            .ghost()
                            .compact()
                            .h(px(32.))
                            .px(px(7.))
                            .rounded(px(6.))
                            .icon(IconName::BookOpen)
                            .label("Prompts")
                            .on_click(cx.listener(|_, _, _, cx| {
                                cx.emit(PromptComposerEvent::OpenPromptLibrary);
                            })),
                    )
            })
            .when(
                self.workspace_root.is_none() && self.agent_capability.available(),
                |this| this.child(self.workspace_button(view, cx)),
            )
    }

    fn add_menu_button(&self, view: Entity<Self>, can_add_attachment: bool) -> AnyElement {
        let can_choose_project = self.agent_capability.available() && self.can_change_project();
        let show_prompt_library = self.narrow_layout;
        let commands = self
            .command_descriptors()
            .into_iter()
            .filter(|command| self.can_select_command(command))
            .map(|command| {
                (
                    command.id.as_str().to_owned(),
                    command.label,
                    command.description,
                )
            })
            .collect::<Vec<_>>();
        let trigger = Button::new("prompt-add-menu")
            .ghost()
            .accessibility_id("prompt-add-menu")
            .accessibility_label("Add context or choose a command")
            .debug_selector(|| "prompt-add-menu-trigger".into())
            .tooltip(if show_prompt_library {
                "Add context, browse prompts or choose a command"
            } else {
                "Add context or choose a command"
            })
            .size(px(32.))
            .p_0()
            .rounded(px(6.))
            .icon(IconName::Plus);

        Popover::new("prompt-add-menu")
            .anchor(Anchor::BottomLeft)
            .trigger(trigger)
            .appearance(false)
            .content(move |_, window, popover_cx| {
                Self::add_menu_content(
                    &view,
                    can_choose_project,
                    can_add_attachment,
                    show_prompt_library,
                    &commands,
                    window,
                    popover_cx,
                )
            })
            .into_any_element()
    }

    fn add_menu_content(
        view: &Entity<Self>,
        can_choose_project: bool,
        can_add_attachment: bool,
        show_prompt_library: bool,
        commands: &[(String, String, String)],
        window: &Window,
        cx: &Context<'_, PopoverState>,
    ) -> AnyElement {
        let popover = cx.entity();
        let mut content = v_flex()
            .debug_selector(|| "prompt-add-menu-surface".into())
            .w(px(328.))
            .id("prompt-add-menu-list")
            .max_h(px(390.))
            .overflow_y_scroll()
            .p(px(7.))
            .gap(px(3.))
            .floating_menu(cx)
            .child(picker_heading("Add", cx));

        if show_prompt_library {
            content = content.child(Self::add_menu_library_row(
                view,
                popover.clone(),
                window,
                cx,
            ));
        }

        if can_add_attachment {
            let dismiss = popover.clone();
            content = content.child(
                Self::add_menu_row(
                    "prompt-add-images",
                    IconName::GalleryVerticalEnd,
                    "Images",
                    "Add up to four reference images",
                    cx,
                )
                .debug_selector(|| "prompt-add-images".into())
                .on_click(window.listener_for(
                    view,
                    move |composer, _, window, cx| {
                        dismiss.update(cx, |state, cx| state.dismiss(window, cx));
                        composer.choose_attachments(window, cx);
                    },
                )),
            );
        }

        content = content.child(Self::text_file_row(view, popover.clone(), window, cx));

        if can_choose_project {
            let dismiss = popover.clone();
            content = content.child(
                Self::add_menu_row(
                    "prompt-choose-project-menu",
                    IconName::FolderOpen,
                    "Project",
                    "Attach or change the project folder",
                    cx,
                )
                .on_click(window.listener_for(
                    view,
                    move |composer, _, window, cx| {
                        dismiss.update(cx, |state, cx| state.dismiss(window, cx));
                        composer.choose_workspace(window, cx);
                    },
                )),
            );
        }

        content = content.child(Self::compare_row(view, popover.clone(), window, cx));

        if !commands.is_empty() {
            content = content.child(
                div()
                    .mx(px(7.))
                    .my(px(4.))
                    .h(px(1.))
                    .bg(cx.theme().border.opacity(0.72)),
            );
        }
        for (id, label, description) in commands {
            let command_id = id.clone();
            let dismiss = popover.clone();
            content = content.child(
                Self::add_menu_row(
                    format!("prompt-command-menu-{id}"),
                    IconName::SquareTerminal,
                    format!("/{id} · {label}"),
                    description.clone(),
                    cx,
                )
                .on_click(window.listener_for(
                    view,
                    move |composer, _, window, cx| {
                        dismiss.update(cx, |state, cx| state.dismiss(window, cx));
                        composer.select_command_by_id(&command_id, window, cx);
                    },
                )),
            );
        }
        motion::menu("add-menu-reveal", content).into_any_element()
    }

    fn compare_row(
        view: &Entity<Self>,
        dismiss: Entity<PopoverState>,
        window: &Window,
        cx: &App,
    ) -> Button {
        Self::add_menu_row(
            "prompt-compare",
            gpui_kit::assets::IconName::Columns2,
            "Compare models",
            "Review one question for two models",
            cx,
        )
        .debug_selector(|| "prompt-compare".into())
        .accessibility_label("Compare models")
        .on_click(window.listener_for(view, move |_, _, window, cx| {
            dismiss.update(cx, |state, cx| state.dismiss(window, cx));
            cx.emit(PromptComposerEvent::CompareModels);
        }))
    }

    fn add_menu_library_row(
        view: &Entity<Self>,
        popover: Entity<PopoverState>,
        window: &Window,
        cx: &App,
    ) -> Button {
        Self::add_menu_row(
            "prompt-open-library",
            IconName::BookOpen,
            "Prompt library",
            "Browse saved prompts",
            cx,
        )
        .debug_selector(|| "prompt-open-library".into())
        .accessibility_label("Open prompt library")
        .on_click(window.listener_for(view, move |_, _, window, cx| {
            popover.update(cx, |state, cx| state.dismiss(window, cx));
            cx.emit(PromptComposerEvent::OpenPromptLibrary);
        }))
    }

    fn text_file_row(
        view: &Entity<Self>,
        popover: Entity<PopoverState>,
        window: &Window,
        cx: &App,
    ) -> Button {
        Self::add_menu_row(
            "prompt-add-text-file",
            IconName::FileText,
            "Text file",
            "Preview and insert a UTF-8 file up to 32 KiB",
            cx,
        )
        .debug_selector(|| "prompt-add-text-file".into())
        .accessibility_label("Choose a text file to preview")
        .disabled(view.read(cx).text_file_picker.is_some())
        .on_click(window.listener_for(view, move |composer, _, window, cx| {
            popover.update(cx, |state, cx| state.dismiss(window, cx));
            composer.choose_text_file(window, cx);
        }))
    }

    fn add_menu_row(
        id: impl Into<SharedString>,
        icon: impl Into<Icon>,
        label: impl Into<SharedString>,
        description: impl Into<SharedString>,
        cx: &App,
    ) -> Button {
        Button::new(id.into())
            .ghost()
            .w_full()
            .h(px(48.))
            .px(px(9.))
            .rounded(px(9.))
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size(px(28.))
                            .rounded(px(8.))
                            .bg(cx.theme().accent.opacity(0.62))
                            .text_color(cx.theme().muted_foreground)
                            .child(Icon::new(icon).xsmall()),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .items_start()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_medium()
                                    .text_color(cx.theme().foreground)
                                    .child(label.into()),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .text_size(px(10.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(description.into()),
                            ),
                    ),
            )
    }

    fn generation_controls(
        &self,
        submit_view: Entity<Self>,
        generating: bool,
        blocker: Option<&'static str>,
        beside: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        if !generating && let Some(label) = self.preparation_label() {
            return h_flex()
                .id("prompt-preparing")
                .debug_selector(|| "prompt-preparing".into())
                .role(Role::Status)
                .aria_label(label)
                .min_w_0()
                .h(px(32.))
                .items_center()
                .gap(px(10.))
                .pr(px(8.))
                .text_size(px(13.))
                .text_color(cx.theme().secondary_foreground)
                .child(div().min_w_0().truncate().child(label))
                .child(Spinner::new().small().color(cx.theme().primary))
                .into_any_element();
        }
        let ready = !generating && blocker.is_none();
        let submit_label = if generating {
            "Stop response"
        } else if self.is_model_retry() {
            "Retry response"
        } else {
            "Send message"
        };
        let controls_top = self.model_picker.controls_top.clone();
        h_flex()
            .min_w_0()
            .items_center()
            .gap(px(6.))
            .on_prepaint(move |bounds, _, _| controls_top.set(bounds.top()))
            .child(self.model_selector(submit_view.clone(), beside, cx))
            .child(
                Button::new("prompt-submit")
                    .debug_selector(|| "prompt-submit".into())
                    .when(generating, |button| {
                        button
                            .secondary()
                            .size(px(32.))
                            .p_0()
                            .rounded(px(7.))
                            .icon(Icon::empty().path("icons/generation-stop.svg"))
                    })
                    .when(!generating, |button| {
                        crate::components::visual::send_button(button, ready, cx)
                    })
                    .disabled(!ready && !generating)
                    .accessibility_id(if generating {
                        "prompt-stop-response"
                    } else {
                        "prompt-submit"
                    })
                    .accessibility_label(submit_label)
                    .tooltip(if generating {
                        submit_label
                    } else {
                        blocker.unwrap_or(submit_label)
                    })
                    .on_click(move |_, _window, cx| {
                        submit_view.update(cx, |composer, cx| {
                            if generating {
                                composer.cancel(cx);
                            } else {
                                composer.submit(cx);
                            }
                        });
                    })
                    .map(|button| tabbable_button(button, ready || generating).raised(ready)),
            )
            .into_any_element()
    }
}
