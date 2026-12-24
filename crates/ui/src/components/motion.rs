//! Keyed colour and opacity transitions. The kit retargets from the sampled
//! value, stops requesting frames at rest and snaps for reduced motion.
use gpui_kit::{
    App, IntoElement, RenderOnce, Styled, Window,
    base::motion::{Presence, Transition, TransitionId, transition},
    component::{Icon, IconName},
};
use std::time::Duration;

pub const PRESS: Duration = Duration::from_millis(80);
pub const MENU: Duration = Duration::from_millis(140);
pub const DISCLOSURE: Duration = Duration::from_millis(170);
pub const DIALOG: Duration = Duration::from_millis(195);
pub const SIDEBAR: Duration = Duration::from_millis(210);
pub const FOCUS: Duration = Duration::from_millis(150);
pub const HOVER: Duration = Duration::from_millis(120);
pub const CONFIRMATION: Duration = Duration::from_millis(160);
pub const SELECTION: Duration = Duration::from_millis(165);

pub fn phase(
    id: impl Into<TransitionId>,
    active: bool,
    duration: Duration,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    transition(id, f32::from(active), Transition::new(duration), window, cx)
}

/// A short reveal for newly mounted content. Keep its final size and
/// hit targets from the first frame, including when inside a virtual list.
#[derive(IntoElement)]
pub struct Reveal<T: IntoElement + Styled + 'static> {
    pub id: gpui_kit::ElementId,
    pub duration: Duration,
    pub content: T,
}

impl<T: IntoElement + Styled + 'static> RenderOnce for Reveal<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let amount = Presence::new(self.id, true)
            .transition(Transition::new(self.duration))
            .sample(window, cx)
            .progress;
        self.content.opacity(amount.mul_add(0.24, 0.76))
    }
}

pub fn menu<T: IntoElement + Styled + 'static>(id: &'static str, content: T) -> Reveal<T> {
    Reveal {
        id: id.into(),
        duration: MENU,
        content,
    }
}

/// Scope the transition to the owning control's element ID.
#[derive(IntoElement)]
pub struct Disclosure {
    pub open: bool,
}

impl RenderOnce for Disclosure {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let amount = phase("disclosure", self.open, DISCLOSURE, window, cx);
        Icon::new(IconName::ChevronRight)
            .size(gpui_kit::px(12.))
            .rotate(gpui_kit::radians(amount * std::f32::consts::FRAC_PI_2))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{
        AppContext as _, Context, Render, TestAppContext, div, px, size, test::TestWindowExt as _,
    };

    #[derive(Default)]
    struct Sample {
        focused: bool,
        value: f32,
    }

    impl Render for Sample {
        fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            self.value = phase("focus", self.focused, FOCUS, window, cx);
            div().opacity(self.value)
        }
    }

    #[gpui_kit::test]
    fn paint_transitions_settle_and_snap_when_motion_is_reduced(cx: &mut TestAppContext) {
        cx.update(|cx| cx.set_reduce_motion(false));
        let window = cx.open_window(size(px(64.), px(64.)), |_, _| Sample::default());
        let sample = |cx: &mut TestAppContext, focused| {
            window
                .update(cx, |view, _, cx| {
                    view.focused = focused;
                    cx.notify();
                })
                .unwrap();
            // Consume callbacks requested by the preceding frame before
            // sampling the new paint. The test clock never does this for us.
            cx.update_window(window.into(), |_, window, cx| {
                window.simulate_next_frame(cx);
                window.render_frame(cx);
            })
            .unwrap();
            window.update(cx, |view, _, _| view.value).unwrap()
        };
        assert!(sample(cx, false) < f32::EPSILON);
        assert!(sample(cx, true) < f32::EPSILON);
        cx.executor().advance_clock(FOCUS / 2);
        let midway = sample(cx, true);
        assert!(midway > 0. && midway < 1.);
        cx.executor().advance_clock(FOCUS);
        assert!(sample(cx, true) > 1. - f32::EPSILON);
        cx.update(|cx| cx.set_reduce_motion(true));
        assert!(sample(cx, false) < f32::EPSILON);
        cx.run_until_parked();
        assert_eq!(
            window
                .update(cx, |_, window, cx| window.simulate_next_frame(cx))
                .unwrap(),
            0
        );
    }
}
