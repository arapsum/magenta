mod frame;
mod recent;

use crate::components::{
    motion,
    visual::{SurfaceLevel, surface},
};

use super::*;

impl MainView {
    pub(super) const SIDEBAR_MIN_WIDTH: gpui_kit::Pixels = px(760.);
    pub(super) const WORKBENCH_SPLIT_WIDTH: gpui_kit::Pixels = px(920.);

    // The viewport includes the client-owned shadow on floating Linux
    // windows. The title bar, split and dock all lay out inside that frame.
    pub(super) fn content_size(window: &Window) -> gpui_kit::Size<gpui_kit::Pixels> {
        let insets = gpui_kit::component::window_paddings(window);
        let size = window.viewport_size();
        gpui_kit::size(
            size.width - insets.left - insets.right,
            size.height - insets.top - insets.bottom,
        )
    }

    fn titlebar_controls(&self, width: gpui_kit::Pixels, cx: &Context<'_, Self>) -> AnyElement {
        h_flex()
            .id("titlebar-controls")
            .h_full()
            .items_center()
            .min_w_0()
            .gap(px(6.))
            .px(px(8.))
            .child(self.conversation_tabs(width, cx))
            .into_any_element()
    }

    fn conversation_content(
        &self,
        narrow: bool,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        if let Some(page) =
            self.configuration_view(self.panel_width(Self::content_size(window).width, cx), cx)
        {
            return page;
        }
        if self.coding_agents.visible() {
            if !self.agent_center_visible(window, cx) {
                return self.with_dock(div().into_any_element(), narrow, window, cx);
            }
            let mut size = Self::content_size(window);
            size.width = self.panel_width(size.width, cx);
            if !narrow && self.dock_visible(cx) {
                size.width -= self.dock_width(window, cx);
            }
            if let Some(agent) = self.render_coding_agents(size, window, cx) {
                return self.with_dock(agent, narrow, window, cx);
            }
        }
        let conversation = if self.tab.id.is_some() {
            let chat = self.tab.conversation.clone();
            if !narrow
                && !self.dock.expanded
                && let Some(panel) = self.visible_task_board()
                && let Some(link) = panel.chat_link(
                    self.tab.key(),
                    self.tab.composer.read(cx).workspace_root().as_deref(),
                    cx,
                )
            {
                v_flex()
                    .size_full()
                    .min_h_0()
                    .child(link)
                    .child(div().flex_1().min_h_0().child(chat))
                    .into_any_element()
            } else {
                chat.into_any_element()
            }
        } else {
            let setup = (!crate::settings::setup_acknowledged(cx))
                .then(|| (self.setup_readiness(cx), self.setup_checks_expanded));
            let name = self
                .account_state
                .connected()
                .filter(|account| account.provider.0 == "openai")
                .and_then(|account| account.name.as_deref());
            let recent = if setup.is_none()
                && (self.panel_width(Self::content_size(window).width, cx) < px(894.)
                    || !self.show_sidebar(Self::content_size(window).width, cx)
                    || self.tab.composer.read(cx).workspace_root().is_some())
            {
                self.recent_chats(window, cx)
            } else {
                None
            };
            workspace::render(
                &self.tab.composer,
                name,
                setup,
                Self::content_size(window).height < px(800.)
                    || self.panel_width(Self::content_size(window).width, cx) < px(894.)
                    || self.dock_visible(cx),
                recent,
                cx,
            )
        };
        self.with_dock(conversation, narrow, window, cx)
    }

    fn main_panel(
        &self,
        content: AnyElement,
        width: gpui_kit::Pixels,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let view = cx.entity();
        let chat = !self.coding_agents.visible() && self.configuration.is_none();
        div()
            .flex()
            .flex_col()
            .h_full()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .debug_selector(|| "workspace-content".into())
            .when_some(self.agent_bar(window, cx), gpui_kit::ParentElement::child)
            .when_some(self.background_task_bar(cx), gpui_kit::ParentElement::child)
            .child(
                div().flex().flex_1().min_h_0().min_w_0().child(
                    div()
                        .flex()
                        .size_full()
                        .min_h_0()
                        .min_w_0()
                        .overflow_hidden()
                        .bg(surface(SurfaceLevel::Base, cx))
                        .child(
                            self.render_panes(
                                v_flex()
                                    .size_full()
                                    .min_h_0()
                                    .when_some(self.history_warning(), |this, error| {
                                        let retry_view = view.clone();
                                        this.child(
                                            h_flex()
                                                .id("history-error-banner")
                                                .role(Role::Alert)
                                                .aria_label(format!(
                                                    "{}: {}",
                                                    error.title, error.message
                                                ))
                                                .items_center()
                                                .justify_between()
                                                .gap(px(10.))
                                                .px(px(12.))
                                                .py(px(8.))
                                                .border_b_1()
                                                .border_color(cx.theme().danger.opacity(0.45))
                                                .bg(cx.theme().danger.opacity(0.08))
                                                .child(Icon::new(IconName::CircleX).xsmall())
                                                .child(
                                                    v_flex()
                                                        .gap(px(2.))
                                                        .child(
                                                            div().font_medium().child(error.title),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(12.))
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .child(format!(
                                                                    "{} Reference: {}",
                                                                    error.message, error.code
                                                                )),
                                                        ),
                                                )
                                                .child(
                                                    Button::new("retry-history-inline")
                                                        .outline()
                                                        .small()
                                                        .label("Retry")
                                                        .on_click(move |_, window, cx| {
                                                            retry_view.update(cx, |main, cx| {
                                                                main.load_history(window, cx);
                                                            });
                                                        }),
                                                ),
                                        )
                                    })
                                    .when_some(
                                        chat.then(|| self.render_archived_banner(cx)).flatten(),
                                        gpui_kit::ParentElement::child,
                                    )
                                    .when_some(
                                        chat.then(|| self.branch_banner(cx)).flatten(),
                                        gpui_kit::ParentElement::child,
                                    )
                                    .when_some(
                                        chat.then(|| self.render_thread_find(cx)).flatten(),
                                        gpui_kit::ParentElement::child,
                                    )
                                    .child(content)
                                    .into_any_element(),
                                gpui_kit::size(width, Self::content_size(window).height),
                                cx,
                            ),
                        ),
                ),
            )
            .into_any_element()
    }

    fn unsaved_response_banner(cx: &Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .absolute()
            .top(px(36.))
            .right(px(24.))
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .py(px(6.))
            .rounded(px(8.))
            .border_1()
            .border_color(cx.theme().danger.opacity(0.55))
            .bg(cx.theme().background)
            .child(Icon::new(IconName::CircleX).xsmall())
            .child(
                v_flex()
                    .gap(px(1.))
                    .child(div().font_medium().child("Response not saved"))
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(cx.theme().muted_foreground)
                            .child("The response is still visible. Retry before leaving."),
                    )
                    .child(
                        div()
                            .text_size(px(10.))
                            .text_color(cx.theme().muted_foreground)
                            .child("Reference: MAG-STORAGE-WRITE"),
                    ),
            )
            .child(
                Button::new("retry-save")
                    .outline()
                    .small()
                    .label("Retry")
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.retry_save(window, cx);
                    })),
            )
    }

    pub(super) fn show_sidebar(&self, width: gpui_kit::Pixels, cx: &gpui_kit::App) -> bool {
        width >= Self::SIDEBAR_MIN_WIDTH
            && !self.sidebar.read(cx).is_collapsed()
            && (!self.dock_visible(cx)
                || (width >= px(1300.)
                    && !self.focused_review(cx)
                    && (!self.dock.expanded
                        || (self.visible_task_board().is_some() && width >= px(1556.)))
                    && !self
                        .tab
                        .workbench
                        .as_ref()
                        .is_some_and(|v| self.tab.workbench_open && v.read(cx).expanded_view())))
            && self.configuration.is_none()
            && !self.navigation_page(width)
    }

    pub(super) fn panel_width(
        &self,
        width: gpui_kit::Pixels,
        cx: &gpui_kit::App,
    ) -> gpui_kit::Pixels {
        let sidebar = if self.show_sidebar(width, cx) {
            crate::components::sidebar::EXPANDED_WIDTH
        } else {
            px(0.)
        };
        width
            - if sidebar > px(0.) {
                sidebar
            } else {
                Self::rail_width(width)
            }
    }

    pub(super) fn compact_workbench(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        Self::content_size(window).width < Self::WORKBENCH_SPLIT_WIDTH
            || self.panel_width(Self::content_size(window).width, cx) < px(840.)
    }

    pub(super) fn reveal_chat(&mut self, window: &Window, cx: &mut Context<'_, Self>) -> bool {
        let Some(workbench) = self
            .tab
            .workbench
            .as_ref()
            .filter(|_| self.tab.workbench_open)
        else {
            return false;
        };
        if self.compact_workbench(window, cx) {
            self.tab.workbench_open = false;
            workbench.update(cx, |workbench, _| workbench.suspend());
        } else if workbench.read(cx).expanded_view() {
            workbench.update(cx, |workbench, cx| {
                workbench.restore_split();
                cx.notify();
            });
        } else {
            return false;
        }
        cx.notify();
        true
    }

    fn loading_banner(cx: &Context<'_, Self>) -> gpui_kit::Div {
        div()
            .absolute()
            .top(px(36.))
            .right(px(24.))
            .p(px(8.))
            .bg(cx.theme().background)
            .child("Loading conversation…")
    }

    fn frame_actions(&self, cx: &Context<'_, Self>) -> gpui_kit::Div {
        div()
            .track_focus(&self.focus_handle)
            .on_action(
                cx.listener(|main, action: &notes::NotesAction, window, cx| {
                    if *action == notes::NotesAction::Open {
                        main.open_notes(None, window, cx);
                    }
                }),
            )
            .on_action(cx.listener(
                |main, action: &review_inbox::ReviewInboxAction, window, cx| {
                    main.on_review_inbox_action(*action, window, cx);
                },
            ))
            .on_action(
                cx.listener(|main, action: &thread_find::FindInThread, window, cx| {
                    main.on_thread_find_action(*action, window, cx);
                }),
            )
            .on_action(
                cx.listener(|main, action: &prompts::PromptAction, window, cx| {
                    if *action == prompts::PromptAction::Open {
                        main.open_prompt_library(None, window, cx);
                    }
                }),
            )
            .on_action(cx.listener(|main, _: &export::OpenExport, window, cx| {
                if let Some(id) = main.tab.id {
                    main.open_export(id, window, cx);
                }
            }))
            .on_action(cx.listener(|main, action: &tabs::TabAction, window, cx| {
                main.on_tab_action(*action, window, cx);
            }))
            .on_action(
                cx.listener(|main, action: &temporary::TemporaryAction, window, cx| {
                    main.on_temporary_action(*action, window, cx);
                }),
            )
            .on_action(cx.listener(Self::on_finder_action))
            .on_action(cx.listener(|main, _: &OpenConversationFinder, window, cx| {
                main.open_finder(window, cx);
            }))
            .on_action(cx.listener(|main, _: &titlebar::CloseWindow, window, cx| {
                if main.request_close(window, cx) {
                    window.remove_window();
                }
            }))
    }

    fn dialog_shade(
        &self,
        viewport_width: gpui_kit::Pixels,
        open: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> (f32, f32) {
        let strength = if self.temporary.is_some() && viewport_width >= px(1040.) {
            1.13
        } else {
            1.
        };
        let shade = gpui_kit::base::motion::transition(
            "dialog-backdrop",
            if open { strength } else { 0. },
            gpui_kit::base::motion::Transition::new(motion::DIALOG),
            window,
            cx,
        );

        (strength, shade)
    }

    fn workspace_row(
        &self,
        content: AnyElement,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let viewport_width = Self::content_size(window).width;
        let show_sidebar = self.show_sidebar(viewport_width, cx);
        let panel_width = self.panel_width(viewport_width, cx);
        h_flex()
            .items_stretch()
            .flex_1()
            .w_full()
            .min_h_0()
            .when(
                !show_sidebar && Self::rail_width(viewport_width) > px(0.),
                |row| row.child(self.rail(window, cx)),
            )
            .when(show_sidebar, |row| {
                row.child(
                    v_flex()
                        .h_full()
                        .flex_none()
                        .w(crate::components::sidebar::EXPANDED_WIDTH)
                        .child(
                            div()
                                .flex_1()
                                .w_full()
                                .min_h_0()
                                .child(self.sidebar.clone()),
                        )
                        .child(self.rail(window, cx)),
                )
            })
            .child(self.main_panel(content, panel_width, window, cx))
    }

    fn render_frame(
        &self,
        content: AnyElement,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> impl IntoElement {
        let viewport = Self::content_size(window);
        let viewport_width = viewport.width;

        let page = self.navigation_page(viewport_width);
        let open = self.has_dialog() || self.finder_open.is_open();
        // A wide temporary chat leaves more context visible at its side.
        let (strength, shade) = self.dialog_shade(viewport_width, open, window, cx);
        let frame = self
            .frame_actions(cx)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .bg(surface(SurfaceLevel::Base, cx))
            .child(titlebar::render(
                self.identity(viewport_width, cx),
                self.frame_tools(viewport_width, cx),
            ))
            .child(self.workspace_row(content, window, cx))
            .when(self.loading_conversation.is_some(), |this| {
                this.child(Self::loading_banner(cx))
            })
            .when(
                self.response_runs.has_unsaved_for(self.tab.id)
                    && self.operation == history::Operation::Idle,
                |this| this.child(Self::unsaved_response_banner(cx)),
            )
            .when(shade > 0. && !page, |frame| {
                frame.child(
                    div()
                        .absolute()
                        .inset_0()
                        .when(
                            self.temporary.is_some()
                                && viewport_width >= px(1040.)
                                && viewport.height >= px(740.),
                            |v| v.top(titlebar::TITLE_BAR_HEIGHT),
                        )
                        .bg(cx.theme().overlay.opacity(shade)),
                )
            });
        // A closing dialog releases focus, pointer capture and its contents
        // synchronously. Only the non-interactive backdrop remains to fade.
        if !open {
            return frame;
        }
        let dialogs = div()
            .absolute()
            .inset_0()
            .opacity((shade / strength).min(1.).mul_add(0.20, 0.80))
            .when(self.finder_open.is_open(), |this| {
                this.child(self.finder_overlay(viewport_width, cx))
            })
            .when(self.pending_deletion.is_some(), |this| {
                this.child(self.delete_confirmation_overlay(cx))
            })
            .when_some(self.export.as_ref(), |this, dialog| {
                this.child(dialog.render(viewport.height, cx))
            })
            .when_some(
                self.render_project_commits(viewport, cx),
                gpui_kit::ParentElement::child,
            )
            .when_some(
                self.render_worktrees(viewport, cx),
                gpui_kit::ParentElement::child,
            )
            .when_some(
                self.library
                    .as_ref()
                    .filter(|_| self.configuration.is_none()),
                |this, library| this.child(library.view.clone()),
            )
            .when_some(self.comparison.as_ref(), |this, dialog| {
                this.child(dialog.render(self, viewport_width, cx))
            })
            .when_some(self.temporary.as_ref(), |this, dialog| {
                this.child(dialog.render(self, viewport_width, window, cx))
            })
            .when_some(self.activity.as_ref(), |this, activity| {
                this.child(activity.view.clone())
            })
            .when_some(
                self.render_session_board(viewport, window, cx),
                gpui_kit::ParentElement::child,
            )
            .when_some(
                self.render_review_inbox(viewport_width, cx),
                gpui_kit::ParentElement::child,
            );
        frame.child(dialogs)
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        crate::settings::sync_motion_preference(cx);
        let _ = (&self.subscriptions, &self.tab_subscriptions);
        self.sync_agent_rows(cx);
        self.sync_inbox_focus(window, cx);
        let compact_workbench = self.compact_workbench(window, cx);
        if self.tab.workbench_open
            && let Some(workbench) = &self.tab.workbench
            && workbench.read(cx).split_available() == compact_workbench
        {
            workbench.update(cx, |workbench, cx| {
                workbench.set_split_available(!compact_workbench, cx);
            });
        }
        self.sync_visible_changes(compact_workbench, window, cx);
        if !compact_workbench {
            self.ensure_final_proposal(window, cx);
        }
        self.sync_contextual_review(compact_workbench, cx);
        let reading = !compact_workbench && self.focused_review(cx);
        self.tab
            .composer
            .update(cx, |c, cx| c.set_review_dock(reading, cx));
        let content = self.conversation_content(compact_workbench, window, cx);
        self.render_frame(content, window, cx)
    }
}
