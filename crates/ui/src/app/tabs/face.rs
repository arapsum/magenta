use super::{MainView, TabAction};
use crate::components::{motion, visual};
use gpui_kit::{
    App, Div, IntoElement, RenderOnce, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window, component::ActiveTheme as _, prelude::FluentBuilder as _,
};
use gpui_kit::{
    Entity,
    assets::IconName as Glyph,
    component::{
        Icon,
        menu::{PopupMenu, PopupMenuItem},
    },
    px,
};

/// Only the paint changes. Tab labels, hit targets and the drag strip
/// adopt their new state immediately, even during rapid keyboard navigation.
#[derive(IntoElement)]
pub(super) struct TabFace {
    pub key: u64,
    pub selected: bool,
    pub row: Stateful<Div>,
}

impl RenderOnce for TabFace {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let key = ("tab-face", self.key);
        let hover = window.use_keyed_state(key, cx, |_, _| false);
        let over = motion::phase((key, "hover"), *hover.read(cx), motion::HOVER, window, cx);
        let amount = motion::phase(
            (key, "selected"),
            self.selected,
            motion::SELECTION,
            window,
            cx,
        );
        let theme = cx.theme();
        let base = theme
            .title_bar
            .blend(theme.foreground.opacity(0.055 * over));
        self.row
            .bg(base.blend(theme.tab_active.opacity(amount)))
            .border_color(theme.input.opacity(amount * 0.75))
            .when(self.selected, |row| {
                row.shadow(visual::elevation(visual::Elevation::Control, cx))
            })
            .active(|row| row.bg(theme.secondary_active))
            .on_hover(move |over, _, cx| {
                hover.update(cx, |hover, cx| {
                    *hover = *over;
                    cx.notify();
                });
            })
    }
}

pub(super) fn menu_hint(hidden: usize, compact: bool) -> String {
    let mut hint = match hidden {
        0 => "All tabs".to_owned(),
        1 => "All tabs · 1 hidden tab".to_owned(),
        n => format!("All tabs · {n} hidden tabs"),
    };
    if compact {
        hint.push_str(" · Search chats and account settings");
    }
    hint
}

impl MainView {
    pub(super) fn fold_tab_actions(&self, width: gpui_kit::Pixels) -> bool {
        width < px(360.) || (width < px(410.) && !self.tabs.inactive.is_empty())
    }
    pub(super) fn split_menu_item(
        &self,
        view: &Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> PopupMenuItem {
        PopupMenuItem::new(self.split_label())
            .icon(Icon::new(Glyph::Columns2))
            .action(Box::new(TabAction::Split))
            .disabled(!self.can_split_tabs(cx))
            .on_click(window.listener_for(view, |_, _, w, cx| {
                cx.defer_in(w, |m, w, cx| {
                    m.on_tab_action(TabAction::Split, w, cx);
                });
            }))
    }

    pub(super) fn compact_navigation(
        &self,
        menu: PopupMenu,
        view: &Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> PopupMenu {
        if Self::content_size(window).width >= Self::SIDEBAR_MIN_WIDTH {
            return menu;
        }
        let mut menu = menu;
        if self.fold_tab_actions(Self::content_size(window).width) {
            let command = |label: &'static str, action| {
                PopupMenuItem::new(label).on_click(window.listener_for(
                    view,
                    move |main, _, w, cx| {
                        main.on_tab_action(action, w, cx);
                    },
                ))
            };
            menu = menu
                .item(command("New tab", TabAction::New))
                .item(self.split_menu_item(view, window, cx))
                .item(command("Close tab", TabAction::Close));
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
}

#[test]
fn menu_hint_preserves_overflow_counts_and_names_compact_navigation() {
    assert_eq!(menu_hint(0, false), "All tabs");
    assert_eq!(menu_hint(1, false), "All tabs · 1 hidden tab");
    assert_eq!(
        menu_hint(2, true),
        "All tabs · 2 hidden tabs · Search chats and account settings"
    );
}
