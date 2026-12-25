mod periods;

use super::state::TitleAction;
use super::*;
use crate::components::{provider_icon, visual};

impl SidebarView {
    pub(super) fn brand_header(view: Entity<Self>, cx: &App) -> AnyElement {
        h_flex()
            // Offset the built-in Sidebar header inset so the divider meets the tabs.
            .mt(gpui_kit::rems(-0.75))
            .mx(gpui_kit::rems(-0.75))
            .h(crate::components::titlebar::TITLE_BAR_HEIGHT)
            .flex_1()
            .border_b_1()
            .border_color(cx.theme().sidebar_border)
            .items_center()
            .gap(px(9.))
            .pl(px(18.))
            .pr(px(12.))
            .child(crate::components::visual::brand_mark(21.))
            .child(
                div()
                    .flex_1()
                    .text_size(px(14.))
                    .font_semibold()
                    .text_color(cx.theme().foreground)
                    .child("Magenta"),
            )
            .child(Self::toggle_button(view, false))
            .into_any_element()
    }

    pub(crate) fn toggle_button(view: Entity<Self>, collapsed: bool) -> Button {
        let (icon, label) = if collapsed {
            (IconName::PanelLeftOpen, "Show sidebar")
        } else {
            (IconName::PanelLeftClose, "Hide sidebar")
        };
        Button::new("titlebar-sidebar-toggle")
            .debug_selector(|| "titlebar-sidebar-toggle".into())
            .ghost()
            .small()
            .icon(icon)
            .tooltip(label)
            .accessibility_id("toggle-sidebar")
            .accessibility_label(label)
            .on_click(move |_, _, cx| view.update(cx, Self::toggle_collapsed))
    }

    fn navigation_button(id: &'static str, icon: Icon, label: &'static str, cx: &App) -> Button {
        Button::new(id)
            .ghost()
            .accessibility_label(label)
            .w_full()
            .h(ROW_HEIGHT)
            .px(px(8.))
            .rounded(ROW_RADIUS)
            .text_color(cx.theme().sidebar_foreground)
            .child(
                h_flex()
                    .w_full()
                    .gap(px(10.))
                    .items_center()
                    .text_size(px(14.))
                    .child(icon.size(px(16.)).text_color(cx.theme().muted_foreground))
                    .child(label),
            )
    }

    fn new_chat_button(view: Entity<Self>, cx: &App) -> AnyElement {
        Self::navigation_button(
            "sidebar-new-chat",
            Icon::new(IconName::Plus),
            "New chat",
            cx,
        )
        .debug_selector(|| "sidebar-new-chat".into())
        .accessibility_id("new-chat")
        .on_click(move |_, _window, cx| {
            view.update(cx, |_, cx| Self::new_chat(cx));
        })
        .into_any_element()
    }

    pub(super) fn conversation_row(
        &self,
        conversation: &ConversationSummary,
        archived: bool,
        view: Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let selected = self.selection == WorkspaceSelection::Chat
            && self.active_conversation == Some(conversation.id);
        let id = conversation.id;
        let group_name: SharedString = format!("conversation-row-{}", id.0).into();
        let metadata = (!conversation.pinned).then(|| conversation.updated.clone());
        let rename = self.rename.as_ref().filter(|rename| rename.id == id);
        let is_renaming = rename.is_some();
        let selected_background = cx.theme().sidebar_accent;
        let hover_background = visual::row_hover(selected, cx);

        h_flex()
            .relative()
            .group(group_name.clone())
            .w_full()
            .h(ROW_HEIGHT)
            .items_center()
            .rounded(ROW_RADIUS)
            .when(selected, |this| {
                this.bg(selected_background)
                    .text_color(cx.theme().sidebar_accent_foreground)
                    .child(visual::selection_mark(cx))
            })
            .hover(move |this| this.bg(hover_background))
            .child(rename.map_or_else(
                || Self::conversation_title(conversation, selected, view.clone(), cx),
                |rename| Self::conversation_rename_input(id, rename, cx),
            ))
            .when(!is_renaming, |this| {
                this.child(Self::conversation_actions(
                    ConversationActionData {
                        id,
                        selected,
                        metadata,
                        group_name,
                        pinned: conversation.pinned,
                        archived,
                        activity: conversation.activity,
                        title_action: (conversation.title_pending
                            && !archived
                            && self
                                .account
                                .connected()
                                .is_some_and(|account| account.provider == conversation.provider))
                        .then_some(if self.naming.contains(&id) {
                            TitleAction::Generating
                        } else {
                            TitleAction::Generate
                        }),
                        history_actions: self.history_actions,
                    },
                    view,
                    cx,
                ))
            })
            .into_any_element()
    }

    fn conversation_title(
        conversation: &ConversationSummary,
        selected: bool,
        view: Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let id = conversation.id;
        Button::new(("conversation", id.0))
            .ghost()
            .debug_selector(move || format!("sidebar-conversation-{}", id.0))
            .accessibility_id(format!("conversation-{}", id.0))
            .when_some(conversation.activity, |button, status| {
                button
                    .accessibility_label(format!("{}, {}", conversation.title, status.label()))
                    .tooltip(status.label())
            })
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(8.))
            .rounded(ROW_RADIUS)
            .text_color(if selected {
                cx.theme().sidebar_accent_foreground
            } else {
                cx.theme().sidebar_foreground
            })
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(7.))
                    .child(
                        provider_icon(Some(&conversation.provider))
                            .size(visual::TOOL_ICON)
                            .text_color(if selected {
                                cx.theme().magenta
                            } else {
                                cx.theme().muted_foreground
                            }),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(visual::LABEL_SIZE)
                            .line_height(px(18.))
                            .when(selected, gpui_kit::component::StyledExt::font_medium)
                            .child(conversation.title.clone()),
                    )
                    .when_some(conversation.activity, |this, activity| {
                        this.child(projects::activity_icon(activity, cx))
                    }),
            )
            .on_click(move |_, _, cx| {
                view.update(cx, |_, cx| Self::select_conversation(id, cx));
            })
            .into_any_element()
    }

    fn conversation_rename_input(id: ConversationId, rename: &RenameState, cx: &App) -> AnyElement {
        Input::new(&rename.input)
            .appearance(false)
            .bordered(false)
            .flex_1()
            .min_w_0()
            .h_full()
            .px(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(if rename.invalid {
                cx.theme().danger
            } else {
                cx.theme().ring
            })
            .bg(cx.theme().background)
            .text_size(visual::LABEL_SIZE)
            .accessibility_id(format!("rename-conversation-{}", id.0))
            .aria_label(if rename.invalid {
                "Conversation title is required"
            } else {
                "Conversation title"
            })
            .into_any_element()
    }

    fn conversation_actions(
        actions: ConversationActionData,
        view: Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let menu = Self::conversation_menu(&actions, view, cx);
        let ConversationActionData {
            selected,
            metadata,
            group_name,
            ..
        } = actions;
        div()
            .relative()
            .flex_none()
            .size(px(30.))
            .when_some(metadata, |this, updated| {
                this.child(
                    h_flex()
                        .absolute()
                        .inset_0()
                        .justify_center()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(visual::CAPTION_SIZE)
                        .text_color(cx.theme().muted_foreground)
                        .when(selected, gpui_kit::Styled::invisible)
                        .group_hover(group_name.clone(), gpui_kit::Styled::invisible)
                        .child(updated),
                )
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .when(!selected, |this| {
                        this.invisible()
                            .group_hover(group_name, gpui_kit::Styled::visible)
                    })
                    .child(menu),
            )
            .into_any_element()
    }

    fn conversation_menu(
        actions: &ConversationActionData,
        view: Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        let ConversationActionData {
            id,
            pinned,
            archived,
            activity,
            title_action,
            history_actions,
            ..
        } = *actions;
        let history_actions_enabled = history_actions.is_enabled();
        let next_pinned = !pinned;
        let menu_label = if next_pinned { "Pin" } else { "Unpin" };

        Button::new(("conversation-more", id.0))
            .ghost()
            .xsmall()
            .size(px(30.))
            .p_0()
            .icon(IconName::Ellipsis)
            .tooltip("Conversation options")
            .accessibility_label("Conversation options")
            .debug_selector(move || format!("conversation-more-{}", id.0))
            .accessibility_id(format!("conversation-more-{}", id.0))
            .text_color(cx.theme().muted_foreground)
            .dropdown_menu(move |menu, window, _cx| {
                menu.item(
                    PopupMenuItem::new(menu_label)
                        .icon(Icon::empty().path("icons/conversation-pin.svg"))
                        .disabled(!history_actions_enabled)
                        .on_click(window.listener_for(&view, move |sidebar, _, _, cx| {
                            sidebar.set_pinned(id, next_pinned, cx);
                        })),
                )
                .item(
                    PopupMenuItem::new("Rename")
                        .icon(Icon::empty().path("icons/conversation-rename.svg"))
                        .disabled(!history_actions_enabled)
                        .on_click(window.listener_for(&view, move |sidebar, _, window, cx| {
                            sidebar.start_rename(id, window, cx);
                        })),
                )
                .when_some(title_action, |menu, action| {
                    let busy = matches!(action, TitleAction::Generating);
                    menu.item(
                        PopupMenuItem::new(if busy {
                            "Generating title…"
                        } else {
                            "Generate title"
                        })
                        .icon(Icon::new(gpui_kit::assets::IconName::Sparkles))
                        .disabled(!history_actions_enabled || busy)
                        .on_click(window.listener_for(
                            &view,
                            move |_, _, _, cx| {
                                cx.emit(SidebarEvent::GenerateTitle(id));
                            },
                        )),
                    )
                })
                .item(
                    PopupMenuItem::new("Export conversation…")
                        .icon(Icon::new(gpui_kit::assets::IconName::FileDown))
                        .disabled(!history_actions_enabled)
                        .on_click(window.listener_for(&view, move |_, _, _, cx| {
                            cx.emit(SidebarEvent::ExportConversation(id));
                        })),
                )
                .item(
                    PopupMenuItem::new(if archived { "Restore" } else { "Archive" })
                        .icon(Icon::new(if archived {
                            gpui_kit::assets::IconName::ArchiveRestore
                        } else {
                            gpui_kit::assets::IconName::Archive
                        }))
                        .disabled(!history_actions_enabled || (!archived && activity.is_some()))
                        .on_click(window.listener_for(&view, move |_, _, _, cx| {
                            cx.emit(SidebarEvent::SetArchived(id, !archived));
                        })),
                )
                .item(PopupMenuItem::separator())
                .item(
                    PopupMenuItem::new("Delete")
                        .icon(Icon::empty().path("icons/conversation-delete.svg"))
                        .disabled(!history_actions_enabled)
                        .on_click(window.listener_for(&view, move |sidebar, _, _, cx| {
                            if sidebar.history_actions.is_enabled() {
                                cx.emit(SidebarEvent::DeleteConversation(id));
                            }
                        })),
                )
            })
            .into_any_element()
    }

    fn section_label(
        title: &'static str,
        disclosure: Option<bool>,
        view: Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        disclosure.map_or_else(
            || {
                div()
                    .h(SECTION_LABEL_HEIGHT)
                    .flex()
                    .items_center()
                    .px(px(8.))
                    .text_size(px(11.))
                    .line_height(px(16.))
                    .font_medium()
                    .text_color(cx.theme().muted_foreground)
                    .child(title)
                    .into_any_element()
            },
            |expanded| {
                let label_view = view;
                Button::new("pinned-disclosure")
                    .ghost()
                    .w_full()
                    .h(SECTION_LABEL_HEIGHT)
                    .px(px(7.))
                    .rounded(px(6.))
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        h_flex()
                            .w_full()
                            .items_center()
                            .gap(px(8.))
                            .child(Icon::empty().path("icons/conversation-pin.svg").xsmall())
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(12.))
                                    .line_height(px(18.))
                                    .font_semibold()
                                    .child(title),
                            )
                            .child(
                                Icon::new(if expanded {
                                    IconName::ChevronDown
                                } else {
                                    IconName::ChevronRight
                                })
                                .xsmall()
                                .text_color(cx.theme().muted_foreground.opacity(0.58)),
                            ),
                    )
                    .on_click(move |_, _, cx| {
                        label_view.update(cx, Self::toggle_pinned_expanded);
                    })
                    .into_any_element()
            },
        )
    }

    fn render_history_status(
        &self,
        mut content: gpui_kit::Div,
        view: Entity<Self>,
        cx: &App,
    ) -> AnyElement {
        if let Some(status) = self.history_status {
            content = content.child(
                div()
                    .p(px(9.))
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .child(status),
            );
            if self.history_failed {
                let retry_view = view;
                content = content.child(
                    Button::new("retry-history")
                        .ghost()
                        .label("Retry")
                        .on_click(move |_, _, cx| {
                            retry_view.update(cx, |_, cx| cx.emit(SidebarEvent::RetryHistory));
                        }),
                );
            }
            return content.into_any_element();
        }
        if self.conversations.is_empty() {
            return content
                .child(
                    div()
                        .p(px(9.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(cx.theme().muted_foreground)
                        .child("Your conversations will appear here."),
                )
                .into_any_element();
        }

        content.into_any_element()
    }

    fn search_button(&self, cx: &App) -> AnyElement {
        let shortcut = if cfg!(target_os = "macos") {
            "⌘"
        } else {
            "Ctrl"
        };
        Button::new("sidebar-search-chats")
            .ghost()
            .track_focus(&self.finder_launcher_focus)
            .accessibility_label("Search chats")
            .w_full()
            .h(px(33.))
            .px(px(8.))
            .rounded(visual::CONTROL_RADIUS)
            .border_1()
            .border_color(cx.theme().input.opacity(0.76))
            .bg(cx.theme().background)
            .shadow(visual::well_shadow(cx))
            .text_color(cx.theme().muted_foreground)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(Icon::new(IconName::Search).size(px(15.)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(visual::LABEL_SIZE)
                            .child("Search chats"),
                    )
                    .child(h_flex().gap(px(3.)).children([shortcut, "K"].map(|key| {
                        h_flex()
                            .h(px(18.))
                            .min_w(px(18.))
                            .justify_center()
                            .px(px(4.))
                            .rounded(px(4.))
                            .bg(cx.theme().secondary_hover)
                            .text_size(px(10.))
                            .text_color(cx.theme().sidebar_foreground)
                            .child(key)
                    }))),
            )
            .focus_visible(|this| this.border_color(cx.theme().ring))
            .on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(OpenConversationFinder), cx);
            })
            .into_any_element()
    }

    fn history_filter(&self, view: &Entity<Self>, cx: &App) -> AnyElement {
        h_flex()
            .id("sidebar-history-filter")
            .role(Role::Group)
            .aria_label("Conversation history filter")
            .w_full()
            .gap(px(3.))
            .p(px(3.))
            .rounded(px(8.))
            .bg(visual::surface(visual::SurfaceLevel::Recessed, cx))
            .shadow(visual::well_shadow(cx))
            .children(
                [
                    ("active-conversations-filter", "Chats", false),
                    ("archived-conversations-filter", "Archived", true),
                ]
                .into_iter()
                .map(|(id, label, archived)| {
                    let view = view.clone();
                    let selected = archived == self.showing_archived;
                    Button::new(id)
                        .debug_selector(move || id.into())
                        .accessibility_id(id)
                        .toggled(selected)
                        .selected(selected)
                        .ghost()
                        .small()
                        .flex_1()
                        .label(label)
                        .text_color(cx.theme().muted_foreground)
                        .when(selected, |this| {
                            this.bg(cx.theme().tab_active)
                                .shadow(visual::elevation(visual::Elevation::Control, cx))
                                .text_color(cx.theme().foreground)
                        })
                        .on_click(move |_, _, cx| {
                            view.update(cx, |sidebar, cx| {
                                sidebar.cancel_project_edit(cx);
                                sidebar.showing_archived = archived;
                                cx.notify();
                            });
                        })
                }),
            )
            .into_any_element()
    }

    fn review_inbox_button(view: Entity<Self>, cx: &App) -> AnyElement {
        Self::navigation_button(
            "sidebar-review-inbox",
            Icon::new(gpui_kit::assets::IconName::Inbox),
            "Review inbox",
            cx,
        )
        .debug_selector(|| "sidebar-review-inbox".into())
        .accessibility_id("sidebar-review-inbox")
        .tooltip(if cfg!(target_os = "macos") {
            "Review inbox (⌘⇧I)"
        } else {
            "Review inbox (Ctrl+Shift+I)"
        })
        .on_click(move |_, _, cx| {
            view.update(cx, |_, cx| cx.emit(SidebarEvent::OpenReviewInbox));
        })
        .into_any_element()
    }

    fn workspace_controls(&self, view: &Entity<Self>, cx: &App) -> AnyElement {
        v_flex()
            .w_full()
            .gap(px(2.))
            .child(div().mb(px(10.)).child(self.search_button(cx)))
            .child(Self::new_chat_button(view.clone(), cx))
            .child(Self::review_inbox_button(view.clone(), cx))
            .child(
                Self::navigation_button(
                    "sidebar-configuration",
                    Icon::new(gpui_kit::assets::IconName::Settings),
                    "Configuration",
                    cx,
                )
                .debug_selector(|| "sidebar-configuration".into())
                .selected(self.selection == WorkspaceSelection::Configuration)
                .when(self.selection == WorkspaceSelection::Configuration, |b| {
                    b.bg(cx.theme().tab_active)
                })
                .on_click({
                    let view = view.clone();
                    move |_, _, cx| view.update(cx, |_, cx| cx.emit(SidebarEvent::Configuration))
                }),
            )
            .child(
                Self::navigation_button(
                    "sidebar-agents",
                    Icon::new(gpui_kit::assets::IconName::Bot),
                    "Coding agents",
                    cx,
                )
                .debug_selector(|| "sidebar-agents".into())
                .selected(self.selection == WorkspaceSelection::Launcher)
                .when(self.selection == WorkspaceSelection::Launcher, |b| {
                    b.bg(cx.theme().tab_active)
                })
                .on_click({
                    let view = view.clone();
                    move |_, _, cx| {
                        view.update(cx, |_, cx| cx.emit(SidebarEvent::CodingAgents));
                    }
                }),
            )
            .children(self.agents.iter().map(|agent| {
                agent.render(
                    self.selection == WorkspaceSelection::Agent(agent.id),
                    view.clone(),
                    cx,
                )
            }))
            .into_any_element()
    }

    pub(super) fn render_content(&self, view: Entity<Self>, cx: &App) -> AnyElement {
        let controls = self.workspace_controls(&view, cx);
        let mut content = v_flex().w_full().gap(px(3.)).child(controls).child(
            div()
                .mx(px(4.))
                .my(px(9.))
                .h(px(1.))
                .bg(cx.theme().sidebar_border.opacity(0.72)),
        );

        if self.history_status.is_some() {
            return self.render_history_status(content, view, cx);
        }
        content = content.child(self.history_filter(&view, cx));
        if self.showing_archived {
            return content
                .child(self.archived_list(&view, cx))
                .into_any_element();
        }

        let archived_reviews = self
            .archived
            .iter()
            .filter(|item| item.activity.is_some())
            .collect::<Vec<_>>();
        if !archived_reviews.is_empty() {
            content = content.child(Self::section_label(
                "Needs attention",
                None,
                view.clone(),
                cx,
            ));
            for item in archived_reviews {
                content = content.child(self.conversation_row(item, true, view.clone(), cx));
            }
        }
        content = content.child(self.render_projects(&view, cx));
        if self.conversations.is_empty() && self.archived.iter().all(|item| item.activity.is_none())
        {
            return self.render_history_status(content, view, cx);
        }

        let pinned: Vec<_> = self
            .conversations
            .iter()
            .filter(|item| item.pinned && !self.belongs_to_registered_project(item))
            .collect();
        if !pinned.is_empty() {
            content = content.child(Self::section_label(
                "Pinned",
                Some(self.pinned_disclosure.is_expanded()),
                view.clone(),
                cx,
            ));
            if self.pinned_disclosure.is_expanded() {
                for item in pinned {
                    content = content.child(self.conversation_row(item, false, view.clone(), cx));
                }
            }
        }

        content = self.render_periods(content, view, cx);

        content.into_any_element()
    }

    fn archived_list(&self, view: &Entity<Self>, cx: &App) -> AnyElement {
        if self.archived.is_empty() {
            div()
                .p(px(9.))
                .text_size(px(12.))
                .text_color(cx.theme().muted_foreground)
                .child("No archived conversations.")
                .into_any_element()
        } else {
            v_flex()
                .w_full()
                .children(
                    self.archived
                        .iter()
                        .map(|item| self.conversation_row(item, true, view.clone(), cx)),
                )
                .into_any_element()
        }
    }
}
