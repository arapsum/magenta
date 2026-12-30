//! A board selection and a full plan always read the same saved task.
use super::*;
use crate::components::{tabbable_button, visual};
use gpui_kit::{assets::IconName as Glyph, component::Disableable as _};
use magenta_core::project_tasks::TaskVersion;

impl TaskPanel {
    pub(in crate::app) fn wide_board(&self) -> bool {
        self.view.page != Page::List && self.preview.is_none()
    }
    pub(super) fn inspects_revision(&self) -> bool {
        (self.view.inspect || self.view.page == Page::Detail)
            && !self.editing_feedback
            && self.confirmation.is_none()
            && !self.run_selected()
            && (self.saving.is_none() || self.saving_review().is_some())
            && (self.visible_error().is_none() || self.pending_result().is_some())
            && self
                .selected_task()
                .is_some_and(|t| t.stage() == Stage::NeedsDecision)
    }
    pub(super) fn header_run(&self) -> bool {
        self.wide_board()
            && self.saving.is_none()
            && self.run.as_ref().is_some_and(AgentRun::active)
    }

    pub(super) fn board_heading(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let count = self
            .board
            .iter()
            .flat_map(TaskBoard::tasks)
            .filter(|t| t.stage() != Stage::Approved)
            .count();
        h_flex()
            .flex_none()
            .w_full()
            .items_center()
            .px(px(20.))
            .h(px(72.))
            .gap(px(10.))
            .child(tabbable_button(
                Button::new("board-return")
                    .debug_selector(|| "board-return".into())
                    .ghost()
                    .icon(Icon::new(Glyph::ArrowLeft))
                    .label("Back to chat")
                    .on_click(cx.listener(|main, _, w, cx| {
                        main.dock.expanded = false;
                        main.focus_conversation_input(w, cx);
                        cx.notify();
                    })),
                true,
            ))
            .child(
                div()
                    .font_family(crate::settings::display_font(cx))
                    .text_size(px(22.))
                    .font_semibold()
                    .child(
                        self.origin
                            .1
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                    )
                    .max_w(px(166.))
                    .truncate(),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!(
                        "{} tasks · {count} open plans",
                        self.board.as_ref().map_or(0, |b| b.tasks().len())
                    )),
            )
            .child(div().flex_1())
            .when(self.header_run() || self.saving_with_run(), |bar| {
                let number = self.running_id().unwrap_or_default();
                bar.child(
                    div()
                        .id("task-progress")
                        .role(gpui_kit::Role::Status)
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("Running task #{number}")),
                )
                .child(Self::background_button(cx))
                .child(self.stop_button(cx))
            })
            .child(
                h_flex()
                    .gap(px(3.))
                    .p(px(4.))
                    .rounded(px(10.))
                    .bg(cx.theme().tab_bar_segmented)
                    .shadow(visual::inset(cx))
                    .child(self.layout_button(false, cx))
                    .child(self.layout_button(true, cx)),
            )
            .child(self.task_menu(cx))
            .child(self.new_button(cx))
            .child(self.close_button(cx))
            .into_any_element()
    }

    fn with_revision(&self, version: TaskVersion, root: &std::path::Path) -> bool {
        self.origin.1 == root
            && self.selected_task().is_some_and(|t| t.version() == version)
            && self.inspects_revision()
    }

    fn plan_actions(&self, task: &ProjectTask, cx: &Context<'_, MainView>) -> AnyElement {
        let version = task.version();
        let approve = self.origin.1.clone();
        let feedback = approve.clone();
        let available = self.accepts_feedback();
        let edit = Button::new("task-feedback")
            .disabled(!available)
            .tooltip(if available {
                "Request changes to this revision"
            } else {
                "Finish the current review before editing feedback"
            })
            .debug_selector(|| "task-feedback".into())
            .label("Request changes")
            .accessibility_label(self.decision_label("Request changes"))
            .h(px(44.))
            .flex_1()
            .on_click(cx.listener(move |m, _, w, cx| {
                if let Some(panel) = m
                    .project_tasks
                    .as_mut()
                    .filter(|p| p.accepts_feedback() && p.with_revision(version, &feedback))
                {
                    panel.view.page = Page::Detail;
                    panel.editing_feedback = true;
                    panel.input.focus_handle(cx).focus(w, cx);
                    cx.notify();
                }
            }));
        let save = Button::new("task-approve")
            .disabled(!available)
            .debug_selector(|| "task-approve".into())
            .primary()
            .label("Approve plan")
            .accessibility_label(self.decision_label("Approve plan"))
            .h(px(44.))
            .flex_1()
            .on_click(cx.listener(move |m, _, w, cx| {
                if m.project_tasks
                    .as_ref()
                    .is_some_and(|p| p.accepts_feedback() && p.with_revision(version, &approve))
                {
                    m.approve_task(w, cx);
                }
            }));
        visual::decision(cx)
            .p(px(18.))
            .gap(px(10.))
            .child(
                div()
                    .font_semibold()
                    .debug_selector(|| "task-approval-target".into())
                    .child(format!(
                        "Approve task #{}, revision {}?",
                        task.id(),
                        self.revision + 1
                    )),
            )
            .child(
                div()
                    .text_size(px(15.))
                    .text_color(cx.theme().muted_foreground)
                    .child("Approval saves the plan. No build starts."),
            )
            .child(
                h_flex()
                    .gap(px(12.))
                    .child(tabbable_button(edit, available).raised(true))
                    .child(tabbable_button(save, available).raised(true)),
            )
            .into_any_element()
    }

    // The live board owns this destination. An arbitrary task number in
    // assistant Markdown is insufficient to identify a project or revision.
    pub(in crate::app) fn chat_link(
        &self,
        tab: u64,
        folder: Option<&std::path::Path>,
        cx: &Context<'_, MainView>,
    ) -> Option<AnyElement> {
        let task = self.selected_task()?;
        if self.origin.0 != tab
            || folder != Some(self.origin.1.as_path())
            || !self.inspects_revision()
            || !self.on_board()
        {
            return None;
        }
        let origin = self.origin.clone();
        let version = task.version();
        let revision = self.revision;
        let label = format!("Selected task #{} · {}", task.id(), render::title(task));
        Some(
            h_flex()
                .px(px(16.))
                .pt(px(6.))
                .flex_none()
                .min_w_0()
                .child(tabbable_button(
                    Button::new("chat-task-link")
                        .debug_selector(|| "chat-task-link".into())
                        .accessibility_label(format!("Open {label}"))
                        .tooltip(label.clone())
                        .small()
                        .ghost()
                        .text_color(cx.theme().magenta)
                        .max_w_full()
                        .icon(Icon::new(Glyph::FileText))
                        .child(div().min_w_0().truncate().child(label))
                        .on_click(cx.listener(move |main, _, w, cx| {
                            if main.tab.key() == origin.0
                                && main.tab.composer.read(cx).workspace_root().as_ref()
                                    == Some(&origin.1)
                                && let Some(panel) = main.project_tasks.as_mut()
                                && !panel.minimized()
                                && panel.on_board()
                                && panel.origin == origin
                                && panel.revision == revision
                                && panel.with_revision(version, &origin.1)
                            {
                                panel.view.page = Page::Detail;
                                panel.focus.focus(w, cx);
                                main.dock.expanded = true;
                                cx.notify();
                            }
                        })),
                    true,
                ))
                .into_any_element(),
        )
    }

    pub(super) fn plan_summary(&self, cx: &Context<'_, MainView>) -> AnyElement {
        let Some(task) = self.selected_task() else {
            return div().into_any_element();
        };
        let version = task.version();
        let root = self.origin.1.clone();
        visual::decision(cx)
            .flex_none()
            .mx(px(16.))
            .mb(px(12.))
            .p(px(14.))
            .gap(px(7.))
            .child(
                h_flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .font_semibold()
                            .child(format!(
                                "#{}  {} · Revision {}",
                                task.id(),
                                render::title(task),
                                self.revision + 1
                            )),
                    )
                    .child(tabbable_button(
                        Button::new("review-plan")
                            .debug_selector(|| "review-plan".into())
                            .primary()
                            .label("Review plan")
                            .icon(Icon::new(Glyph::ArrowUpRight))
                            .on_click(cx.listener(move |main, _, w, cx| {
                                if let Some(panel) = main
                                    .project_tasks
                                    .as_mut()
                                    .filter(|p| p.with_revision(version, &root))
                                {
                                    panel.view.page = Page::Detail;
                                    panel.focus.focus(w, cx);
                                    main.dock.expanded = true;
                                    cx.notify();
                                }
                            })),
                        true,
                    )),
            )
            .when_some(self.current_steps().get(1), |v, item| {
                if let Step::Review(review) = item {
                    v.child(
                        div()
                            .line_clamp(2)
                            .text_color(cx.theme().secondary_foreground)
                            .child(review.text.clone()),
                    )
                } else {
                    v
                }
            })
            .into_any_element()
    }

    pub(super) fn plan_inspector(&self, inline: bool, cx: &Context<'_, MainView>) -> AnyElement {
        let Some(task) = self.selected_task() else {
            return div().into_any_element();
        };
        let revision = self.revision;
        let prior = revision
            .checked_sub(1)
            .and_then(|i| task.steps().get(i * 3 + 1));
        let Some(Step::Plan(plan)) = self.current_steps().first() else {
            return div().into_any_element();
        };
        let version = task.version();
        let root = self.origin.1.clone();
        let full = Button::new("task-full-plan")
            .debug_selector(|| "task-full-plan".into())
            .ghost()
            .label("Full plan")
            .icon(Icon::new(Glyph::ArrowUpRight))
            .on_click(cx.listener(move |m, _, w, cx| {
                if let Some(p) = m.project_tasks.as_mut().filter(|p| {
                    p.origin.1 == root
                        && p.selected_task().is_some_and(|t| t.version() == version)
                        && p.inspects_revision()
                }) {
                    p.view.page = Page::Detail;
                    p.focus.focus(w, cx);
                    cx.notify();
                }
            }));
        let mut left = v_flex()
            .w_full()
            .flex_none()
            .p(px(if inline { 18. } else { 34. }))
            .gap(px(if inline { 14. } else { 20. }))
            .child(
                h_flex()
                    .debug_selector(|| "task-plan-heading".into())
                    .items_center()
                    .gap(px(16.))
                    .child(
                        div()
                            .font_medium()
                            .text_color(cx.theme().magenta)
                            .child(format!("#{}", task.id())),
                    )
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .font_semibold()
                            .text_size(px(if inline { 22. } else { 33. }))
                            .child(render::title(task)),
                    )
                    .when(inline, |v| v.child(tabbable_button(full, true))),
            )
            .child(div().text_color(cx.theme().muted_foreground).child(format!(
                "Planner    ·    {}    ·    Revision {}",
                plan.generation.model.0,
                revision + 1
            )));
        if !inline && let Some((_, details)) = task.brief().split_once('\n') {
            left = left.child(
                div()
                    .text_color(cx.theme().secondary_foreground)
                    .child(details.to_owned()),
            );
        }
        let right = self.plan_sidebar(prior, task, inline, cx);
        left = left.child(self.plan_steps(task, prior, &plan.text, inline, cx));
        h_flex()
            .id("task-review-inspector")
            .debug_selector(|| "task-review-inspector".into())
            .w_full()
            .items_stretch()
            .when(inline, |v| v.flex_none().h(px(355.)))
            .when(!inline, |v| v.flex_1().min_h_0())
            .border_t_1()
            .border_color(cx.theme().border)
            .child(Self::reading_area(
                div()
                    .id("task-plan")
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .child(left),
                "Task plan",
                &self.scroll,
                &self.reading,
                cx,
            ))
            .child(right)
            .into_any_element()
    }
    fn plan_sidebar(
        &self,
        prior: Option<&Step>,
        task: &ProjectTask,
        inline: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let revision = self.revision;
        let mut right = v_flex()
            .w(px(if inline { 452. } else { 520. }))
            .flex_none()
            .min_h_0()
            .gap(px(14.))
            .p(px(16.))
            .bg(cx.theme().sidebar)
            .border_l_1()
            .border_color(cx.theme().border);
        let mut feedback = v_flex().flex_1().min_h_0().gap(px(16.)).px(px(12.)).child(
            div()
                .debug_selector(|| "task-review-heading".into())
                .font_semibold()
                .text_size(px(21.))
                .child("Reviewer feedback"),
        );
        if !inline && self.latest() > 0 {
            feedback = feedback.child(
                h_flex()
                    .items_center()
                    .gap(px(10.))
                    .child(self.revision_button(false, cx))
                    .child(format!(
                        "Compare revisions    ·    {} of {}",
                        revision + 1,
                        self.latest() + 1
                    ))
                    .child(self.revision_button(true, cx)),
            );
        }
        if !inline && let Some(Step::Review(previous)) = prior {
            feedback = feedback
                .child(div().text_color(cx.theme().muted_foreground).child(format!(
                    "Revision {revision}    ·    {}",
                    previous.generation.model.0
                )))
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(22.))
                        .text_color(cx.theme().secondary_foreground)
                        .child(previous.text.clone()),
                )
                .child(div().h(px(1.)).bg(cx.theme().border));
        }
        if let Some(review) = &self.review {
            feedback = feedback
                .child(div().font_medium().text_color(cx.theme().success).child(
                    match self.current_steps().get(1) {
                        Some(Step::Review(item)) => format!(
                            "Revision {}    ·    {}",
                            revision + 1,
                            item.generation.model.0
                        ),
                        _ => format!("Revision {}", revision + 1),
                    },
                ))
                .child(review.render(cx));
        }
        right = right.child(Self::reading_area(
            feedback.id("review-feedback"),
            "Reviewer feedback",
            &self.review_scroll,
            &self.review_reading,
            cx,
        ));
        if self.revision == self.latest() {
            right = right.child(self.plan_actions(task, cx));
        }
        right.into_any_element()
    }

    fn plan_steps(
        &self,
        task: &ProjectTask,
        prior: Option<&Step>,
        text: &str,
        inline: bool,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let revision = self.revision;
        if let Some((steps, test)) = plan_sections(text) {
            let mut body = v_flex()
                .when(inline, |v| v.w(px(308.)).flex_none())
                .when(!inline, gpui_kit::Styled::w_full)
                .gap(px(if inline { 7. } else { 12. }));
            let previous = prior
                .and_then(|_| task.steps().get((revision - 1) * 3))
                .and_then(|s| {
                    if let Step::Plan(p) = s {
                        Some(&p.text)
                    } else {
                        None
                    }
                });
            for line in steps.lines().filter(|l| !l.is_empty()) {
                let new = previous.is_some_and(|p| !p.lines().any(|before| before == line));
                let (label, detail) = line
                    .split_once(" — ")
                    .map_or((line, None), |(title, detail)| (title, Some(detail)));
                body = body.child(
                    v_flex()
                        .gap(px(5.))
                        .py(px(8.))
                        .px(px(14.))
                        .rounded(px(8.))
                        .bg(cx.theme().secondary)
                        .when(new, |v| {
                            v.bg(cx.theme().sidebar_accent)
                                .border_l_2()
                                .border_color(cx.theme().magenta)
                        })
                        .child(
                            h_flex()
                                .gap(px(8.))
                                .child(div().min_w_0().font_semibold().child(label.to_owned()))
                                .when(new && !inline, |v| {
                                    v.child(
                                        div()
                                            .text_color(cx.theme().magenta)
                                            .text_size(px(14.))
                                            .child("Changed"),
                                    )
                                }),
                        )
                        .when_some(detail.filter(|_| !inline), |v, detail| {
                            v.child(
                                div()
                                    .text_color(cx.theme().secondary_foreground)
                                    .child(detail.to_owned()),
                            )
                        }),
                );
            }
            let evidence = v_flex()
                .when(inline, gpui_kit::Styled::flex_1)
                .min_w_0()
                .p(px(14.))
                .gap(px(16.))
                .rounded(px(12.))
                .bg(cx.theme().tab_bar_segmented)
                .shadow(visual::inset(cx))
                .child(
                    div()
                        .font_semibold()
                        .child("Proposed regression test    ·    Not run"),
                )
                .child(
                    div()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(px(if inline { 13. } else { 15. }))
                        .line_height(px(24.))
                        .child(test.to_owned()),
                );
            return h_flex()
                .w_full()
                .gap(px(22.))
                .items_stretch()
                .when(!inline, gpui_kit::Styled::flex_col)
                .child(body)
                .child(evidence)
                .into_any_element();
        } else if let Some(plan) = &self.plan {
            return plan.render(cx).into_any_element();
        }
        div().into_any_element()
    }
}

const TEST_HEADING: &str = "\n## Proposed regression test\n";

fn plan_sections(text: &str) -> Option<(&str, &str)> {
    let (steps, example) = text.split_once(TEST_HEADING)?;
    (!example.trim().is_empty() && numbered_steps(steps)).then_some((steps, example))
}

// Compact details use Markdown, which joins adjacent lines into a paragraph.
// Keep aligned example rows together with their outcomes. Leave other
// Markdown (including fenced examples) to the usual renderer.
pub(in crate::app) fn plan_markdown(text: &str) -> std::borrow::Cow<'_, str> {
    let (steps, example) = text.split_once(TEST_HEADING).unwrap_or((text, ""));
    if !numbered_steps(steps) {
        return text.into();
    }
    let mut display = steps.replace('\n', "\n\n");
    if example.contains('\n') && http_examples(example) {
        display.push_str("\n\n**Proposed regression test** · Not run");
        for row in example.lines() {
            display.push_str("\n\n");
            display.push_str(row);
        }
    } else {
        display.push_str(&text[steps.len()..]);
    }
    display.into()
}

// Match a sequence of HTTP requests with expected status codes, optionally
// preceded by the initial state. Ordinary paragraphs can contain aligned
// spaces too, including inside multiline emphasis and code.
fn http_examples(example: &str) -> bool {
    let mut rows = example.lines().peekable();
    if rows.peek().is_some_and(|row| row.starts_with("Before  ")) {
        rows.next();
    }
    rows.peek().is_some()
        && rows.all(|row| {
            let Some((method, rest)) = row.split_once(" /") else {
                return false;
            };
            matches!(
                method,
                "GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE" | "OPTIONS"
            ) && rest.rsplit_once("  Expect ").is_some_and(|(_, status)| {
                status.len() == 3
                    && status
                        .parse::<u16>()
                        .is_ok_and(|code| (100..600).contains(&code))
            })
        })
}

fn numbered_steps(steps: &str) -> bool {
    !steps.is_empty()
        && steps.lines().enumerate().all(|(i, line)| {
            let Some((index, body)) = line.split_once("    ") else {
                return false;
            };
            let Some((title, detail)) = body.split_once(" — ") else {
                return false;
            };
            index.parse::<usize>().ok() == Some(i + 1)
                && !title.is_empty()
                && !detail.trim().is_empty()
        })
}
