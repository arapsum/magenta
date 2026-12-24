//! Keyed colour and opacity transitions. The kit retargets from the sampled
//! value, stops requesting frames at rest and snaps for reduced motion.
use gpui_kit::{
    App, Window,
    base::motion::{Transition, TransitionId, transition},
};
use std::time::Duration;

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
