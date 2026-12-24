use super::super::runs::RunIndicator;
use super::actions::TabAction;
use super::*;
use gpui_kit::component::{
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use gpui_kit::{App, Pixels, RenderOnce, assets::IconName as Glyph};

// A slot includes the gap after the tab.
const TAB_MIN_WIDTH: Pixels = px(124.);
const TAB_GAP: Pixels = px(4.);
const TITLEBAR_RESERVED: Pixels = px(249.);
const SIDEBAR_TOGGLE: Pixels = px(36.);
const TOOL_LABELS: Pixels = px(264.);
const QUESTION_SHORTCUT: Pixels = px(34.);
const TOOL_ICONS: Pixels = px(112.);

pub(super) struct TabLabel {
    key: u64,
    pub(super) title: String,
    pinned: bool,
    project: bool,
    project_color: Option<gpui_kit::Hsla>,
    model: Option<magenta_core::GenerationConfig>,
    has_draft: bool,
    activity: Option<RunIndicator>,
}

impl TabLabel {
    fn indicators(&self, index: usize, selected: bool, cx: &App) -> gpui_kit::Div {
        let theme = cx.theme();
        let key = self.key;
        h_flex()
            .when(self.project, |tab| {
                tab.debug_selector(move || format!("tab-project-{index}"))
            })
            .items_center()
            .gap(px(4.))
            .flex_none()
            .when_some(self.model.as_ref(), |tab, model| {
                tab.child(
                    div()
                        .id(("saved-tab-model", key))
                        .debug_selector(move || format!("tab-model-{index}"))
                        .flex()
                        .items_center()
                        .flex_none()
                        .child(
                            crate::components::model_icon(model)
                                .size(px(15.))
                                .text_color(if selected {
                                    theme.magenta
                                } else {
                                    theme.secondary_foreground
                                }),
                        ),
                )
            })
            .when(self.has_draft, |tab| {
                tab.child(
                    div()
                        .id(("draft-marker", key))
                        .debug_selector(move || format!("tab-draft-{index}"))
                        .flex()
                        .flex_none()
                        .items_center()
                        .child(
                            Icon::new(gpui_kit::assets::IconName::PenLine)
                                .size(px(13.))
                                .text_color(theme.blue),
                        ),
                )
            })
            .when(
                !self.has_draft
                    && !self.pinned
                    && self.activity.is_none()
                    && (self.project || self.model.is_none()),
                |tab| {
                    let icon = if self.project {
                        Icon::new(IconName::Folder)
                    } else {
                        Icon::new(gpui_kit::assets::IconName::MessageCircle)
                    };
                    tab.child(
                        icon.size(px(14.))
                            .text_color(self.project_color.unwrap_or_else(|| {
                                if selected && self.model.is_none() {
                                    theme.magenta
                                } else {
                                    theme.muted_foreground
                                }
                            })),
                    )
                },
            )
            .when(self.pinned, |tab| {
                tab.child(
                    Icon::empty()
                        .path("icons/conversation-pin.svg")
                        .xsmall()
                        .text_color(theme.magenta),
                )
            })
            .when_some(self.activity, |tab, activity| {
                let color = match activity {
                    RunIndicator::Running => theme.magenta,
                    RunIndicator::AwaitingApproval | RunIndicator::AwaitingReply => theme.warning,
                    RunIndicator::Unsaved | RunIndicator::FailedReply => theme.danger,
                    RunIndicator::NewReply => theme.success,
                };
                tab.child(div().size(px(7.)).flex_none().rounded_full().bg(color))
            })
    }

    fn accessible_title(&self) -> String {
        let mut title = self.title.clone();
        if self.pinned {
            title.push_str(", pinned tab");
        }
        if self.has_draft {
            title.push_str(", unsent draft");
        }
        if let Some(activity) = self.activity {
            title.push_str(", ");
            title.push_str(activity.label());
        }
        title
    }
}

#[derive(gpui_kit::IntoElement)]
struct TabMenu {
    view: Entity<MainView>,
    hidden: usize,
}

impl RenderOnce for TabMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = window
            .use_keyed_state("conversation-tab-menu-focus", cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();
        let compact = window.viewport_size().width < MainView::SIDEBAR_MIN_WIDTH;
        MainView::tab_menu(self.view, self.hidden, &focus, compact)
    }
}

impl MainView {
    pub(super) fn tab_label(&self, tab: &ConversationTab, cx: &gpui_kit::App) -> TabLabel {
        TabLabel {
            key: tab.key(),
            title: self.tab_title(tab, cx),
            pinned: tab.pinned,
            model: tab
                .id
                .and_then(|_| tab.conversation.read(cx).conversation_generation()),
            has_draft: tab.composer.read(cx).has_draft(cx),
            project: tab.composer.read(cx).mode() == magenta_core::ConversationMode::Agent,
            project_color: tab
                .composer
                .read(cx)
                .workspace_root()
                .and_then(|root| self.sidebar.read(cx).project_color(&root)),
            activity: tab.id.and_then(|id| self.response_runs.indicator(id)),
        }
    }

    pub(in crate::app) fn tab_title(&self, tab: &ConversationTab, cx: &App) -> String {
        tab.id.map_or_else(
            || {
                let composer = tab.composer.read(cx);
                if !composer.has_draft(cx)
                    && let Some(root) = composer.workspace_root()
                    && let Some(project) = self.sidebar.read(cx).project_for_root(&root)
                {
                    return project.name;
                }
                composer.draft_title(cx)
            },
            |id| {
                let title = self
                    .sidebar
                    .read(cx)
                    .title_for(id)
                    .or_else(|| {
                        tab.conversation
                            .read(cx)
                            .conversation_details()
                            .map(|chat| chat.title)
                    })
                    .unwrap_or_else(|| "New chat".into());
                crate::components::conversation::polished_conversation_title(&title)
            },
        )
    }

    // The sidebar toggle moves into the title bar only when explicitly collapsed.
    fn tab_strip_width(&self, width: Pixels, cx: &App) -> Pixels {
        let reserved = if width >= Self::SIDEBAR_MIN_WIDTH && self.sidebar.read(cx).is_collapsed() {
            TITLEBAR_RESERVED + SIDEBAR_TOGGLE
        } else {
            TITLEBAR_RESERVED
        };
        width - reserved
    }

    // Protect one readable slot per open tab and a strip for moving the window.
    // Every shortcut is also available in the tabs menu at narrower widths.
    fn shortcut_width(&self, width: Pixels, cx: &App) -> Pixels {
        let spare = self
            .open_tabs()
            .fold(self.tab_strip_width(width, cx), |space, _| {
                space - TAB_MIN_WIDTH
            });
        if spare >= TOOL_LABELS + QUESTION_SHORTCUT && self.has_question_list(cx) {
            TOOL_LABELS + QUESTION_SHORTCUT
        } else if spare >= TOOL_LABELS {
            TOOL_LABELS
        } else if spare >= TOOL_ICONS {
            TOOL_ICONS
        } else {
            px(0.)
        }
    }

    pub(in crate::app) fn titlebar_tools(
        &self,
        width: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let budget = self.shortcut_width(width, cx);
        let labels = budget >= TOOL_LABELS;
        let (temporary_hint, notes_hint) = if cfg!(target_os = "macos") {
            ("Temporary chat (⌘⇧M)", "Working notes (⌘⇧N)")
        } else {
            (
                "Temporary chat (Ctrl+Shift+M)",
                "Working notes (Ctrl+Shift+N)",
            )
        };
        let button = |id: &'static str, icon: Icon, label: &'static str| {
            Button::new(id)
                .debug_selector(move || id.into())
                .ghost()
                .small()
                .h(px(30.))
                .rounded(px(6.))
                .icon(icon.size(px(15.)))
                .accessibility_label(label)
                .text_color(cx.theme().secondary_foreground)
                .when(labels, |button| button.label(label).px(px(9.)))
                .when(!labels, |button| button.w(px(30.)).p_0())
        };
        h_flex()
            .flex_none()
            .h_full()
            .items_center()
            .gap(px(4.))
            .pr(px(10.))
            .when(budget > TOOL_LABELS, |row| {
                row.child(Self::question_trigger(cx.entity()))
            })
            .when(budget > px(0.), |row| {
                row.child(
                    button(
                        "titlebar-temporary",
                        Icon::new(gpui_kit::assets::IconName::MessageSquarePlus),
                        "Temporary chat",
                    )
                    .when(labels, |button| {
                        button.border_1().border_color(cx.theme().border)
                    })
                    .tooltip(temporary_hint)
                    .on_click(cx.listener(|main, _, window, cx| main.open_temporary(window, cx))),
                )
                .child(
                    button("titlebar-notes", Icon::new(IconName::FileText), "Notes")
                        .tooltip(notes_hint)
                        .on_click(
                            cx.listener(|main, _, window, cx| main.open_notes(None, window, cx)),
                        ),
                )
                .child(self.session_board_button(cx))
                .child(div().mx(px(4.)).w(px(1.)).h(px(16.)).bg(cx.theme().border))
            })
            .child(self.split_button(cx))
            .into_any_element()
    }

    pub(in crate::app) fn conversation_tabs(
        &self,
        width: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        // Leave space for the sidebar toggle, new tab and menu buttons,
        // window controls and a draggable section of the title bar.
        let available =
            (self.tab_strip_width(width, cx) - self.shortcut_width(width, cx)).max(px(68.));
        let count = self.tabs.inactive.len() + 1;
        let mut slots = 1;
        let mut remaining = available - TAB_MIN_WIDTH;
        while slots < count && remaining >= TAB_MIN_WIDTH {
            remaining -= TAB_MIN_WIDTH;
            slots += 1;
        }
        // Account for the count on the menu before choosing the visible range.
        let available = if slots < count {
            if slots > 1 && remaining < px(26.) {
                slots -= 1;
            }
            (available - px(26.)).max(px(68.))
        } else {
            available
        };
        let pinned = self.pinned_tab_count();
        let leading_pins = if self.tab.pinned {
            0
        } else {
            pinned.min(slots - 1)
        };
        let remaining_slots = slots - leading_pins;
        let start_minimum = if leading_pins > 0 { pinned } else { 0 };
        let start = self
            .tabs
            .index
            .saturating_sub(remaining_slots / 2)
            .clamp(start_minimum, count - remaining_slots);
        let labels = self
            .open_tabs()
            .enumerate()
            .filter(|(index, _)| {
                *index < leading_pins || (start..start + remaining_slots).contains(index)
            })
            .map(|(i, tab)| self.render_tab(i, &self.tab_label(tab, cx), slots > 1, cx));

        h_flex()
            .min_w_0()
            .items_center()
            .h_full()
            .gap(px(3.))
            .child(
                h_flex()
                    .id("conversation-tabs")
                    .role(Role::TabList)
                    .aria_label("Open conversations")
                    .min_w_0()
                    .max_w(available)
                    .items_center()
                    .gap(TAB_GAP)
                    .h_full()
                    .children(labels),
            )
            .child(
                Button::new("new-conversation-tab")
                    .debug_selector(|| "new-conversation-tab".into())
                    .ghost()
                    .xsmall()
                    .size(px(24.))
                    .p_0()
                    .icon(IconName::Plus)
                    .tooltip(if cfg!(target_os = "macos") {
                        "New tab (⌘T)"
                    } else {
                        "New tab (Ctrl+T)"
                    })
                    .accessibility_label("New conversation tab")
                    .accessibility_id("new-conversation-tab")
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.on_tab_action(TabAction::New, window, cx);
                    })),
            )
            .child(TabMenu {
                view: cx.entity(),
                hidden: count - slots,
            })
            .into_any_element()
    }

    fn render_tab(
        &self,
        index: usize,
        label: &TabLabel,
        multiple: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let key = label.key;
        let selected = self.tabs.index == index;
        let theme = cx.theme();

        let mut tooltip = label.accessible_title();
        if let Some(model) = &label.model {
            tooltip.push_str(" · ");
            tooltip.push_str(&model.model.0);
        }
        let row = h_flex()
            .id(("conversation-tab", key))
            .debug_selector(move || format!("conversation-tab-{index}"))
            .role(Role::Tab)
            .aria_selected(selected)
            .aria_label(tooltip.clone())
            .max_w(px(224.))
            .min_w(if multiple {
                TAB_MIN_WIDTH - TAB_GAP
            } else {
                px(0.)
            })
            .h(px(32.))
            .items_center()
            .rounded(px(7.))
            .border_1()
            .border_color(theme.transparent)
            .pl(px(9.))
            .pr(px(3.))
            .gap(px(5.))
            .cursor_pointer()
            .text_size(px(13.))
            .text_color(theme.tab_foreground)
            .when(selected, |tab| {
                tab.text_color(theme.tab_active_foreground).font_medium()
            })
            .on_click(cx.listener(move |main, _, window, cx| {
                main.start_navigation(Navigation::SelectTab(key), window, cx);
            }))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |main, _, window, cx| {
                    cx.stop_propagation();
                    main.start_navigation(Navigation::CloseTab(key), window, cx);
                }),
            )
            .child(label.indicators(index, selected, cx))
            .child(
                div()
                    .id(("conversation-tab-label", key))
                    .flex_initial()
                    .flex_grow(1.)
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                    .child(label.title.clone()),
            )
            .child(
                Button::new(("close-conversation-tab", key))
                    .debug_selector(move || format!("close-conversation-tab-{index}"))
                    .ghost()
                    .xsmall()
                    .size(px(20.))
                    .p_0()
                    .icon(IconName::Close)
                    .text_color(theme.muted_foreground)
                    .tooltip("Close tab")
                    .accessibility_label(format!("Close tab, {}", label.title))
                    .accessibility_id(format!("close-conversation-tab-{index}"))
                    .on_click(cx.listener(move |main, _, window, cx| {
                        cx.stop_propagation();
                        main.start_navigation(Navigation::CloseTab(key), window, cx);
                    })),
            );
        super::face::TabFace { key, selected, row }.into_any_element()
    }

    pub(in crate::app) fn set_activity_view(&self, mode: ActivityView, cx: &mut Context<'_, Self>) {
        self.tab
            .conversation
            .update(cx, |chat, cx| chat.set_activity_view(mode, cx));
    }

    fn saved_chat_actions(
        &self,
        mut menu: PopupMenu,
        view: &Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> PopupMenu {
        if let Some(id) = self.tab.id {
            let archived = self.sidebar.read(cx).is_archived(id);
            let archive_blocked = self.response_runs.blocks_deletion(id)
                || self.response_runs.has_unfinalized_for(Some(id));
            let find_label = if cfg!(target_os = "macos") {
                "Find in conversation…  ⌘F"
            } else {
                "Find in conversation…  Ctrl+F"
            };
            menu = menu
                .item(
                    PopupMenuItem::new("Export conversation…")
                        .icon(Icon::new(gpui_kit::assets::IconName::FileDown))
                        .on_click(window.listener_for(view, move |_, _, window, cx| {
                            cx.defer_in(window, move |main, window, cx| {
                                main.open_export(id, window, cx);
                            });
                        })),
                )
                .item(
                    PopupMenuItem::new(find_label)
                        .icon(Icon::new(IconName::Search))
                        .disabled(!self.can_edit_history())
                        .on_click(window.listener_for(view, move |_, _, window, cx| {
                            cx.defer_in(window, move |main, window, cx| {
                                main.on_thread_find_action(
                                    super::super::thread_find::FindInThread::Open,
                                    window,
                                    cx,
                                );
                            });
                        })),
                )
                .item(
                    PopupMenuItem::new(if archived {
                        "Restore conversation"
                    } else {
                        "Archive conversation"
                    })
                    .icon(Icon::new(if archived {
                        gpui_kit::assets::IconName::ArchiveRestore
                    } else {
                        gpui_kit::assets::IconName::Archive
                    }))
                    .disabled(!self.can_edit_history() || (!archived && archive_blocked))
                    .on_click(window.listener_for(
                        view,
                        move |main, _, window, cx| {
                            main.set_conversation_archived(id, !archived, window, cx);
                        },
                    )),
                );
        }
        menu
    }

    fn tab_menu(
        view: Entity<Self>,
        hidden: usize,
        focus: &FocusHandle,
        compact: bool,
    ) -> AnyElement {
        let hint = super::face::menu_hint(hidden, compact);
        Button::new("conversation-tab-menu")
            .debug_selector(|| "conversation-tab-menu".into())
            .ghost()
            .xsmall()
            .h(px(24.))
            .w(px(if hidden > 0 { 50. } else { 24. }))
            .p_0()
            .child(
                h_flex()
                    .gap(px(3.))
                    .items_center()
                    .when(hidden > 0, |row| {
                        row.child(
                            div()
                                .id("tab-overflow-count")
                                .debug_selector(move || format!("tab-overflow-{hidden}"))
                                .text_size(px(11.))
                                .child(if hidden > 99 {
                                    "99+".into()
                                } else {
                                    format!("+{hidden}")
                                }),
                        )
                    })
                    .child(Icon::new(IconName::ChevronDown).xsmall()),
            )
            .accessibility_label(format!("{hint}, conversation actions"))
            .tooltip(hint)
            .accessibility_id("conversation-tab-menu")
            .track_focus(focus)
            .dropdown_menu(move |mut menu, window, cx| {
                let main = view.read(cx);
                menu = menu.scrollable(true);
                for tab in main.open_tabs() {
                    let key = tab.key();
                    let label = main.tab_label(tab, cx);
                    menu = menu.item(
                        PopupMenuItem::new(label.accessible_title())
                            .checked(key == main.tab.key())
                            .on_click(window.listener_for(&view, move |main, _, window, cx| {
                                main.start_navigation(Navigation::SelectTab(key), window, cx);
                            })),
                    );
                }
                menu = menu.item(PopupMenuItem::separator());
                if main.has_question_list(cx) {
                    let target = view.clone();
                    menu = menu.submenu(
                        "Questions on this page",
                        window,
                        cx,
                        move |menu, window, cx| Self::question_menu(&target, menu, window, cx),
                    );
                }
                let main = view.read(cx);
                menu = main.saved_chat_actions(menu, &view, window, cx);
                for action in Self::tab_order_menu_items(main, &view, window) {
                    menu = menu.item(action);
                }
                menu = Self::compact_navigation(menu, &view, window);
                let nothing_to_reopen = main.tabs.closed.is_empty();
                let current = main.tab.conversation.read(cx).activity_view();
                let target = view.clone();
                menu.submenu("Activity view", window, cx, move |mut menu, window, _| {
                    for mode in ActivityView::ALL {
                        menu = menu.item(
                            PopupMenuItem::new(mode.label())
                                .checked(current == mode)
                                .on_click(window.listener_for(&target, move |main, _, _, cx| {
                                    main.set_activity_view(mode, cx);
                                })),
                        );
                    }
                    menu
                })
                .item(
                    PopupMenuItem::new("Reopen closed tab")
                        .disabled(nothing_to_reopen)
                        .on_click(window.listener_for(&view, |main, _, window, cx| {
                            main.on_tab_action(TabAction::Reopen, window, cx);
                        })),
                )
                .item(
                    PopupMenuItem::new("Review inbox")
                        .icon(Icon::new(gpui_kit::assets::IconName::Inbox))
                        .on_click(window.listener_for(&view, |_, _, window, cx| {
                            cx.defer_in(window, Self::open_review_inbox);
                        })),
                )
                .item(Self::session_board_menu_item(&view, window))
                .item(Self::notes_menu_item(&view, window))
                .item(Self::temporary_menu_item(&view, window))
            })
            .into_any_element()
    }

    fn session_board_button(&self, cx: &Context<'_, Self>) -> Button {
        let shortcut = if cfg!(target_os = "macos") {
            "⌥⌘B"
        } else {
            "Ctrl+Alt+B"
        };
        let attention = self.has_attention();
        let label = if attention {
            "Session board, decisions pending"
        } else {
            "Session board"
        };
        Button::new("titlebar-session-board")
            .debug_selector(|| "titlebar-session-board".into())
            .ghost()
            .small()
            .size(px(30.))
            .p_0()
            .icon(Icon::new(Glyph::Layers))
            .accessibility_label(label)
            .tooltip(format!("{label} ({shortcut})"))
            .when(attention, |button| button.text_color(cx.theme().warning))
            .on_click(cx.listener(|main, _, window, cx| main.open_session_board(false, window, cx)))
    }

    fn compact_navigation(menu: PopupMenu, view: &Entity<Self>, window: &Window) -> PopupMenu {
        if window.viewport_size().width >= Self::SIDEBAR_MIN_WIDTH {
            return menu;
        }
        menu.item(
            PopupMenuItem::new("Search chats")
                .icon(Icon::new(Glyph::Search))
                .on_click(window.listener_for(view, |_, _, window, cx| {
                    cx.defer_in(window, Self::open_finder);
                })),
        )
        .item(
            PopupMenuItem::new("Account and settings")
                .icon(Icon::new(Glyph::Settings))
                .on_click(window.listener_for(view, |_, _, window, cx| {
                    cx.defer_in(window, |main, window, cx| main.open_setup(window, cx));
                })),
        )
    }

    fn session_board_menu_item(view: &Entity<Self>, window: &Window) -> PopupMenuItem {
        PopupMenuItem::new("Session board")
            .icon(Icon::new(Glyph::Layers))
            .action(Box::new(TabAction::SessionBoard))
            .on_click(window.listener_for(view, |_, _, window, cx| {
                cx.defer_in(window, |main, window, cx| {
                    main.open_session_board(false, window, cx);
                });
            }))
    }

    fn tab_order_menu_items(
        main: &Self,
        view: &Entity<Self>,
        window: &Window,
    ) -> [PopupMenuItem; 3] {
        let item = |label, action, disabled| {
            PopupMenuItem::new(label)
                .action(Box::new(action))
                .disabled(disabled)
                .on_click(window.listener_for(view, move |main, _, window, cx| {
                    main.on_tab_action(action, window, cx);
                }))
        };
        [
            item(
                if main.tab.pinned {
                    "Unpin tab"
                } else {
                    "Pin tab"
                },
                TabAction::TogglePin,
                false,
            )
            .icon(Icon::empty().path("icons/conversation-pin.svg")),
            item(
                "Move tab left",
                TabAction::MoveLeft,
                main.tab_move_destination(-1).is_none(),
            ),
            item(
                "Move tab right",
                TabAction::MoveRight,
                main.tab_move_destination(1).is_none(),
            ),
        ]
    }

    fn temporary_menu_item(view: &Entity<Self>, window: &Window) -> PopupMenuItem {
        PopupMenuItem::new("Temporary chat")
            .action(Box::new(temporary::TemporaryAction::Open))
            .on_click(window.listener_for(view, |_, _, window, cx| {
                cx.defer_in(window, Self::open_temporary);
            }))
    }

    fn notes_menu_item(view: &Entity<Self>, window: &Window) -> PopupMenuItem {
        PopupMenuItem::new("Working notes")
            .icon(Icon::new(IconName::FileText))
            .on_click(window.listener_for(view, |_, _, window, cx| {
                cx.defer_in(window, |main, window, cx| main.open_notes(None, window, cx));
            }))
    }
}
