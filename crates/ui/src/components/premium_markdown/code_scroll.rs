//! Keep horizontal navigation and text selection on the same scroll surface.
use super::*;
use gpui_kit::{ScrollHandle, StatefulInteractiveElement as _};

#[derive(Default)]
pub(super) struct State {
    scroll: ScrollHandle,
    overflow: bool,
}

impl State {
    pub(super) fn for_block(id: u64, window: &mut Window, cx: &mut App) -> Entity<Self> {
        window.use_keyed_state(("code-scroll", id), cx, |_, _| Self::default())
    }
}

pub(super) fn render(
    state: Entity<State>,
    id: u64,
    offset: usize,
    content: gpui_kit::Div,
    annotation: Option<&(usize, String, String)>,
    cx: &App,
) -> impl IntoElement + use<> {
    let scroll = state.read(cx).scroll.clone();
    let overflow = state.read(cx).overflow;
    let keys = scroll.clone();
    let ring = cx.theme().ring;
    let block = div()
        .id(("reply-code", id))
        .debug_selector(move || format!("code-body-{offset}"))
        .w_full()
        .min_w_0()
        .relative()
        .flex()
        .track_scroll(&scroll)
        .overflow_x_scroll()
        .when(overflow || annotation.is_some(), |row| {
            let instructions = if overflow {
                "Code. Scroll with Left, Right, Home or End."
            } else {
                "Code."
            };
            let name = annotation.map_or_else(
                || gpui_kit::SharedString::from(instructions),
                |(line, title, text)| format!("{instructions} Line {line}. {title}. {text}").into(),
            );
            row.focusable()
                .tab_stop(true)
                .role(gpui_kit::Role::Group)
                .aria_label(name)
                .border_b_1()
                .border_color(ring.opacity(0.))
                .focus_visible(move |style| style.border_color(ring))
        })
        .when(overflow, |row| {
            row.on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let mut pos = keys.offset();
                let limit = -keys.max_offset().x;
                pos.x = match event.keystroke.key.as_str() {
                    "left" => pos.x + px(72.),
                    "right" => pos.x - px(72.),
                    "home" => px(0.),
                    "end" => limit,
                    _ => return,
                }
                .clamp(limit, px(0.));
                keys.set_offset(pos);
                window.refresh();
                cx.stop_propagation();
            })
        })
        .child(content)
        .on_prepaint(move |_, w, cx| {
            let over = state.read(cx).scroll.max_offset().x > px(1.);
            if over != overflow {
                state.update(cx, |s, _| s.overflow = over);
                w.request_animation_frame();
            }
        });
    v_flex()
        .w_full()
        // The scrollbar must stay fixed while the tracked child moves.
        .child(
            div()
                .id(("code-viewport", id))
                .relative()
                .min_w_0()
                .w_full()
                .child(block)
                .horizontal_scrollbar(&scroll),
        )
        .when(overflow, |row| {
            row.child(
                div()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .py(px(4.))
                    .px(px(12.))
                    .child("←  Scroll code  →"),
            )
        })
}
