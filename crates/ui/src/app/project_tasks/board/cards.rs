use super::*;
use gpui_kit::{
    base::TestSupportExt as _,
    component::{box_shadow, tooltip::Tooltip},
};
use magenta_core::task_queue::{Queue, State, TestOutcome};

#[cfg(test)]
#[path = "../../../../test/app/kanban_delivery.rs"]
mod tests;

// Earlier variants take precedence when a plan has several work items.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Next {
    TestsFailed,
    Verify,
    Review,
    Provisioning,
    Building,
    Blocked(usize),
    Ready,
}

impl Next {
    fn label(self) -> String {
        match self {
            Self::TestsFailed => "Tests failed".into(),
            Self::Verify => "Verify commit".into(),
            Self::Review => "Needs review".into(),
            Self::Provisioning => "Setting up".into(),
            Self::Building => "Building".into(),
            Self::Blocked(count) => format!("{count} blocked"),
            Self::Ready => "Ready to claim".into(),
        }
    }
}

/// The approved plan can outlive many independent worktrees. Only a
/// confirmed project commit contributes to the integrated count.
fn delivery(queue: &Queue) -> (String, Option<Next>) {
    let total = queue.items().len();
    if total == 0 {
        return ("Plan approved".into(), None);
    }
    let (mut integrated, mut blocked) = (0, 0);
    let mut next = Next::Ready;
    for item in queue.items() {
        let action = match item.state() {
            State::Integrated(..) => {
                integrated += 1;
                continue;
            }
            State::Approved(..) => Next::Verify,
            State::Reviewing(_, review)
                if review
                    .test
                    .as_ref()
                    .is_some_and(|test| test.outcome == TestOutcome::Failed) =>
            {
                Next::TestsFailed
            }
            State::Reviewing(..) => Next::Review,
            State::Provisioning(_) => Next::Provisioning,
            State::Building(_) => Next::Building,
            State::Unclaimed if queue.unfinished_prerequisites(item).next().is_some() => {
                blocked += 1;
                continue;
            }
            State::Unclaimed => Next::Ready,
        };
        next = next.min(action);
    }
    if integrated == total {
        return ("All integrated".into(), None);
    }
    if blocked > 0 {
        next = next.min(Next::Blocked(blocked));
    }
    (format!("{integrated} of {total} integrated"), Some(next))
}

impl TaskPanel {
    fn card_status(&self, task: &ProjectTask, cx: &App) -> (String, Option<Next>) {
        if let Some(run) = self.run.as_ref().filter(|r| r.owns(task)) {
            if run.unsaved() {
                return (
                    if run.write_error == Some(BoardError::Conflict) {
                        "Changed · Copy or discard"
                    } else if self.saving.is_some() {
                        "Saving…"
                    } else if run.write_error.is_some() {
                        "Retry save"
                    } else {
                        "Waiting to save"
                    }
                    .into(),
                    None,
                );
            }
            if !run.active() {
                return ("Paused · Open to retry".into(), None);
            }
        }
        if self.outdated(task) {
            let label = if self.blocks_close(cx) {
                "Task changed"
            } else {
                "Changed · Reopen board"
            };
            return (label.into(), None);
        }
        match task.stage() {
            Stage::Approved => delivery(task.queue()),
            Stage::NeedsDecision => ("Review complete".into(), None),
            _ => (self.status(task, cx).0.into(), None),
        }
    }

    pub(super) fn card(
        &self,
        task: &ProjectTask,
        stacked: bool,
        wide: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let id = task.id();
        let title = super::super::render::title(task);
        let (status, note) = self.card_status(task, cx);
        let label = format!(
            "#{id} {title}, {}, {status} {}",
            heading(task.stage()),
            note.map(Next::label).unwrap_or_default()
        );
        let cursor = self.view.cursor == Some(id);
        let theme = cx.theme();
        let accent = theme.magenta;
        let hover = theme.list_hover;
        let ring = theme.ring;
        let enabled = self.allows(Intent::Select(id)) && self.saving.is_none();
        let content = self.card_content(task, stacked, wide, status, note, cx);
        v_flex()
            .id(("kanban-card", id))
            .debug_selector(move || format!("kanban-card-{id}"))
            .test_support()
            // A blocked card remains a stop for the board's arrow keys,
            // but does not offer a button action.
            .role(if enabled { Role::Button } else { Role::Group })
            .aria_label(label)
            .aria_description(if enabled {
                "Open task details"
            } else if self.outdated(task) && !self.blocks_close(cx) {
                "Unavailable. Reopen the board to reload this task."
            } else {
                "Unavailable until the active task finishes"
            })
            .flex_none()
            .min_w_0()
            .w_full()
            .when(!stacked, |card| {
                card.min_h(px(if wide { 143. } else { 114. }))
            })
            .p(px(12.))
            .rounded(px(if wide { 14. } else { 9. }))
            .border_1()
            .border_color(theme.border)
            .bg(visual::surface(visual::SurfaceLevel::Floating, cx))
            .shadow(visual::elevation(visual::Elevation::Control, cx))
            .when(cursor, |card| card.track_focus(&self.view.focus))
            .when(self.selected == Some(id), |card| {
                card.bg(theme.sidebar_accent)
                    .shadow(vec![box_shadow(3., 0., 0., 0., accent).inset()])
            })
            .when(enabled, |card| {
                card.cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.task_intent(Intent::Select(id), false, window, cx);
                    }))
            })
            .focus_visible(move |style| style.border_color(ring))
            .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
            .child(content)
            .into_any_element()
    }
    fn card_content(
        &self,
        task: &ProjectTask,
        stacked: bool,
        wide: bool,
        status: String,
        note: Option<Next>,
        cx: &App,
    ) -> AnyElement {
        let theme = cx.theme();
        let id = task.id();
        let size = (theme.font_size + px(if wide { 2. } else { -1. })).max(px(13.));
        let meta = (size - px(if wide { 3. } else { 2. })).max(px(12.));
        let active = self
            .run
            .as_ref()
            .is_some_and(|run| run.owns(task) && run.active());
        let number = || {
            div()
                .flex_none()
                .text_size(meta)
                .text_color(theme.muted_foreground)
                .child(format!("#{id}"))
        };
        let mut content = v_flex().w_full().min_w_0().gap(px(5.));
        if !stacked {
            let mut heading = h_flex().items_center().gap(px(10.)).child(number());
            if wide && let Some(context) = task.brief().lines().nth(1) {
                heading = heading.child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(meta)
                        .font_family(theme.mono_font_family.clone())
                        .text_color(theme.muted_foreground)
                        .child(context.to_owned()),
                );
            }
            content = content.child(heading);
        }
        content = content
            .child(
                h_flex()
                    .items_start()
                    .gap(px(8.))
                    .when(stacked, |row| row.child(number()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_clamp(2)
                            .text_size(size)
                            .line_height(size + px(5.))
                            .font_semibold()
                            .child(super::super::render::title(task)),
                    ),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .text_size(meta)
                    .text_color(theme.muted_foreground)
                    .when(self.outdated(task), |v| v.text_color(theme.warning))
                    .when(active, |v| {
                        v.items_center()
                            .font_medium()
                            .text_color(theme.info)
                            .child(Icon::new(Glyph::Clock).size(px(14.)))
                    })
                    .child(status)
                    .when_some(note, |row, note| {
                        let color = match note {
                            Next::TestsFailed => theme.danger,
                            Next::Blocked(_) | Next::Verify | Next::Review => theme.warning,
                            _ => theme.muted_foreground,
                        };
                        row.child(div().text_color(color).child(format!("· {}", note.label())))
                    }),
            );

        if wide {
            content = content.gap(px(7.));
            content = Self::progress(content, task, meta, cx);
        }
        content.into_any_element()
    }
    fn progress(
        mut content: gpui_kit::Div,
        task: &ProjectTask,
        meta: Pixels,
        cx: &App,
    ) -> gpui_kit::Div {
        let theme = cx.theme();
        let accent = theme.magenta;
        let queue = task.queue().items();
        if !queue.is_empty() {
            let fraction = |n: usize| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
            let integrated = queue
                .iter()
                .filter(|item| matches!(item.state(), State::Integrated(..)))
                .count();
            content = content.child(
                div()
                    .w_full()
                    .h(px(5.))
                    .rounded_full()
                    .bg(theme.border)
                    .child(
                        div()
                            .h_full()
                            .rounded_full()
                            .w(gpui_kit::relative(
                                fraction(integrated) / fraction(queue.len()),
                            ))
                            .bg(theme.success),
                    ),
            );
        } else if task.stage() == Stage::NeedsDecision {
            content = content.child(
                div()
                    .text_color(accent)
                    .text_size(meta)
                    .child(format!("Revision {}", task.steps().len() / 3 + 1)),
            );
        }
        content
    }
}
