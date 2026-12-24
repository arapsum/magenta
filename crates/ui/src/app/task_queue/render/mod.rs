mod detail;
mod pages;

use gpui_kit::{
    AnyElement, App, Context, Hsla, IntoElement, Render, Role, SharedString, Window,
    assets::IconName,
    component::{
        ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _,
        button::{Button, ButtonVariants as _},
        h_flex,
        scroll::ScrollableElement as _,
        v_flex,
    },
    div,
    prelude::*,
    px,
};
use magenta_core::task_queue::{Item, State, TestOutcome};

use crate::components::{tabbable_button, titlebar};

use super::{QueueBack, QueueWindow, Screen};

impl Render for QueueWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let view = cx.weak_entity();
        v_flex()
            .id("build-queue")
            .debug_selector(|| "build-queue".into())
            .track_focus(&self.focus)
            .key_context("BuildQueue")
            .tab_group()
            .on_action(cx.listener(|view, _: &QueueBack, window, cx| view.back(window, cx)))
            .size_full()
            .min_h_0()
            .text_color(cx.theme().foreground)
            .bg(cx.theme().background)
            .child(titlebar::render_minimize_close(
                div()
                    .px(px(14.))
                    .text_size(px(13.))
                    .font_medium()
                    .child("Build Queue"),
                move |window, cx| {
                    if view.read_with(cx, |view, _| !view.busy()).unwrap_or(true) {
                        window.remove_window();
                    }
                },
            ))
            .child(self.header(cx))
            .when_some(self.error.as_ref(), |view, error| {
                view.child(status_line("queue-error", error, cx.theme().danger, cx))
            })
            .when_some(self.notice, |view, notice| {
                view.child(status_line("queue-notice", notice, cx.theme().success, cx))
            })
            .when_some(self.pending.as_ref(), |view, (label, _)| {
                view.child(status_line(
                    "queue-progress",
                    *label,
                    cx.theme().muted_foreground,
                    cx,
                ))
            })
            .child(
                h_flex()
                    .w_full()
                    .min_h_0()
                    .flex_1()
                    .child(self.rail(cx))
                    .child(self.content(cx)),
            )
    }
}

impl QueueWindow {
    fn header(&self, cx: &Context<'_, Self>) -> AnyElement {
        let project = self
            .workflow
            .root()
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let idle = self.can_switch();
        h_flex()
            .items_center()
            .flex_none()
            .gap(px(12.))
            .px(px(18.))
            .py(px(12.))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                h_flex()
                    .size(px(36.))
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .rounded(px(9.))
                    .bg(cx.theme().magenta.opacity(0.12))
                    .child(
                        Icon::new(IconName::GitBranch)
                            .size(px(17.))
                            .text_color(cx.theme().magenta),
                    ),
            )
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_semibold()
                            .truncate()
                            .child(self.brief.clone()),
                    )
                    .child(hint(project.into_owned(), cx)),
            )
            .child(button(
                "queue-plan",
                "Approved plan",
                false,
                idle,
                cx,
                |view, _, cx| {
                    view.screen = Screen::Plan;
                    view.error = None;
                    cx.notify();
                },
            ))
            .child(button(
                "queue-compare-tests",
                "Compare tests",
                false,
                idle && self.queue().is_some_and(|queue| !queue.items().is_empty()),
                cx,
                |view, _, cx| {
                    view.screen = Screen::CompareTests;
                    view.error = None;
                    cx.notify();
                },
            ))
            .child(button(
                "queue-refresh",
                "Refresh",
                false,
                idle,
                cx,
                |view, window, cx| view.refresh(window, cx),
            ))
            .into_any_element()
    }

    const fn can_switch(&self) -> bool {
        !self.busy()
            && matches!(
                self.screen,
                Screen::Detail | Screen::Plan | Screen::CompareTests
            )
    }

    fn rail(&self, cx: &Context<'_, Self>) -> AnyElement {
        let idle = self.can_switch();
        let items = self
            .queue()
            .map_or(&[][..], magenta_core::task_queue::Queue::items);
        let completed = items
            .iter()
            .filter(|item| item.state().is_integrated())
            .count();
        v_flex()
            .w(px(244.))
            .h_full()
            .flex_none()
            .border_r_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().muted.opacity(0.26))
            .child(
                v_flex()
                    .gap(px(4.))
                    .p(px(13.))
                    .flex_none()
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .font_semibold()
                                    .text_size(px(13.))
                                    .child("Work items"),
                            )
                            .child(button(
                                "queue-add-item",
                                "Add item",
                                true,
                                idle && self.board.is_some(),
                                cx,
                                |view, window, cx| {
                                    view.edit_item(false, window, cx);
                                },
                            )),
                    )
                    .when(!items.is_empty(), |header| {
                        header.child(hint(
                            format!("{completed} of {} integrated", items.len()),
                            cx,
                        ))
                    }),
            )
            .child(
                div()
                    .id("queue-items")
                    .min_h_0()
                    .flex_1()
                    .w_full()
                    .overflow_y_scrollbar()
                    .px(px(8.))
                    .child(
                        v_flex()
                            .pb(px(12.))
                            .gap(px(3.))
                            .children(items.iter().map(|item| self.row(item, idle, cx))),
                    ),
            )
            .into_any_element()
    }

    fn row(&self, item: &Item, enabled: bool, cx: &Context<'_, Self>) -> AnyElement {
        let id = item.id();
        let selected = self.selected == Some(id) && matches!(self.screen, Screen::Detail);
        let (status, color) = self.item_status(item, cx);
        let title = item.definition().title.clone();
        tabbable_button(
            Button::new(("queue-item", id))
                .debug_selector(move || format!("queue-item-{id}"))
                .ghost()
                .disabled(!enabled)
                .w_full()
                .h(px(54.))
                .p(px(8.))
                .accessibility_label(format!("{title}, {status}"))
                .when(selected, |row| {
                    row.bg(cx.theme().magenta.opacity(0.1))
                        .border_1()
                        .border_color(cx.theme().magenta.opacity(0.35))
                })
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .items_start()
                        .gap(px(8.))
                        .child(
                            div()
                                .mt(px(6.))
                                .size(px(7.))
                                .flex_none()
                                .rounded_full()
                                .bg(color),
                        )
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_medium()
                                        .truncate()
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(color)
                                        .truncate()
                                        .child(status),
                                ),
                        ),
                )
                .on_click(cx.listener(move |view, _, window, cx| view.select(id, window, cx))),
            enabled,
        )
        .into_any_element()
    }

    fn content(&self, cx: &Context<'_, Self>) -> AnyElement {
        if let Screen::Preview(file, patch) = &self.screen {
            return v_flex()
                .w_full()
                .h_full()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .child(
                    h_flex()
                        .items_center()
                        .gap(px(10.))
                        .p(px(12.))
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(back_button(self, cx))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .font_family(cx.theme().mono_font_family.clone())
                                .child(file.path.display().to_string()),
                        ),
                )
                .child(div().flex_1().min_h_0().child(patch.render(cx)))
                .into_any_element();
        }
        div()
            .id("queue-content")
            .flex_1()
            .h_full()
            .min_w_0()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .p(px(20.))
                    .gap(px(16.))
                    .when(!matches!(self.screen, Screen::Detail), |body| {
                        body.child(h_flex().child(back_button(self, cx)))
                    })
                    .child(self.page(cx)),
            )
            .into_any_element()
    }

    fn item_status(&self, item: &Item, cx: &App) -> (&'static str, Hsla) {
        let theme = cx.theme();
        match item.state() {
            State::Unclaimed
                if self
                    .queue()
                    .is_some_and(|queue| queue.unfinished_prerequisites(item).next().is_some()) =>
            {
                ("Blocked", theme.warning)
            }
            State::Unclaimed => ("Ready", theme.magenta),
            State::Provisioning(_) => ("Setting up", theme.warning),
            State::Building(_) => ("Building", theme.foreground),
            State::Reviewing(..) => ("Needs review", theme.warning),
            State::Approved(..) => ("Approved · verify commit", theme.magenta),
            State::Integrated(..) => ("Integrated", theme.success),
        }
    }
}

pub(super) fn button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    enabled: bool,
    cx: &Context<'_, QueueWindow>,
    action: impl Fn(&mut QueueWindow, &mut Window, &mut Context<'_, QueueWindow>) + 'static,
) -> AnyElement {
    tabbable_button(
        Button::new(id)
            .label(label)
            .debug_selector(move || id.into())
            .accessibility_id(id)
            .small()
            .disabled(!enabled)
            .when(primary, Button::primary)
            .when(!primary, Button::outline)
            .on_click(cx.listener(move |view, _, window, cx| action(view, window, cx))),
        enabled,
    )
    .into_any_element()
}

pub(super) fn hint(text: impl Into<SharedString>, cx: &App) -> gpui_kit::Div {
    div()
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(cx.theme().muted_foreground)
        .child(text.into())
}

pub(super) fn short_oid(oid: &str) -> &str {
    &oid[..oid.floor_char_boundary(oid.len().min(12))]
}

fn heading(text: impl Into<SharedString>) -> gpui_kit::Div {
    div().text_size(px(21.)).font_semibold().child(text.into())
}

fn value(label: &'static str, text: String, cx: &App) -> AnyElement {
    v_flex()
        .gap(px(4.))
        .child(hint(label, cx))
        .child(
            div()
                .text_size(px(12.))
                .font_family(cx.theme().mono_font_family.clone())
                .child(text),
        )
        .into_any_element()
}

fn back_button(view: &QueueWindow, cx: &Context<'_, QueueWindow>) -> AnyElement {
    button(
        "queue-back",
        "Back to queue",
        false,
        !view.busy(),
        cx,
        QueueWindow::back,
    )
}

fn status_line(
    id: &'static str,
    message: impl Into<SharedString>,
    color: Hsla,
    cx: &App,
) -> AnyElement {
    div()
        .id(id)
        .debug_selector(move || id.into())
        .role(Role::Status)
        .px(px(16.))
        .py(px(7.))
        .border_b_1()
        .border_color(cx.theme().border)
        .bg(color.opacity(0.07))
        .text_color(color)
        .text_size(px(12.))
        .child(message.into())
        .into_any_element()
}

fn test_status(outcome: Option<TestOutcome>, cx: &App) -> (&'static str, Hsla) {
    match outcome {
        Some(TestOutcome::Passed) => ("Passed", cx.theme().success),
        Some(TestOutcome::Failed) => ("Failed", cx.theme().danger),
        None => ("No result", cx.theme().muted_foreground),
    }
}
