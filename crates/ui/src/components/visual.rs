use gpui_kit::component::{ActiveTheme as _, Icon, box_shadow, button::Button};
use gpui_kit::{
    App, FocusHandle, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Styled as _, Window, div, linear_color_stop, linear_gradient, px, rgb, rgba,
};

#[derive(IntoElement)]
pub struct TabbableButton {
    button: Button,
    enabled: bool,
    focus: Option<FocusHandle>,
}

pub const fn tabbable_button(button: Button, enabled: bool) -> TabbableButton {
    TabbableButton {
        button,
        enabled,
        focus: None,
    }
}

impl TabbableButton {
    pub fn with_focus(mut self, focus: Option<&FocusHandle>) -> Self {
        self.focus = focus.cloned();
        self
    }
}

impl RenderOnce for TabbableButton {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = self.focus.unwrap_or_else(|| {
            let id = self
                .button
                .interactivity()
                .element_id
                .clone()
                .expect("a button has an element ID");
            window
                .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        // GPUI uses the tracked handle directly, so set the tab stop on it.
        self.button.track_focus(&focus.tab_stop(self.enabled))
    }
}

pub fn brand_mark(size: f32) -> gpui_kit::AnyElement {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(size))
        .rounded(px(size * 0.27))
        .bg(linear_gradient(
            135.,
            linear_color_stop(rgb(0x8834_ed), 0.),
            linear_color_stop(rgb(0xf340_87), 0.82),
        ))
        .text_color(rgb(0xff_ff_ff))
        .child(
            Icon::empty()
                .path("icons/magenta.svg")
                .size(px(size * 0.78)),
        )
        .into_any_element()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceLevel {
    Recessed,
    Raised,
    Floating,
}

pub fn surface(level: SurfaceLevel, cx: &App) -> Hsla {
    if !cx.theme().is_dark() {
        return match level {
            SurfaceLevel::Recessed => cx.theme().muted,
            SurfaceLevel::Raised => cx.theme().secondary,
            SurfaceLevel::Floating => cx.theme().popover,
        };
    }

    match level {
        SurfaceLevel::Recessed => cx.theme().background,
        SurfaceLevel::Raised => cx.theme().secondary,
        SurfaceLevel::Floating => cx.theme().popover,
    }
}

pub fn floating_shadow(cx: &App) -> Vec<gpui_kit::BoxShadow> {
    let dark = cx.theme().is_dark();
    vec![
        box_shadow(
            0.,
            12.,
            32.,
            -12.,
            rgba(0x0000_00ff)
                .opacity(if dark { 0.32 } else { 0.08 })
                .into(),
        ),
        box_shadow(
            0.,
            2.,
            6.,
            -2.,
            rgba(0x0000_00ff)
                .opacity(if dark { 0.24 } else { 0.04 })
                .into(),
        ),
    ]
}
