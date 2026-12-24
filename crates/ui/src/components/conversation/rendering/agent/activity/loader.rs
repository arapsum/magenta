use gpui_kit::{Animation, AnimationExt as _};

use super::*;
use crate::components::conversation::format_elapsed;

pub(super) fn render(
    message_id: MessageId,
    label: String,
    progress: Option<&GenerationProgress>,
    cx: &App,
) -> AnyElement {
    let started_at = progress.map(|progress| progress.started_at);
    let accent = cx.theme().magenta;
    let foreground = cx.theme().muted_foreground;
    let mono = cx.theme().mono_font_family.clone();
    let row = h_flex()
        .id(("assistant-progress", message_id.0))
        .debug_selector(|| "assistant-grid-loader".to_owned())
        .min_w_0()
        .items_center()
        .gap(px(9.));
    let content = move |row: gpui_kit::Stateful<gpui_kit::Div>, phase: Option<f32>| {
        row.child(grid(phase, accent))
            .child(
                div()
                    .id("assistant-progress-status")
                    .role(gpui_kit::Role::Status)
                    .aria_label(label.clone())
                    .text_size(px(13.))
                    .text_color(foreground)
                    .child(label.clone()),
            )
            .when_some(started_at, |row, started_at| {
                let elapsed = started_at.elapsed();
                let elapsed = if phase.is_some() {
                    format_timer(elapsed)
                } else {
                    format_elapsed(elapsed)
                };
                row.child(
                    div()
                        .min_w(px(46.))
                        .font_family(mono.clone())
                        .text_size(px(11.))
                        .text_color(foreground)
                        .child(elapsed),
                )
            })
    };
    if cx.reduce_motion() {
        content(row, None).into_any_element()
    } else {
        row.with_animation(
            ("assistant-grid-loader", message_id.0),
            Animation::new(Duration::from_millis(1_350))
                .repeat()
                .with_max_fps(20.),
            move |row, phase| content(row, Some(phase)),
        )
        .into_any_element()
    }
}

fn grid(phase: Option<f32>, foreground: gpui_kit::Hsla) -> AnyElement {
    let mut grid = v_flex()
        .id("assistant-progress-grid")
        .debug_selector(move || {
            if phase.is_some() {
                "assistant-animated-indicator".into()
            } else {
                "assistant-static-indicator".into()
            }
        })
        .flex_none()
        .gap(px(2.))
        .size(px(13.));
    for row in 0_u8..3 {
        let mut line = h_flex().flex_none().gap(px(2.));
        for column in 0_u8..3 {
            // A soft wave crosses the nine pixels diagonally, like the reference.
            let opacity = phase.map_or(0.72, |phase| {
                let offset = f32::from(row + column * 2) / 9.;
                let wave = ((phase - offset) * std::f32::consts::TAU)
                    .cos()
                    .mul_add(0.5, 0.5);
                wave.mul_add(0.76, 0.18)
            });
            line = line.child(
                div()
                    .flex_none()
                    .size(px(3.))
                    .rounded(px(0.5))
                    .bg(foreground.opacity(opacity)),
            );
        }
        grid = grid.child(line);
    }
    grid.into_any_element()
}

pub(super) fn format_timer(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    let tenths = elapsed.subsec_millis() / 100;
    if seconds < 60 {
        format!("{seconds}.{tenths}s")
    } else if seconds < 3_600 {
        format!("{}m {}.{tenths}s", seconds / 60, seconds % 60)
    } else {
        format!("{}h {:02}m", seconds / 3_600, seconds / 60 % 60)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Context, Render, TestAppContext, VisualTestContext, Window, size};

    use super::*;

    struct ActivityLoader;

    impl Render for ActivityLoader {
        fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
            super::render(MessageId(1), "Thinking".into(), None, cx)
        }
    }

    #[gpui_kit::test]
    fn reduced_motion_switches_the_activity_indicator_to_its_static_layout(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::settings::init(cx);
        });
        let window = cx.open_window(size(px(300.), px(80.)), |_, _| ActivityLoader);
        let mut visual = VisualTestContext::from_window(window.into(), cx);
        visual.run_until_parked();
        assert!(
            visual
                .debug_bounds("assistant-animated-indicator")
                .is_some()
        );

        cx.update(|cx| {
            crate::settings::update(|settings| settings.reduce_motion = true, cx);
        });
        visual.run_until_parked();
        assert!(visual.debug_bounds("assistant-static-indicator").is_some());
        assert!(
            visual
                .debug_bounds("assistant-animated-indicator")
                .is_none()
        );
        assert_eq!(
            window
                .update(cx, |_, window, cx| window.simulate_next_frame(cx))
                .unwrap(),
            0
        );
    }
}
