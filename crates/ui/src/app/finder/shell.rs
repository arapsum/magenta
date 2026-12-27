use super::*;
use crate::components::visual::FloatingSurface as _;
use gpui_kit::assets::IconName as Glyph;

impl FinderScope {
    pub(super) const fn placeholder(self) -> &'static str {
        match self {
            Self::Chats => "Search titles and messages…",
            Self::Projects => "Find by name, group or path…",
            Self::Bookmarks => "Search bookmarked messages…",
            Self::Files => "Search paths or jump to file:line…",
            Self::Code => "Search file contents…",
            Self::Actions => "Search actions and shortcuts…",
            Self::Tabs => "Search titles, projects and drafts…",
        }
    }
}

pub(super) fn keycap(label: &'static str, cx: &gpui_kit::App) -> gpui_kit::Div {
    h_flex()
        .h(px(20.))
        .min_w(px(22.))
        .flex_none()
        .items_center()
        .justify_center()
        .px(px(5.))
        .rounded(px(4.))
        .border_1()
        .border_color(cx.theme().border)
        .bg(cx.theme().background.opacity(0.8))
        .text_color(cx.theme().secondary_foreground)
        .text_size(px(11.))
        .child(label)
}

impl MainView {
    fn finder_scopes(&self, width: gpui_kit::Pixels, cx: &Context<'_, Self>) -> gpui_kit::Div {
        let compact = width < px(576.);
        h_flex()
            .flex_none()
            .items_center()
            .px(px(10.))
            .pb(px(9.))
            .gap(px(4.))
            .border_b_1()
            .border_color(cx.theme().border)
            .children(
                [
                    (
                        FinderScope::Chats,
                        "finder-chats",
                        "Chats",
                        Glyph::MessageSquare,
                    ),
                    (FinderScope::Tabs, "finder-tabs", "Tabs", Glyph::AppWindow),
                    (
                        FinderScope::Projects,
                        "finder-projects",
                        "Projects",
                        Glyph::Folder,
                    ),
                    (FinderScope::Files, "finder-files", "Files", Glyph::Files),
                    (
                        FinderScope::Bookmarks,
                        "finder-bookmarks",
                        "Bookmarks",
                        Glyph::Star,
                    ),
                    (
                        FinderScope::Actions,
                        "finder-actions",
                        "Actions",
                        Glyph::Command,
                    ),
                ]
                .into_iter()
                .filter(|(scope, ..)| match scope {
                    FinderScope::Files => {
                        matches!(self.finder_scope, FinderScope::Files | FinderScope::Code)
                            || self.finder_project(cx).is_some()
                    }
                    FinderScope::Projects => {
                        self.projects.is_some() || self.finder_scope == FinderScope::Projects
                    }
                    _ => true,
                })
                .map(|(scope, id, label, icon)| {
                    let active = scope == self.finder_scope
                        || (scope == FinderScope::Files && self.finder_scope == FinderScope::Code);
                    let labeled = !compact || (active && width >= px(322.));
                    Button::new(id)
                        .debug_selector(move || id.into())
                        .ghost()
                        .small()
                        .h(px(29.))
                        .rounded(px(6.))
                        .accessibility_label(label)
                        .tooltip(scope.placeholder().trim_end_matches('…'))
                        .selected(active)
                        .when(active, |button| {
                            button
                                .bg(cx.theme().sidebar_accent)
                                .text_color(cx.theme().foreground)
                        })
                        .when(!active, |button| {
                            button.text_color(cx.theme().muted_foreground)
                        })
                        .when(!labeled, |button| button.w(px(33.)).p_0())
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(6.))
                                .child(
                                    Icon::new(icon)
                                        .size(px(14.))
                                        .when(active, |icon| icon.text_color(cx.theme().magenta)),
                                )
                                .when(labeled, |row| {
                                    row.child(div().text_size(px(12.)).child(label))
                                }),
                        )
                        .on_click(cx.listener(move |main, _, window, cx| {
                            main.switch_finder_scope(scope, window, cx);
                        }))
                }),
            )
    }

    fn finder_footer(
        &self,
        count: usize,
        beside: bool,
        width: gpui_kit::Pixels,
        cx: &gpui_kit::App,
    ) -> gpui_kit::Div {
        let searching = matches!(
            self.finder_search_status,
            FinderSearchStatus::Searching | FinderSearchStatus::Invalid(_)
        );
        let saved = self.finder_saved.open;
        let projects = self.finder_scope == FinderScope::Projects && count > 0;
        let chats = self.offers_new_chat(cx);
        let new_chat = chats && self.finder_selected == count;
        let action = if saved {
            "Run search"
        } else if new_chat {
            "New chat"
        } else if self.finder_scope == FinderScope::Actions {
            "Run"
        } else {
            "Open"
        };
        let hint = |key, label: &'static str| {
            h_flex()
                .items_center()
                .gap(px(5.))
                .child(keycap(key, cx))
                .child(label)
        };
        h_flex()
            .h(px(40.))
            .flex_none()
            .px(px(13.))
            .gap(px(14.))
            .items_center()
            .border_t_1()
            .border_color(cx.theme().border)
            .rounded_b(px(13.))
            .bg(cx.theme().secondary)
            .text_size(px(11.))
            .text_color(cx.theme().muted_foreground)
            .when(count > 0 && width >= px(395.), |row| {
                row.child(if saved {
                    format!("{count} saved")
                } else if count == 1 {
                    "1 result".to_owned()
                } else {
                    format!("{count} results")
                })
            })
            .child(div().flex_1())
            .when(
                !searching
                    && count + usize::from(chats) > 1
                    && (!(beside || projects) || width >= px(480.)),
                |row| row.child(hint("↑ ↓", "Navigate")),
            )
            .when(projects && width >= px(313.), |row| {
                row.child(hint(
                    if cfg!(target_os = "macos") {
                        "⌥ ↵"
                    } else {
                        "Alt ↵"
                    },
                    "Search chats",
                ))
            })
            .when(beside && width >= px(313.), |row| {
                row.child(hint(
                    if cfg!(target_os = "macos") {
                        "⌥ ↵"
                    } else {
                        "Alt ↵"
                    },
                    "Open beside",
                ))
            })
            .when(
                !searching && (new_chat || self.finder_selected < count),
                |row| row.child(hint("↵", action)),
            )
    }

    fn finder_header(&self, width: gpui_kit::Pixels, cx: &Context<'_, Self>) -> gpui_kit::Div {
        let input = if self.finder_scope == FinderScope::Code {
            self.code_query(cx)
        } else {
            Input::new(&self.finder_input)
                .appearance(false)
                .bordered(false)
                .cleanable(true)
                .h(px(40.))
                .w_full()
                .px(px(6.))
                .accessibility_id("conversation-finder-input")
                .aria_label(self.finder_scope.placeholder().trim_end_matches('…'))
                .prefix(
                    Icon::new(IconName::Search)
                        .size(px(17.))
                        .text_color(cx.theme().muted_foreground),
                )
                .into_any_element()
        };
        h_flex()
            .flex_none()
            .w_full()
            .items_center()
            .min_h(px(56.))
            .px(px(11.))
            .gap(px(4.))
            .child(div().flex_1().min_w_0().child(input))
            .when(self.finder_scope == FinderScope::Chats, |row| {
                row.child(self.saved_search_controls(width, cx))
                    .when(width >= px(480.), |row| {
                        row.child(
                            Button::new("finder-activity")
                                .ghost()
                                .small()
                                .icon(Icon::new(Glyph::ChartColumn))
                                .debug_selector(|| "finder-activity".into())
                                .accessibility_label("Activity history")
                                .tooltip("Activity history")
                                .on_click(cx.listener(|main, _, window, cx| {
                                    main.close_finder(window, cx);
                                    main.open_activity(activity::Scope::Insights, window, cx);
                                })),
                        )
                    })
            })
            .child(
                Button::new("close-finder")
                    .debug_selector(|| "close-finder".into())
                    .accessibility_label("Close search")
                    .ghost()
                    .small()
                    .p_0()
                    .child(keycap("Esc", cx))
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.on_finder_action(&FinderAction::Close, window, cx);
                    })),
            )
    }

    pub(super) fn finder_popover(
        &self,
        result_rows: AnyElement,
        count: usize,
        beside: bool,
        width: gpui_kit::Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        v_flex()
            .id("conversation-finder-dialog")
            .debug_selector(|| "finder-dialog".into())
            .key_context("ConversationFinder")
            .role(Role::Dialog)
            .aria_label(if self.finder_scope == FinderScope::Code {
                "Search in project"
            } else {
                "Search chats, tabs, projects, files, bookmarks and actions"
            })
            .w_full()
            .max_w(px(560.))
            .h(px(452.))
            .max_h_full()
            .floating_panel(cx)
            .when(
                width >= px(1050.) && self.finder_scope == FinderScope::Chats,
                |v| {
                    v.max_w_full()
                        .h_full()
                        .rounded_none()
                        .bg(cx.theme().background)
                },
            )
            .overflow_hidden()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.finder_header(width, cx))
            .child(self.finder_scopes(width, cx))
            .when(self.finder_scope == FinderScope::Chats, |dialog| {
                dialog
                    .when_some(self.finder_filter.workspace_root.as_ref(), |d, root| {
                        d.child(self.history_project_chip(root, cx))
                    })
                    .when(!self.finder_saved.open, |d| {
                        d.child(self.history_filters(width, cx))
                    })
                    .when(self.finder_saved.open, |d| {
                        d.child(
                            div()
                                .px(px(16.))
                                .pt(px(11.))
                                .pb(px(4.))
                                .text_size(px(12.))
                                .font_medium()
                                .text_color(cx.theme().muted_foreground)
                                .child("Saved searches"),
                        )
                    })
                    .when_some(self.finder_saved.error, |d, error| {
                        d.child(
                            div()
                                .id("saved-searches-error")
                                .role(Role::Alert)
                                .flex_none()
                                .px(px(16.))
                                .py(px(6.))
                                .text_size(px(12.))
                                .text_color(cx.theme().danger)
                                .child(error.to_string()),
                        )
                    })
            })
            .child(result_rows)
            .child(self.finder_footer(count, beside, width, cx))
            .track_focus(&self.finder_focus_handle)
            .focus_trap("conversation-finder-trap", &self.finder_focus_handle)
            .into_any_element()
    }
}
