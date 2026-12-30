use gpui_kit::component::{
    ActiveTheme as _, Icon, box_shadow,
    button::{Button, ButtonVariants as _},
    v_flex,
};
use gpui_kit::{
    App, FocusHandle, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    Styled as _, Window, div, linear_color_stop, linear_gradient, px,
};

/// GPUI positions popovers inside this frame. Floating Linux windows reserve
/// part of the viewport for shadows, except along tiled edges.
pub fn content_bounds(window: &Window) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    let insets = gpui_kit::component::window_paddings(window);
    let size = window.viewport_size();
    gpui_kit::Bounds::from_corners(
        gpui_kit::point(insets.left, insets.top),
        gpui_kit::point(size.width - insets.right, size.height - insets.bottom),
    )
}

#[derive(IntoElement)]
pub struct TabbableButton {
    button: Button,
    enabled: bool,
    focus: Option<FocusHandle>,
    raised: bool,
}

pub const fn tabbable_button(button: Button, enabled: bool) -> TabbableButton {
    TabbableButton {
        button,
        enabled,
        focus: None,
        raised: false,
    }
}

impl TabbableButton {
    pub const fn raised(mut self, raised: bool) -> Self {
        self.raised = raised;
        self
    }

    pub fn with_focus(mut self, focus: Option<&FocusHandle>) -> Self {
        self.focus = focus.cloned();
        self
    }
}

impl RenderOnce for TabbableButton {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self
            .button
            .interactivity()
            .element_id
            .clone()
            .expect("a button has an element ID");
        if self.enabled && self.raised {
            self.button = raised_action(self.button, id.clone(), window, cx);
        }
        let focus = self.focus.unwrap_or_else(|| {
            window
                .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        });
        // GPUI uses the tracked handle directly, so set the tab stop on it.
        self.button.track_focus(&focus.tab_stop(self.enabled))
    }
}

/// Native buttons still own activation, focus and the pressed colour.
fn raised_action(
    button: Button,
    id: gpui_kit::ElementId,
    window: &mut Window,
    cx: &mut App,
) -> Button {
    use super::motion;
    use gpui_kit::MouseButton;

    let key = gpui_kit::ElementId::NamedChild(id.into(), "press".into());
    let held = window.use_keyed_state(key.clone(), cx, |_, _| false);
    let amount = motion::phase((key, "depth"), *held.read(cx), motion::PRESS, window, cx);
    let mut shadows = elevation(Elevation::Control, cx);
    if amount > 0. && !shadows.is_empty() {
        for shadow in &mut shadows {
            shadow.color = shadow.color.opacity(1. - amount);
        }
        shadows.push(box_shadow(0., 1., 3., 0., Hsla::black().opacity(amount * 0.20)).inset());
    }
    let set = move |down, cx: &mut App| {
        if *held.read(cx) != down {
            held.update(cx, |current, cx| {
                *current = down;
                cx.notify();
            });
        }
    };
    let press = set.clone();
    let release = set.clone();
    button
        .shadow(shadows)
        .on_mouse_down(MouseButton::Left, move |_, _, cx| press(true, cx))
        .on_mouse_up(MouseButton::Left, move |_, _, cx| release(false, cx))
        .on_mouse_up_out(MouseButton::Left, move |_, _, cx| set(false, cx))
}

pub fn brand_mark(size: f32) -> gpui_kit::AnyElement {
    Icon::empty()
        .path("icons/slashes.svg")
        .size(px(size))
        .into_any_element()
}

pub fn inset(cx: &App) -> Vec<gpui_kit::BoxShadow> {
    if !cx.theme().shadow {
        return Vec::new();
    }
    let shade = if cx.theme().is_dark() { 0.56 } else { 0.16 };
    vec![box_shadow(0., 2., 4., 0., Hsla::black().opacity(shade)).inset()]
}

pub fn decision(cx: &App) -> gpui_kit::Div {
    v_flex()
        .rounded(px(16.))
        .bg(cx.theme().popover)
        .shadow(elevation(Elevation::Composer, cx))
}
pub fn composer_surface(focus: f32, cx: &App) -> gpui_kit::Div {
    let theme = cx.theme();
    let paper = surface(SurfaceLevel::Composer, cx);
    let (top, bottom) = if theme.is_dark() {
        (paper.blend(Hsla::white().opacity(0.022)), paper)
    } else {
        (paper, paper.blend(theme.secondary.opacity(0.24)))
    };
    let mut shadows = elevation(Elevation::Composer, cx);
    if focus > 0. {
        shadows.push(box_shadow(0., 0., 0., 2., theme.ring.opacity(0.1 * focus)));
    }
    v_flex()
        .w_full()
        .gap(px(8.))
        .py(px(10.))
        .px(px(11.))
        .rounded(px(12.))
        .border_1()
        .border_color(theme.input.blend(theme.ring.opacity(0.90 * focus)))
        .bg(linear_gradient(
            180.,
            linear_color_stop(top, 0.),
            linear_color_stop(bottom, 1.),
        ))
        .shadow(shadows)
}

pub fn send_button(button: Button, enabled: bool, cx: &App) -> Button {
    let button = if enabled {
        button.primary()
    } else {
        button
            .secondary()
            .bg(cx.theme().foreground.opacity(0.08))
            .text_color(cx.theme().muted_foreground)
    };
    button
        .size(px(38.))
        .p_0()
        .rounded(CONTROL_RADIUS)
        .icon(Icon::new(gpui_kit::assets::IconName::ArrowUp))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SurfaceLevel {
    Recessed,
    Base,
    Editor,
    Navigation,
    Raised,
    Composer,
    Floating,
}

/// A cool, low-contrast wash. Both endpoints are derived from the active
/// theme so the material also follows custom palettes and high-contrast ink.
pub fn canvas(cx: &App) -> gpui_kit::Background {
    let theme = cx.theme();
    let base = theme.background;
    let dark = theme.is_dark();
    let lavender = base.blend(theme.magenta.opacity(if dark { 0.018 } else { 0.035 }));
    let ice = base.blend(theme.cyan.opacity(if dark { 0.03 } else { 0.066 }));
    linear_gradient(
        153.,
        linear_color_stop(lavender, 0.),
        linear_color_stop(ice, 1.),
    )
}

pub fn surface(level: SurfaceLevel, cx: &App) -> Hsla {
    let theme = cx.theme();
    match level {
        SurfaceLevel::Recessed => theme.tab_bar_segmented,
        SurfaceLevel::Base => theme.background,
        SurfaceLevel::Editor => theme
            .highlight_theme
            .style
            .editor_background
            .unwrap_or(theme.background),
        SurfaceLevel::Navigation => theme.sidebar,
        SurfaceLevel::Raised => theme.secondary,
        SurfaceLevel::Composer => theme.group_box,
        SurfaceLevel::Floating => theme.popover,
    }
}

/// Linux readers announce the group when keyboard focus enters its controls.
/// Give the group the same saved origin as the visible model heading.
pub fn reply(
    id: impl Into<gpui_kit::ElementId>,
    origin: &str,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    use gpui_kit::StatefulInteractiveElement as _;
    dialogue(id, false, cx).aria_label(format!("Reply from {origin}"))
}

/// Shared dialogue treatment. Auto margins fit short turns to their content
/// without measuring strings or assuming a particular font or pane width.
pub fn dialogue(
    id: impl Into<gpui_kit::ElementId>,
    user: bool,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    use gpui_kit::StatefulInteractiveElement as _;
    let theme = cx.theme();
    let base = if theme.is_dark() {
        theme.secondary
    } else {
        Hsla::white()
    };
    let fill = if user {
        base.blend(
            theme
                .magenta
                .opacity(if theme.is_dark() { 0.22 } else { 0.085 }),
        )
    } else {
        base
    };
    let bubble = v_flex()
        .min_w_0()
        .flex_none()
        .rounded(px(15.))
        .px(px(16.))
        .py(px(13.))
        .gap(px(10.))
        .id(id)
        .role(gpui_kit::Role::Group)
        .aria_label(if user { "You" } else { "Magenta" })
        .text_color(theme.foreground)
        .border_1()
        .border_color(fill.blend(theme.foreground.opacity(0.07)))
        .bg(fill)
        .shadow(elevation(Elevation::Bubble, cx));
    if user {
        bubble.ml_auto().max_w(gpui_kit::relative(0.78))
    } else {
        bubble.mr_auto().max_w_full()
    }
}

#[derive(Clone, Copy)]
pub enum Elevation {
    Bubble,
    Control,
    Composer,
    Floating,
}

/// Light falls from above. A fine top edge and a short contact shadow
/// anchor the surface even when there is little room for the penumbra.
pub fn elevation(level: Elevation, cx: &App) -> Vec<gpui_kit::BoxShadow> {
    let theme = cx.theme();
    if !theme.shadow {
        return Vec::new();
    }
    let dark = theme.is_dark();
    let ink = Hsla::black();
    let edge = box_shadow(
        0.,
        1.,
        0.,
        0.,
        Hsla::white().opacity(if dark { 0.19 } else { 0.65 }),
    )
    .inset();
    let contact = box_shadow(0., 2., 4., -1., ink.opacity(if dark { 0.56 } else { 0.17 }));
    let ambient = |y, blur, spread, opacity| box_shadow(0., y, blur, spread, ink.opacity(opacity));
    match level {
        Elevation::Control => vec![edge, contact],
        Elevation::Bubble => vec![
            edge,
            ambient(3., 8., -2., if dark { 0.28 } else { 0.10 }),
            ambient(1., 2., 0., if dark { 0.15 } else { 0.045 }),
        ],
        Elevation::Composer => vec![
            edge,
            ambient(7., 19., -6., if dark { 0.34 } else { 0.09 }),
            contact,
        ],
        Elevation::Floating => vec![
            edge,
            ambient(16., 42., -10., if dark { 0.48 } else { 0.19 }),
            ambient(4., 10., -3., if dark { 0.36 } else { 0.10 }),
        ],
    }
}

pub const CONTROL_RADIUS: gpui_kit::Pixels = px(7.);
pub const LABEL_SIZE: gpui_kit::Pixels = px(13.);
pub const CAPTION_SIZE: gpui_kit::Pixels = px(11.);
pub const TOOL_ICON: gpui_kit::Pixels = px(15.);
pub const CONTROL_GAP: gpui_kit::Pixels = px(6.);

/// Reading type follows the configured interface font and size.
pub fn body_size(cx: &App) -> gpui_kit::Pixels {
    crate::settings::reading_metrics(cx).0
}

pub fn body_leading(cx: &App) -> gpui_kit::Pixels {
    (body_size(cx) * crate::settings::reading_metrics(cx).1).round()
}

pub fn heading_size(level: u8, base: gpui_kit::Pixels) -> gpui_kit::Pixels {
    (base
        * match level {
            1 => 1.625,
            2 => 1.375,
            3 => 1.1875,
            4 => 1.0625,
            _ => 1.,
        })
    .round()
}

pub fn inline_highlight(cx: &App) -> gpui_kit::HighlightStyle {
    let theme = cx.theme();
    gpui_kit::HighlightStyle {
        color: Some(theme.accent_foreground),
        ..Default::default()
    }
}

pub fn quote_style(cx: &App) -> gpui_kit::StyleRefinement {
    gpui_kit::StyleRefinement::default()
        .pl(px(12.))
        .border_l_2()
        .border_color(cx.theme().magenta.opacity(0.55))
        .text_color(cx.theme().secondary_foreground)
}

pub fn well_shadow(cx: &App) -> Vec<gpui_kit::BoxShadow> {
    if !cx.theme().shadow {
        return Vec::new();
    }
    let strength = if cx.theme().is_dark() { 0.23 } else { 0.08 };
    vec![box_shadow(0., 1., 3., 0., Hsla::black().opacity(strength)).inset()]
}

/// Paint inside the existing row inset without moving its label or hit area.
pub fn selection_mark(cx: &App) -> gpui_kit::Div {
    div()
        .absolute()
        .left(px(1.))
        .top(px(7.))
        .bottom(px(7.))
        .w(px(2.))
        .rounded_full()
        .bg(cx.theme().magenta)
}

pub fn row_hover(selected: bool, cx: &App) -> Hsla {
    let theme = cx.theme();
    if selected {
        theme.sidebar_accent.blend(theme.magenta.opacity(0.07))
    } else {
        theme.list_hover
    }
}

/// Dialogs and transient menus share a material. Leave hit testing,
/// scrolling, focus trapping and sizing to the owning native control.
pub trait FloatingSurface: gpui_kit::Styled + Sized {
    fn floating_panel(self, cx: &App) -> Self {
        self.rounded(px(14.))
            .border_1()
            .border_color(cx.theme().input)
            .bg(surface(SurfaceLevel::Floating, cx))
            .shadow(elevation(Elevation::Floating, cx))
    }

    // GPUI clips child quads to a rectangle. Inset the header corners
    // by the frame's one-pixel border to keep the outer arc clean.
    fn panel_header(self, cx: &App) -> Self {
        self.rounded_t(px(13.))
            .bg(surface(SurfaceLevel::Raised, cx))
            .border_b_1()
            .border_color(cx.theme().border)
    }

    fn floating_menu(self, cx: &App) -> Self {
        self.floating_panel(cx).rounded(px(10.))
    }
}

impl<T: gpui_kit::Styled> FloatingSurface for T {}

pub fn empty_state(
    icon: gpui_kit::assets::IconName,
    title: &'static str,
    detail: &'static str,
    cx: &App,
) -> gpui_kit::Div {
    v_flex()
        .w_full()
        .items_center()
        .justify_center()
        .text_center()
        .gap(px(6.))
        .py(px(26.))
        .px(px(16.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(38.))
                .mb(px(4.))
                .rounded(px(11.))
                .bg(cx.theme().accent)
                .text_color(cx.theme().magenta)
                .child(Icon::new(icon).size(px(19.))),
        )
        .child(
            div()
                .text_size(px(15.))
                .text_color(cx.theme().foreground)
                .child(title),
        )
        .child(
            div()
                .max_w(px(345.))
                .text_size(px(13.))
                .line_height(px(19.))
                .text_color(cx.theme().muted_foreground)
                .child(detail),
        )
}

/// Allow a focused reading area to page without moving the draft caret.
pub fn page_scroll(event: &gpui_kit::KeyDownEvent, scroll: &gpui_kit::ScrollHandle, cx: &mut App) {
    if event.keystroke.modifiers.modified() {
        return;
    }
    let mut offset = scroll.offset();
    let page = (scroll.bounds().size.height - px(24.)).max(px(24.));
    let bottom = -scroll.max_offset().y;
    offset.y = match event.keystroke.key.as_str() {
        "pageup" => offset.y + page,
        "pagedown" => offset.y - page,
        "home" => px(0.),
        "end" => bottom,
        _ => return,
    }
    .clamp(bottom, px(0.));
    scroll.set_offset(offset);
    cx.stop_propagation();
}
