use super::*;
use gpui_kit::component::{box_shadow, tooltip::Tooltip};
use magenta_core::task_queue::{Queue, State};

/// The approved plan can outlive many independent worktrees. Only a
/// confirmed project commit contributes to the integrated count.
fn delivery(queue: &Queue) -> (String, Option<String>) {
    let total = queue.items().len();
    if total == 0 {
        return ("Plan approved".into(), None);
    }
    let (mut integrated, mut blocked) = (0, 0);
    let mut next = None;
    for item in queue.items() {
        let action = match item.state() {
            State::Integrated(..) => {
                integrated += 1;
                continue;
            }
            State::Approved(..) => (0, "Verify commit"),
            State::Reviewing(..) => (1, "Needs review"),
            State::Provisioning(_) => (2, "Setting up"),
            State::Building(_) => (3, "Building"),
            State::Unclaimed if queue.unfinished_prerequisites(item).next().is_some() => {
                blocked += 1;
                continue;
            }
            State::Unclaimed => (5, "Ready to claim"),
        };
        next = Some(next.map_or(action, |existing| action.min(existing)));
    }
    if integrated == total {
        return ("All integrated".into(), None);
    }
    let note = match next {
        Some((_, "Ready to claim")) | None if blocked > 0 => Some(format!("{blocked} blocked")),
        Some((_, action)) => Some(action.to_owned()),
        None => None,
    };
    (format!("{integrated} of {total} integrated"), note)
}

impl TaskPanel {
    fn card_status(&self, task: &ProjectTask, cx: &App) -> (String, Option<String>) {
        if Some(task.id()) == self.selected
            && let Some(run) = &self.run
        {
            if run.unsaved() {
                return (
                    if self.saving.is_some() {
                        "Saving…"
                    } else {
                        "Retry save"
                    }
                    .into(),
                    None,
                );
            }
            if !run.active() {
                return ("Paused · Open to retry".into(), None);
            }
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
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let id = task.id();
        let title = super::super::render::title(task);
        let (status, note) = self.card_status(task, cx);
        let label = format!(
            "#{id} {title}, {}, {status} {}",
            heading(task.stage()),
            note.as_deref().unwrap_or_default()
        );
        let cursor = self.view.cursor == Some(id);
        let theme = cx.theme();
        let accent = theme.magenta;
        let hover = theme.list_hover;
        let ring = theme.ring;
        let enabled = self.allows(Intent::Select(id)) && self.saving.is_none();
        let size = (theme.font_size - px(1.)).max(px(13.));
        let meta = (size - px(2.)).max(px(12.));
        let number = || {
            div()
                .flex_none()
                .text_size(meta)
                .text_color(theme.muted_foreground)
                .child(format!("#{id}"))
        };
        let mut content = v_flex().w_full().min_w_0().gap(px(5.));
        if !stacked {
            content = content.child(number());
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
                            .font_medium()
                            .child(title.clone()),
                    ),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(5.))
                    .text_size(meta)
                    .text_color(theme.muted_foreground)
                    .child(status)
                    .when_some(note, |row, note| {
                        row.child("·")
                            .child(div().text_color(theme.warning).child(note))
                    }),
            );

        v_flex()
            .id(("kanban-card", id))
            .debug_selector(move || format!("kanban-card-{id}"))
            .role(Role::Button)
            .aria_label(label)
            .aria_description(if enabled {
                "Open task details"
            } else {
                "Finish the active task first"
            })
            .flex_none()
            .min_w_0()
            .w_full()
            .when(!stacked, |card| card.min_h(px(114.)))
            .p(px(12.))
            .rounded(px(9.))
            .border_1()
            .border_color(theme.border)
            .bg(visual::surface(visual::SurfaceLevel::Floating, cx))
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
            .when(!enabled, |card| card.opacity(0.65))
            .focus_visible(move |style| style.border_color(ring))
            .tooltip(move |window, cx| Tooltip::new(title.clone()).build(window, cx))
            .child(content)
            .into_any_element()
    }
}
