use crate::components::{motion, visual};
use gpui_kit::{
    App, Div, IntoElement, RenderOnce, Stateful, StatefulInteractiveElement as _, Styled as _,
    Window, component::ActiveTheme as _, prelude::FluentBuilder as _,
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

#[test]
fn menu_hint_preserves_overflow_counts_and_names_compact_navigation() {
    assert_eq!(menu_hint(0, false), "All tabs");
    assert_eq!(menu_hint(1, false), "All tabs · 1 hidden tab");
    assert_eq!(
        menu_hint(2, true),
        "All tabs · 2 hidden tabs · Search chats and account settings"
    );
}
