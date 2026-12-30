//! Selection previews a response without consuming its unread marker.
use super::*;
use crate::components::visual;

use magenta_core::project_tasks::{ProjectTask, Stage, TaskVersion};

impl MainView {
    pub(super) fn load_inbox_plans(&mut self, window: &Window, cx: &Context<'_, Self>) {
        // Only invalidate decisions that were already visible when this
        // read began. A newer local write must win over a delayed reply.
        let mut pending = self
            .project_tasks
            .as_ref()
            .and_then(project_tasks::TaskPanel::inbox_versions);
        let mut roots = self
            .sidebar
            .read(cx)
            .registered_projects()
            .into_iter()
            .map(|p| p.root)
            .collect::<Vec<_>>();
        roots.extend(
            self.open_tabs()
                .filter_map(|tab| tab.composer.read(cx).workspace_root()),
        );
        roots.sort();
        roots.dedup();
        let Some(inbox) = self.review_inbox.as_mut().filter(|_| !roots.is_empty()) else {
            return;
        };
        let store = self.task_store.clone();
        inbox.loading_plans = Some(cx.spawn_in(window, async move |view, w| {
            let (plans, errors, obsolete) = w
                .background_executor()
                .spawn(async move {
                    let mut plans = Vec::new();
                    let mut errors = std::collections::HashSet::new();
                    let mut obsolete = None;
                    for root in roots {
                        if let Ok(board) = store.load(&root) {
                            if pending.as_ref().is_some_and(|(path, _)| path == &root)
                                && let Some((path, mut versions)) = pending.take()
                            {
                                for task in board.tasks() {
                                    if versions.get(&task.id()) == Some(&task.version()) {
                                        versions.remove(&task.id());
                                    }
                                }
                                obsolete = Some((path, versions));
                            }
                            plans.extend(
                                board
                                    .tasks()
                                    .iter()
                                    .filter(|t| t.stage() == Stage::NeedsDecision)
                                    .map(|t| (root.clone(), t.clone())),
                            );
                        } else {
                            errors.insert(root);
                        }
                    }
                    (plans, errors, obsolete)
                })
                .await;
            _ = view.update_in(w, |m, _, cx| {
                if let Some(i) = &mut m.review_inbox {
                    if let (Some(panel), Some((path, versions))) = (&mut m.project_tasks, obsolete)
                    {
                        panel.retire_inbox_versions(&path, versions);
                    }
                    for (root, task) in &plans {
                        i.track_plan(root, task.id(), cx);
                    }
                    i.plans = plans;
                    i.failed_boards = errors;
                    i.loading_plans = None;
                    cx.notify();
                }
            });
        }));
    }
    pub(in crate::app) fn pending_plans(
        &self,
    ) -> impl Iterator<Item = (&std::path::Path, &ProjectTask)> {
        let panel = self.project_tasks.as_ref();
        panel
            .and_then(project_tasks::TaskPanel::inbox_tasks)
            .into_iter()
            .flat_map(move |(root, tasks)| {
                tasks
                    .iter()
                    .filter(move |task| {
                        task.stage() == Stage::NeedsDecision
                            && panel.is_none_or(|p| !p.outdated(task))
                    })
                    .map(move |task| (root, task))
            })
            .chain(
                self.review_inbox
                    .iter()
                    .flat_map(|inbox| &inbox.plans)
                    .filter(move |(root, saved)| {
                        panel.is_none_or(|p| p.show_saved_plan(root, saved))
                    })
                    .map(|(root, task)| (root.as_path(), task)),
            )
    }

    pub(super) fn plan_options(&self, compact: bool, cx: &Context<'_, Self>) -> Vec<AnyElement> {
        let plans = self.pending_plans().collect::<Vec<_>>();
        let peers = plans.iter().map(|(p, _)| *p).chain(
            self.sidebar
                .read(cx)
                .projects()
                .iter()
                .map(|p| p.root.as_path()),
        );
        let mut options = plans
            .iter()
            .enumerate()
            .map(|(index, (path, task))| {
                let project = crate::components::sidebar::project_suffix(path, &peers);
                self.plan_option(index, path, project, task, compact, cx)
            })
            .collect::<Vec<_>>();
        if self
            .review_inbox
            .as_ref()
            .is_some_and(|i| !i.failed_boards.is_empty())
        {
            let warning = "Some project plans could not be read. Reopen the inbox to retry.";
            options.push(
                div()
                    .id("inbox-plan-error")
                    .debug_selector(|| "inbox-plan-error".into())
                    .role(Role::Alert)
                    .aria_label(warning)
                    .text_color(cx.theme().warning)
                    .child(warning)
                    .into_any_element(),
            );
        }
        options
    }
    fn inbox_items(
        &self,
        inbox: &ReviewInbox,
        items: &[ReviewItem<'_>],
        selected: Option<&ReviewItem<'_>>,
        cx: &Context<'_, Self>,
    ) -> (AnyElement, AnyElement) {
        let mut list = v_flex()
            .id("review-inbox-items")
            .flex_1()
            .min_h_0()
            .overflow_y_scrollbar()
            // Keep the outer keyboard focus stroke inside the scroll clip.
            .p(px(4.))
            .gap(px(10.));
        let detail = if inbox.resolved {
            list = list.children(self.recent_decisions.iter().map(|(title, status)| {
                v_flex()
                    .gap(px(8.))
                    .p(px(20.))
                    .child(div().font_medium().child(title.clone()))
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .child(status.clone()),
                    )
            }));
            v_flex()
                .flex_1()
                .p(px(64.))
                .child("Saved workspace decisions in this window")
                .into_any_element()
        } else {
            if !self.response_runs.unavailable_review_projects().is_empty() {
                list = list.child(self.unavailable_review_projects(cx));
            }
            list = list
                .children(items.iter().filter(|r| r.state.needs_attention()).map(|r| {
                    self.inbox_option(r, items, selected.is_some_and(|s| s.target == r.target), cx)
                }))
                .children(self.plan_options(false, cx))
                .when(items.iter().any(|r| !r.state.needs_attention()), |v| {
                    v.child(
                        div()
                            .mt(px(12.))
                            .px(px(16.))
                            .text_color(cx.theme().muted_foreground)
                            .font_medium()
                            .child("Other activity"),
                    )
                })
                .children(
                    items
                        .iter()
                        .filter(|r| !r.state.needs_attention())
                        .map(|r| {
                            self.inbox_option(
                                r,
                                items,
                                selected.is_some_and(|s| s.target == r.target),
                                cx,
                            )
                        }),
                );
            selected.map_or_else(
                || {
                    div()
                        .flex_1()
                        .p(px(60.))
                        .child(if items.is_empty() {
                            "Open a task to inspect its current plan and reviewer feedback."
                        } else {
                            "Select a request to see its details."
                        })
                        .into_any_element()
                },
                |r| self.inbox_detail(inbox, r, items, cx),
            )
        };

        (list.into_any_element(), detail)
    }

    pub(super) fn inbox_page(
        &self,
        inbox: &ReviewInbox,
        items: &[ReviewItem<'_>],
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let pending = items.iter().filter(|r| r.state.needs_attention()).count()
            + self.pending_plans().count();
        let selected = items
            .iter()
            .find(|r| inbox.selected.or(inbox.initial_target) == Some(r.target));
        let toggle = |key: &'static str, label: String, resolved: bool| {
            tabbable_button(
                Button::new(key)
                    .ghost()
                    .label(label)
                    .selected(inbox.resolved == resolved)
                    .on_click(cx.listener(move |m, _, _, cx| {
                        if let Some(i) = &mut m.review_inbox {
                            i.resolved = resolved;
                            cx.notify();
                        }
                    })),
                true,
            )
        };
        let close = Button::new("close-review-inbox")
            .ghost()
            .icon(IconName::Close)
            .accessibility_label("Close review inbox")
            .tooltip("Close (Esc)")
            .on_click(cx.listener(|m, _, w, cx| m.close_review_inbox(w, cx)));
        let (list, detail) = self.inbox_items(inbox, items, selected, cx);
        h_flex()
            .id("review-inbox")
            .debug_selector(|| "review-inbox".into())
            .role(Role::Dialog)
            .aria_label("Review inbox")
            .track_focus(&inbox.focus)
            .tab_group()
            .key_context("ReviewInbox")
            .focus_trap("review-inbox-focus", &inbox.focus)
            .absolute()
            .top(crate::components::titlebar::TITLE_BAR_HEIGHT)
            .left(Self::rail_width(px(1160.)))
            .right_0()
            .bottom_0()
            .items_stretch()
            .bg(cx.theme().background)
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                v_flex()
                    .w(px(476.))
                    .flex_none()
                    .bg(cx.theme().sidebar)
                    .border_r_1()
                    .border_color(cx.theme().border)
                    .px(px(14.))
                    .py(px(32.))
                    .gap(px(22.))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .px(px(18.))
                            .child(
                                div()
                                    .text_size(px(33.))
                                    .font_family(crate::settings::display_font(cx))
                                    .font_semibold()
                                    .child("Review inbox"),
                            )
                            .child(
                                tabbable_button(close, true).with_focus(
                                    (inbox.resolved
                                        || Self::first_inbox_target(inbox, items).is_none())
                                    .then_some(&inbox.entry_focus),
                                ),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap(px(24.))
                            .pl(px(16.))
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .child(toggle(
                                "inbox-pending",
                                format!("Pending    {pending}"),
                                false,
                            ))
                            .child(toggle("inbox-resolved", "Resolved".into(), true)),
                    )
                    .child(list),
            )
            .child(detail)
            .into_any_element()
    }

    fn plan_option(
        &self,
        index: usize,
        path: &std::path::Path,
        project: &std::path::Path,
        task: &ProjectTask,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let root = path.to_owned();
        let id = task.id();
        let focus = self
            .review_inbox
            .as_ref()
            .and_then(|i| i.plan_focus.get(path))
            .and_then(|by_id| by_id.get(&id));
        let version: TaskVersion = task.version();
        let project = project.to_string_lossy();
        let title = task.brief().lines().next().unwrap_or_default().to_owned();
        let revision = task.steps().len() / 3 + 1;
        let inbox = self.review_inbox.as_ref();
        let ready = inbox.is_some_and(|i| i.can_open_plan(path));
        let failed = inbox.is_some_and(|i| i.failed_boards.contains(path));
        let color = if failed {
            cx.theme().warning
        } else {
            cx.theme().blue
        };
        let status = if ready {
            let task = if compact { "" } else { "Task " };
            format!("Review plan · {task}#{id} · v{revision}")
        } else if failed {
            format!("Plan #{id} unavailable")
        } else {
            format!("Checking plan #{id}…")
        };
        let label = if ready {
            format!("Task plan · {project} · #{id} · revision {revision}   {title}")
        } else {
            format!("{status} · {project} · {title}")
        };
        let b = Button::new(("inbox-plan", index))
            .disabled(!ready)
            .debug_selector(move || format!("inbox-plan-{index}"))
            .tooltip(project.to_string())
            .accessibility_label(label)
            .on_click(cx.listener(move |m, _, w, cx| {
                if ready
                    && m.review_inbox
                        .as_ref()
                        .is_some_and(|i| i.can_open_plan(&root))
                {
                    m.close_review_inbox(w, cx);
                    m.open_inbox_plan(&root, project_tasks::PlanLink { id, version }, w, cx);
                }
            }));
        let b = if compact {
            Self::compact_review_row(
                b,
                (Glyph::ListTodo, color),
                title,
                project.to_string(),
                status,
                ready,
                cx,
            )
        } else {
            b.ghost().h(px(104.)).flex_none().w_full().child(
                v_flex()
                    .items_start()
                    .w_full()
                    .px(px(10.))
                    .gap(px(8.))
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_color(color)
                            .child(format!("Task plan   ·   {project}")),
                    )
                    .child(
                        div()
                            .w_full()
                            .text_size(px(18.))
                            .font_semibold()
                            .truncate()
                            .child(title),
                    )
                    .child(div().text_color(cx.theme().muted_foreground).child(status)),
            )
        };
        tabbable_button(b, ready)
            .with_focus(focus)
            .into_any_element()
    }

    fn inbox_option(
        &self,
        item: &ReviewItem<'_>,
        items: &[ReviewItem<'_>],
        selected: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let origin = item.origin(items, self.sidebar.read(cx).projects());
        let target = item.target;
        let id = target.message.0;
        let enabled = item.state != ReviewState::Waiting;
        let title = self
            .sidebar
            .read(cx)
            .title_for(target.conversation)
            .unwrap_or_else(|| item.title.into());
        let kind = match item.state {
            ReviewState::PendingEdits => "Code change",
            ReviewState::Approval => "Permission",
            _ => item.state.label(),
        };
        let status = item.label();
        let b = Button::new(("review-inbox-message", id))
            .debug_selector(move || format!("review-inbox-message-{id}"))
            .accessibility_label(format!("{title} · {origin} · {status}"))
            .tooltip(item.with_operation(origin.clone()))
            .ghost()
            .w_full()
            .flex_none()
            .h(px(104.))
            .rounded(px(13.))
            .disabled(!enabled)
            .selected(selected)
            .when(selected, |v| {
                v.bg(cx.theme().tab_active)
                    .child(visual::selection_mark(cx))
            })
            .child(
                v_flex()
                    .w_full()
                    .gap(px(8.))
                    .px(px(10.))
                    .child(
                        div()
                            .truncate()
                            .text_color(if item.state == ReviewState::Approval {
                                cx.theme().warning
                            } else {
                                cx.theme().magenta
                            })
                            .child(format!("{kind}    ·    {origin}")),
                    )
                    .child(
                        div()
                            .truncate()
                            .font_semibold()
                            .text_size(px(18.))
                            .child(title),
                    )
                    .when(status != kind, |body| {
                        body.child(
                            div()
                                .truncate()
                                .text_color(cx.theme().secondary_foreground)
                                .child(status),
                        )
                    }),
            )
            .on_click(cx.listener(move |m, _, _, cx| {
                if let Some(i) = &mut m.review_inbox {
                    i.selected = Some(target);
                    cx.notify();
                }
            }));
        let focus = self
            .review_inbox
            .as_ref()
            .filter(|_| enabled)
            .and_then(|inbox| inbox.message_handle(target));
        tabbable_button(b, enabled)
            .with_focus(focus)
            .raised(selected)
            .into_any_element()
    }

    fn inbox_delta(&self, target: ReviewTarget, cx: &gpui_kit::App) -> Option<AnyElement> {
        if self.tab.id == Some(target.conversation)
            && let Some((path, raw, patch, _)) = self
                .tab
                .workbench
                .as_ref()
                .and_then(|w| w.read(cx).proposal(target.message))
        {
            return Some(
                visual::decision(cx)
                    .py(px(18.))
                    .child(
                        div()
                            .px(px(22.))
                            .pb(px(14.))
                            .font_semibold()
                            .child(path.to_string()),
                    )
                    .children(
                        patch
                            .lines
                            .iter()
                            .filter(|line| line.new.is_none() || line.old.is_none())
                            .take(8)
                            .map(|line| {
                                let (sign, ink) = if line.old.is_none() {
                                    ("+", cx.theme().success)
                                } else {
                                    ("−", cx.theme().danger)
                                };
                                div()
                                    .bg(ink.opacity(0.12))
                                    .py(px(6.))
                                    .px(px(20.))
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .child(format!("{sign}   {}", &raw[line.text.clone()]))
                            }),
                    )
                    .into_any_element(),
            );
        }
        None
    }

    fn inbox_dialogue<B: gpui_kit::ParentElement>(
        &self,
        mut body: B,
        run: &crate::app::runs::ResponseRun,
        cx: &gpui_kit::App,
    ) -> B {
        if let Some(q) = &run.user {
            body = body.child(
                visual::dialogue("inbox-question", true, cx)
                    .text_size(visual::body_size(cx))
                    .child(q.message.content.clone()),
            );
        }
        if !run.assistant.message.content.is_empty() {
            body = body.child(
                self.reply_bubble("inbox-answer", run, px(18.), cx).child(
                    div()
                        .text_size(visual::body_size(cx))
                        .line_height(visual::body_leading(cx))
                        .child(run.assistant.message.content.clone()),
                ),
            );
        }
        body
    }
    fn inbox_detail(
        &self,
        inbox: &ReviewInbox,
        item: &ReviewItem<'_>,
        items: &[ReviewItem<'_>],
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let target = item.target;
        let run = self
            .response_runs
            .run_for_message(target.message)
            .filter(|r| r.conversation.id == target.conversation);
        let mut body = v_flex()
            .min_h_0()
            .flex_1()
            .overflow_y_scrollbar()
            .gap(px(22.))
            .px(px(30.))
            .py(px(22.))
            .child(
                div()
                    .font_family(cx.theme().mono_font_family.clone())
                    .child(item.origin(items, self.sidebar.read(cx).projects())),
            )
            .child(
                div().text_size(px(33.)).font_semibold().child(
                    self.sidebar
                        .read(cx)
                        .title_for(target.conversation)
                        .unwrap_or_else(|| item.title.to_owned()),
                ),
            );
        if let Some(run) = run {
            body = self.inbox_dialogue(body, run, cx);
            if let Some((_, request)) = &run.pending_approval {
                body = body.child(
                    visual::decision(cx)
                        .p(px(24.))
                        .gap(px(18.))
                        .child(
                            div()
                                .font_family(cx.theme().mono_font_family.clone())
                                .child(match &request.subject {
                                    magenta_core::AgentApprovalSubject::Command(cmd) => {
                                        cmd.display()
                                    }
                                    magenta_core::AgentApprovalSubject::Workspace {
                                        path, ..
                                    } => {
                                        format!("{} · {path}", request.tool_name)
                                    }
                                }),
                        )
                        .child(request.reason.clone()),
                );
            }
            if item.state == ReviewState::PendingEdits {
                body = body.children(self.inbox_delta(target, cx));
            }
        }
        let enabled = item.state != ReviewState::Waiting;
        let action = match item.state {
            ReviewState::PendingEdits => "Review changes",
            ReviewState::Approval => "Review permission",
            ReviewState::Question => "Answer question",
            _ => "Open conversation",
        };
        let open = Button::new("review-open")
            .primary()
            .disabled(!enabled)
            .h(px(48.))
            .label(action)
            .accessibility_label(format!(
                "{action} · {}",
                item.with_operation(item.origin(items, self.sidebar.read(cx).projects()))
            ))
            .on_click(cx.listener(move |m, _, w, cx| m.open_review_target(target, w, cx)));
        v_flex()
            .min_w_0()
            .flex_1()
            .p(px(34.))
            .gap(px(20.))
            .child(body)
            .child(
                visual::decision(cx).p(px(26.)).child(
                    h_flex()
                        .gap(px(18.))
                        .items_center()
                        .child(div().flex_1().min_w_0().child(item.status_label()))
                        .child(
                            tabbable_button(open, enabled)
                                .with_focus(Some(&inbox.detail_focus))
                                .raised(true),
                        ),
                ),
            )
            .into_any_element()
    }
}
