use super::super::runs::RunIndicator;
use super::actions::TabAction;
use super::*;
use gpui_kit::component::{
    menu::{DropdownMenu as _, PopupMenu, PopupMenuItem},
    tooltip::Tooltip,
};
use gpui_kit::{App, Pixels, RenderOnce, assets::IconName as Glyph};

const FULL_BAR_WIDTH: Pixels = px(720.);

// A slot includes the gap after the tab.
const TAB_MIN_WIDTH: Pixels = px(124.);
const TAB_GAP: Pixels = px(4.);
const TAB_MENU_WIDTH: Pixels = px(24.);
// Let the count share the chevron's padding so a second draft still
// leaves room for the issue number in a compact title.
const TAB_COUNT_WIDTH: Pixels = px(14.);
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
                tab.child(crate::components::sidebar::activity_icon(activity, cx))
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
        let width = MainView::content_size(window).width;
        MainView::tab_menu(self.view, self.hidden, &focus, width)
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
                .and_then(|_| tab.conversation.read(cx).conversation_generation())
                .or_else(|| tab.composer.read(cx).selected_generation()),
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
    // Reserve GNOME buttons, plus/menu, and a drag target before fitting tabs.
    fn tab_strip_width(&self, width: Pixels, cx: &App) -> Pixels {
        let compact = width < FULL_BAR_WIDTH;
        let mut reserved = if self.fold_tab_actions(width) {
            px(186.)
        } else if compact {
            px(249.)
        } else {
            px(398.)
        };
        if width >= px(1060.) {
            reserved += px(230.);
            if !self.show_sidebar(width, cx)
                && (self.tab.composer.read(cx).workspace_root().is_some()
                    || self.finder_project(cx).is_some())
            {
                reserved += px(164.);
                if width >= px(1340.) {
                    reserved += px(186.);
                }
            }
        }
        if width >= px(1240.) {
            reserved += px(152.);
        }
        width - reserved
    }

    pub(in crate::app) fn titlebar_tools(
        &self,
        width: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let labels = width >= px(1060.);
        let temporary = if cfg!(target_os = "macos") {
            "Temporary chat (⌘⇧M)"
        } else {
            "Temporary chat (Ctrl+Shift+M)"
        };
        let view = cx.entity();
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .pr(px(9.))
            .when(labels && self.has_question_list(cx), |row| {
                row.child(Self::question_trigger(cx.entity()))
            })
            .when(
                !self.fold_tab_actions(width) && width < FULL_BAR_WIDTH,
                |row| row.child(self.split_button(cx)),
            )
            .when(width >= FULL_BAR_WIDTH, |row| {
                row.child(crate::components::tabbable_button(
                    Button::new("titlebar-temporary")
                        .debug_selector(|| "titlebar-temporary".into())
                        .ghost()
                        .small()
                        .h(px(33.))
                        .rounded(px(8.))
                        .icon(Icon::new(Glyph::Ghost).size(px(17.)))
                        .accessibility_label("Temporary chat")
                        .tooltip(temporary)
                        .when(labels, |b| {
                            b.label("Temporary chat")
                                .px(px(11.))
                                .bg(cx.theme().button)
                                .shadow(crate::components::visual::elevation(
                                    crate::components::visual::Elevation::Control,
                                    cx,
                                ))
                        })
                        .on_click(cx.listener(|main, _, w, cx| main.open_temporary(w, cx))),
                    true,
                ))
                .child(crate::components::tabbable_button(
                    Button::new("titlebar-bookmarks")
                        .debug_selector(|| "titlebar-bookmarks".into())
                        .ghost()
                        .size(px(32.))
                        .p_0()
                        .icon(Icon::new(Glyph::Bookmark).size(px(18.)))
                        .accessibility_label("Message bookmarks")
                        .tooltip("Message bookmarks")
                        .on_click(cx.listener(|m, _, w, cx| {
                            m.on_finder_action(&FinderAction::Bookmarks, w, cx);
                        })),
                    true,
                ))
                .child(
                    Button::new("titlebar-more")
                        .debug_selector(|| "titlebar-more".into())
                        .ghost()
                        .size(px(32.))
                        .p_0()
                        .icon(IconName::Ellipsis)
                        .accessibility_label("More conversation actions")
                        .tooltip("More conversation actions")
                        .dropdown_menu(move |menu, window, cx| {
                            let main = view.read(cx);
                            menu.item(Self::notes_menu_item(&view, window))
                                .item(main.split_menu_item(&view, window, cx))
                                .item(Self::session_board_menu_item(&view, window))
                        }),
                )
                .child(div().ml(px(7.)).w(px(1.)).h(px(20.)).bg(cx.theme().border))
            })
            .into_any_element()
    }

    pub(in crate::app) fn new_tab_button(cx: &Context<'_, Self>) -> Button {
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
            }))
    }
    pub(in crate::app) fn conversation_tabs(
        &self,
        width: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        // Leave space for the sidebar toggle, new tab and menu buttons,
        // window controls and a draggable section of the title bar.
        let available = self.tab_strip_width(width, cx).max(px(68.));
        let count = self.tabs.inactive.len() + 1;
        let mut slots = 1;
        let mut remaining = available - TAB_MIN_WIDTH;
        while slots < count && remaining >= TAB_MIN_WIDTH {
            remaining -= TAB_MIN_WIDTH;
            slots += 1;
        }
        // Account for the count on the menu before choosing the visible range.
        let available = if slots < count && width >= px(360.) {
            if slots > 1 && remaining < TAB_COUNT_WIDTH {
                slots -= 1;
            }
            (available - TAB_COUNT_WIDTH).max(px(68.))
        } else {
            available
        };
        // The branch can take space away as the window grows. Keep
        // typography tied to the bar layout, not the remaining pixels.
        let roomy = count == 1 && width >= FULL_BAR_WIDTH;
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
            .map(|(i, tab)| {
                self.render_tab(
                    i,
                    &self.tab_label(tab, cx),
                    slots > 1,
                    self.fold_tab_actions(width),
                    cx,
                )
            });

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
                    .text_size(px(if roomy { 17. } else { 14. }))
                    .min_w_0()
                    .max_w(available)
                    .items_center()
                    .gap(TAB_GAP)
                    .h_full()
                    .children(labels),
            )
            .when(!self.fold_tab_actions(width), |v| {
                v.child(Self::new_tab_button(cx))
            })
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
        folded: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let key = label.key;
        let selected = self.tabs.index == index;
        let theme = cx.theme();
        let single = self.tabs.inactive.is_empty();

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
            .max_w(px(if single { 390. } else { 232. }))
            .min_w(if multiple {
                TAB_MIN_WIDTH - TAB_GAP
            } else {
                px(0.)
            })
            .h(px(35.))
            .items_center()
            .rounded(px(7.))
            .border_1()
            .border_color(theme.transparent)
            .pl(px(9.))
            .pr(px(3.))
            .gap(px(5.))
            .cursor_pointer()
            .text_color(theme.tab_foreground)
            .when(selected, |tab| {
                tab.text_color(theme.tab_active_foreground).font_semibold()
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
                    .debug_selector(move || format!("conversation-tab-label-{index}"))
                    .flex_initial()
                    .flex_grow(1.)
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
                    .child(label.title.clone()),
            )
            .when(!folded, |row| {
                row.child(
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
                )
            });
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

    fn bookmarks_item(view: &Entity<Self>, window: &Window) -> PopupMenuItem {
        PopupMenuItem::new("Message bookmarks")
            .icon(Icon::new(Glyph::Bookmark))
            .on_click(window.listener_for(view, |_, _, w, cx| {
                cx.defer_in(w, |m, w, cx| {
                    m.on_finder_action(&FinderAction::Bookmarks, w, cx);
                });
            }))
    }

    fn tab_menu(
        view: Entity<Self>,
        hidden: usize,
        focus: &FocusHandle,
        width: Pixels,
    ) -> AnyElement {
        let compact = width < Self::SIDEBAR_MIN_WIDTH;
        let show_count = hidden > 0 && width >= px(360.);
        let hint = super::face::menu_hint(hidden, compact);
        Button::new("conversation-tab-menu")
            .debug_selector(|| "conversation-tab-menu".into())
            .ghost()
            .xsmall()
            .h(px(24.))
            .w(TAB_MENU_WIDTH + if show_count { TAB_COUNT_WIDTH } else { px(0.) })
            .p_0()
            .child(
                h_flex()
                    .gap(px(if hidden > 9 { 1. } else { 3. }))
                    .items_center()
                    .when(show_count, |row| {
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
                menu = main.compact_navigation(menu, &view, window, cx);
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
                .item(Self::bookmarks_item(&view, window))
            })
            .into_any_element()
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
