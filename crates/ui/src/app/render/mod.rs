use super::*;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};

impl MainView {
    pub(super) const WORKBENCH_SPLIT_WIDTH: gpui_kit::Pixels = px(920.);

    fn titlebar_controls(&self, width: gpui_kit::Pixels, cx: &Context<'_, Self>) -> AnyElement {
        let sidebar_view = self.sidebar.clone();
        let sidebar_collapsed = self.sidebar.read(cx).is_collapsed();
        let toggle_icon = if sidebar_collapsed {
            IconName::PanelLeftOpen
        } else {
            IconName::PanelLeftClose
        };
        let toggle_label = if sidebar_collapsed {
            "Show sidebar"
        } else {
            "Hide sidebar"
        };
        h_flex()
            .id("titlebar-controls")
            .h_full()
            .items_center()
            .min_w_0()
            .gap(px(6.))
            .px(px(8.))
            .child(
                Button::new("titlebar-sidebar-toggle")
                    .ghost()
                    .small()
                    .icon(toggle_icon)
                    .tooltip(toggle_label)
                    .accessibility_id("toggle-sidebar")
                    .on_click(move |_, _, cx| {
                        sidebar_view.update(cx, SidebarView::toggle_collapsed);
                    }),
            )
            .child(self.conversation_tabs(width, cx))
            .into_any_element()
    }

    fn conversation_content(
        &self,
        narrow: bool,
        compact_setup: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let conversation = if self.tab.id.is_some() {
            self.tab.conversation.clone().into_any_element()
        } else {
            let readiness = self.setup_readiness(cx);
            let setup = (!readiness.acknowledged).then_some(readiness);
            workspace::render(&self.tab.composer, &self.sidebar, setup, compact_setup, cx)
        };
        let Some(workbench) = self.tab.workbench.as_ref() else {
            return conversation;
        };
        if !self.tab.workbench_open {
            return conversation;
        }
        if narrow {
            if self.thread_find.conversation.is_some() {
                return conversation;
            }
            return workbench.clone().into_any_element();
        }
        h_resizable("conversation-workbench")
            .child(
                resizable_panel()
                    .size(px(560.))
                    .size_range(px(360.)..px(840.))
                    .child(conversation),
            )
            .child(
                resizable_panel()
                    .size(px(960.))
                    .size_range(px(480.)..gpui_kit::Pixels::MAX)
                    .child(workbench.clone()),
            )
            .into_any_element()
    }

    fn main_panel(
        &self,
        content: AnyElement,
        width: gpui_kit::Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let view = cx.entity();
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(titlebar::render(self.titlebar_controls(width, cx)))
            .child(
                div().flex().flex_1().min_h_0().min_w_0().child(
                    div()
                        .flex()
                        .size_full()
                        .min_h_0()
                        .min_w_0()
                        .overflow_hidden()
                        .bg(cx.theme().tokens.background.background)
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
                                    .when_some(self.render_archived_banner(cx), |this, banner| {
                                        this.child(banner)
                                    })
                                    .when_some(self.branch_banner(cx), |this, banner| {
                                        this.child(banner)
                                    })
                                    .when_some(self.render_thread_find(cx), |this, find| {
                                        this.child(find)
                                    })
                                    .child(content)
                                    .into_any_element(),
                                width,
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

    fn show_sidebar(&self, width: gpui_kit::Pixels, cx: &gpui_kit::App) -> bool {
        width >= px(696.) && !self.sidebar.read(cx).is_collapsed()
    }

    fn panel_width(&self, width: gpui_kit::Pixels, cx: &gpui_kit::App) -> gpui_kit::Pixels {
        if self.show_sidebar(width, cx) {
            width - crate::components::sidebar::EXPANDED_WIDTH
        } else {
            width
        }
    }

    pub(super) fn compact_workbench(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.panel_width(window.viewport_size().width, cx) < Self::WORKBENCH_SPLIT_WIDTH
    }

    fn render_frame(
        &self,
        content: AnyElement,
        viewport_width: gpui_kit::Pixels,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let show_sidebar = self.show_sidebar(viewport_width, cx);
        let panel_width = self.panel_width(viewport_width, cx);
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
            .relative()
            .flex()
            .flex_row()
            .size_full()
            .bg(cx.theme().tokens.background.background)
            .when(show_sidebar, |this| this.child(self.sidebar.clone()))
            .child(self.main_panel(content, panel_width, cx))
            .when(self.finder_open.is_open(), |this| {
                this.child(self.finder_overlay(cx))
            })
            .when(self.pending_deletion.is_some(), |this| {
                this.child(self.delete_confirmation_overlay(cx))
            })
            .when(self.loading_conversation.is_some(), |this| {
                this.child(
                    div()
                        .absolute()
                        .top(px(36.))
                        .right(px(24.))
                        .p(px(8.))
                        .bg(cx.theme().background)
                        .child("Loading conversation…"),
                )
            })
            .when(
                self.response_runs.has_unsaved_for(self.tab.id)
                    && self.operation == history::Operation::Idle,
                |this| this.child(Self::unsaved_response_banner(cx)),
            )
            .when_some(self.export.as_ref(), |this, dialog| {
                this.child(dialog.render(cx))
            })
            .when_some(self.library.as_ref(), |this, library| {
                this.child(library.view.clone())
            })
            .when_some(self.comparison.as_ref(), |this, dialog| {
                this.child(dialog.render(self, viewport_width, cx))
            })
            .when_some(self.temporary.as_ref(), |this, dialog| {
                this.child(dialog.render(self, viewport_width, cx))
            })
            .when_some(self.notes.as_ref(), |this, notes| {
                this.child(notes.view.clone())
            })
            .when_some(self.render_review_inbox(cx), |this, inbox| {
                this.child(inbox)
            })
    }
}

impl Render for MainView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        crate::settings::sync_motion_preference(cx);
        let _ = (&self.subscriptions, &self.tab_subscriptions);
        let compact_workbench = self.compact_workbench(window, cx);
        let compact_setup = window.viewport_size().height < px(800.);
        let content = self.conversation_content(compact_workbench, compact_setup, cx);
        self.render_frame(content, window.viewport_size().width, cx)
    }
}
