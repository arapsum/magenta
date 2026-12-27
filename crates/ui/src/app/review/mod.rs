//! A reading view of the active response. The response coordinator still
//! owns each decision, the workbench owns the raw patch and the tab owns input.
use super::*;
use crate::components::{
    agent_workbench::proposal::Projection,
    conversation::{WorkspaceReviewAction, WorkspaceReviewStatus},
    evidence::Connection,
    tabbable_button, visual,
};
use gpui_kit::{
    App, Pixels, assets::IconName as Glyph, base::ElementExt as _, component::Disableable as _,
};
use magenta_core::{AgentApprovalDecision, AgentApprovalRequest, AgentApprovalSubject, MessageId};
use runs::ResponseRun;

mod patch;
pub(super) use patch::Results;
#[cfg(test)]
pub(super) use patch::Test;
mod permission;

#[derive(Default)]
pub(super) struct Reading {
    pub(super) raw: Option<MessageId>,
    pub(super) focused: Option<MessageId>,
    tests: Option<MessageId>,
    pub(super) results: Option<Results>,
    diff_focus: Option<gpui_kit::FocusHandle>,
    previous_focus: Option<gpui_kit::FocusHandle>,
    pub(super) requested: Option<(MessageId, String)>,
}

enum Request<'a> {
    Change {
        path: &'a str,
        raw: &'a str,
        patch: &'a Projection,
        hunk: usize,
        paths: Vec<String>,
    },
    Permission(&'a AgentApprovalRequest),
}

impl MainView {
    fn review_request<'a>(&'a self, cx: &'a App) -> Option<(&'a ResponseRun, Request<'a>)> {
        if self.configuration.is_some()
            || self.coding_agents.visible()
            || self.thread_find.conversation.is_some()
            || self.visible_task_board().is_some()
            || self.notes.as_ref().is_some_and(|n| n.docked)
        {
            return None;
        }
        let run = self.response_runs.run_for_conversation(self.tab.id?)?;
        if self.dock.review.raw == Some(run.assistant_id()) || run.is_unsaved() {
            return None;
        }
        let root = self.tab.composer.read(cx).workspace_root()?;
        if run.conversation.workspace_root.as_ref() != Some(&root) {
            return None;
        }
        if let Some((id, request)) = &run.pending_approval
            && *id == run.assistant_id()
        {
            return Some((run, Request::Permission(request)));
        }
        if !self.tab.workbench_open || run.is_active() {
            return None;
        }
        let controller = run.controller.as_ref()?;
        if !controller.is_workspace_review_for(run.assistant_id())
            || controller.unsaved_review_decision().is_some()
        {
            return None;
        }
        let bench = self.tab.workbench.as_ref()?.read(cx);
        if bench.project_git()?.0 != root || bench.expanded_view() {
            return None;
        }
        let (path, raw, delta, hunk) = bench.proposal(run.assistant_id())?;
        let paths = controller.recovered_workspace_paths()?.to_vec();
        if !paths.iter().any(|p| p == path) {
            return None;
        }
        Some((
            run,
            Request::Change {
                path,
                raw,
                patch: delta,
                hunk,
                paths,
            },
        ))
    }

    pub(super) fn focused_review(&self, cx: &App) -> bool {
        self.review_request(cx)
            .is_some_and(|(run, request)| match request {
                Request::Permission(p) => !self.permission_beside_source(p, cx),
                Request::Change { .. } => self.dock.review.focused == Some(run.assistant_id()),
            })
    }

    pub(super) fn focus_change(
        &mut self,
        id: MessageId,
        focused: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .review_request(cx)
            .is_some_and(|(r, _)| r.assistant_id() == id)
        {
            self.dock.review.focused = focused.then_some(id);
            if focused {
                self.dock.review.previous_focus = window.focused(cx);
                let handle = cx.focus_handle().tab_stop(true);
                handle.focus(window, cx);
                self.dock.review.diff_focus = Some(handle);
            } else {
                self.dock.review.diff_focus = None;
                if let Some(previous) = self.dock.review.previous_focus.take() {
                    previous.focus(window, cx);
                } else {
                    self.focus_conversation_input(window, cx);
                }
            }
            cx.notify();
        }
    }

    pub(super) fn review_section(&self, cx: &App) -> Option<bool> {
        self.review_request(cx)
            .map(|(_, r)| matches!(r, Request::Permission(_)))
    }

    pub(super) fn leave_review_summary(&mut self, cx: &App) {
        if let Some((run, _)) = self.review_request(cx) {
            self.dock.review.raw = Some(run.assistant_id());
        }
    }

    pub(super) fn sync_contextual_review(&self, compact: bool, cx: &mut Context<'_, Self>) {
        let link = (!compact && !self.focused_review(cx))
            .then(|| self.review_request(cx))
            .flatten()
            .and_then(|(run, request)| {
                let Request::Change {
                    path, patch, hunk, ..
                } = request
                else {
                    return None;
                };
                let line = patch
                    .anchor(hunk)
                    .and_then(|index| patch.lines.get(index)?.new);
                Some((run.assistant_id(), path, line))
            });
        if self
            .tab
            .conversation
            .read(cx)
            .context_change
            .as_ref()
            .map(|(id, p, n)| (*id, p.as_str(), *n))
            != link
        {
            let owned = link.map(|(id, path, n)| (id, path.to_owned(), n));
            self.tab.conversation.update(cx, |chat, cx| {
                chat.context_change = owned;
                cx.notify();
            });
        }
    }

    pub(super) fn reveal_change(
        &self,
        id: MessageId,
        path: &str,
        line: usize,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self
            .tab
            .id
            .and_then(|t| self.response_runs.run_for_conversation(t))
            .is_none_or(|r| r.assistant_id() != id)
        {
            return;
        }
        if let Some(bench) = &self.tab.workbench
            && bench.read(cx).proposal(id).is_some_and(|(p, ..)| p == path)
        {
            bench.update(cx, |b, cx| {
                b.jump_to_proposal(path, line, window, cx);
            });
            if let Some((_, _, p, _)) = bench.read(cx).proposal(id)
                && let Some(row) = p.lines.iter().position(|r| r.new == Some(line))
            {
                p.scroll.scroll_to_item(row);
            }
            cx.notify();
        }
    }

    fn review_link(
        id: MessageId,
        path: &str,
        line: usize,
        connection: &Connection,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let to = connection.to.clone();
        let path = path.to_owned();

        let text = format!("{path}:{line}");
        tabbable_button(
            Button::new("review-source")
                .ghost()
                .p_0()
                .self_start()
                .accessibility_label(text.clone())
                .child(
                    h_flex()
                        .gap(px(12.))
                        .items_center()
                        .on_prepaint(move |bounds, _, _| to.set(Some(bounds)))
                        .pl(px(22.))
                        .font_family(cx.theme().mono_font_family.clone())
                        .font_semibold()
                        .text_size(px(16.))
                        .text_color(cx.theme().magenta)
                        .child(text)
                        .child(Icon::new(Glyph::ArrowUpRight)),
                )
                .on_click(cx.listener(move |m, _, w, cx| {
                    m.reveal_change(id, &path, line, w, cx);
                })),
            true,
        )
        .into_any_element()
    }

    pub(super) fn review_panes(
        &self,
        window: &Window,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let (run, request) = self.review_request(cx)?;
        let id = run.assistant_id();
        let link = Connection::default();
        let focused = self.focused_review(cx);
        let width = self.panel_width(Self::content_size(window).width, cx);
        let left = self.dock_width(window, cx);
        let (primary, jump, card) = match request {
            Request::Change {
                path,
                raw,
                patch: delta,
                hunk,
                paths,
            } => {
                let row = delta.anchor(hunk).and_then(|i| delta.lines.get(i));
                let jump = row
                    .and_then(|r| r.new)
                    .map(|line| Self::review_link(id, path, line, &link, cx));
                let page = self.patch_page(
                    run,
                    patch::File {
                        path,
                        raw,
                        diff: delta,
                        hunk,
                        paths: &paths,
                    },
                    &link,
                    left,
                    cx,
                );
                (
                    page,
                    jump,
                    Self::patch_decision(
                        run,
                        &paths,
                        if focused { width - left } else { left },
                        cx,
                    ),
                )
            }
            Request::Permission(request) if !focused => {
                let panel = self.tab.workbench.as_ref()?;
                let card = Self::permission_decision(run, request, cx);
                let chat = self.review_dock(run, None, card, Self::content_size(window).height, cx);
                let files = v_flex()
                    .size_full()
                    .min_w_0()
                    .min_h_0()
                    .child(self.file_tabs(left, cx))
                    .child(div().flex_1().w_full().min_h_0().child(panel.clone()));
                return Some(self.beside_chat(chat, files.into_any_element(), width, left, cx));
            }
            Request::Permission(request) => self.permission_page(run, request, &link, cx)?,
        };
        if !focused {
            let chat = self.tab.conversation.clone().into_any_element();
            let tools = v_flex()
                .size_full()
                .min_w_0()
                .min_h_0()
                .bg(visual::canvas(cx))
                .child(self.change_tabs(left, cx))
                .child(div().flex_1().min_h_0().w_full().child(primary))
                .child(div().px(px(16.)).pb(px(18.)).pt(px(10.)).child(card));
            return Some(self.beside_chat(chat, tools.into_any_element(), width, left, cx));
        }
        let right = self.review_dock(run, jump, card, Self::content_size(window).height, cx);
        Some(
            div()
                .size_full()
                .relative()
                .child(self.split_tools(primary, right, width, cx))
                .child(link.paint(cx))
                .into_any_element(),
        )
    }

    // A recovered answer can predate a change to the conversation model.
    pub(super) fn reply_bubble(
        &self,
        id: &'static str,
        run: &ResponseRun,
        size: Pixels,
        cx: &App,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let generation = &run.assistant.generation;
        let model =
            gpui_kit::SharedString::from(crate::components::model_label(generation, &self.models));
        let label = model.clone();
        visual::reply(id, &model, cx)
            .debug_selector(move || format!("reply-model-{label}"))
            .child(
                h_flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(9.))
                    .child(crate::components::model_icon(generation).size(size))
                    .child(div().min_w_0().truncate().font_semibold().child(model)),
            )
    }

    fn review_dock(
        &self,
        run: &ResponseRun,
        jump: Option<AnyElement>,
        decision: AnyElement,
        height: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let question = run.user.as_ref().map(|m| m.message.content.clone());
        let content = v_flex()
            .w_full()
            .gap(px(12.))
            .px(px(2.))
            .pt(px(22.))
            .pb(px(16.))
            .when_some(question, |v, prompt| {
                v.child(visual::dialogue("review-prompt", true, cx).child(prompt))
            })
            .child(
                self.reply_bubble("review-response", run, px(18.), cx)
                    .child(run.assistant.message.content.clone())
                    .children(jump)
                    .child(
                        gpui_kit::component::clipboard::Clipboard::new("copy-review-reply")
                            .value(run.assistant.message.content.clone())
                            .tooltip("Copy reply"),
                    ),
            );

        let dock = v_flex()
            .id("decision-dock")
            .debug_selector(|| "decision-dock".into())
            .size_full()
            .min_h_0()
            .min_w_0()
            .bg(visual::canvas(cx))
            .border_l_1()
            .border_color(cx.theme().border);
        if run.pending_approval.is_some() && height < px(760.) {
            return dock
                .child(permission::ShortPermissionPane {
                    id: run.assistant_id(),
                    context: content,
                    decision,
                    composer: self.tab.composer.clone().into_any_element(),
                })
                .into_any_element();
        }

        let body = v_flex()
            .w_full()
            .min_h_0()
            .flex_1()
            .px(px(14.))
            .pb(px(24.))
            .gap(px(20.))
            .text_size(visual::body_size(cx))
            .line_height(visual::body_leading(cx))
            .font_family(crate::settings::reading_font(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scrollbar()
                    .child(content),
            )
            .child(decision)
            .child(self.tab.composer.clone());
        dock.child(if height < px(615.) {
            div()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .child(body.min_h(px(650.)))
                .into_any_element()
        } else {
            body.into_any_element()
        })
        .into_any_element()
    }

    fn apply_summary(paths: &[String], failure: bool) -> String {
        if failure {
            "Review could not finish. Check the project and retry.".to_owned()
        } else if paths.len() == 1 {
            format!(
                "Your working files are unchanged. Applying updates {} without committing.",
                paths[0]
            )
        } else {
            format!(
                "Apply all {} proposed changes without a commit. Discard abandons this proposal.",
                paths.len()
            )
        }
    }

    fn patch_decision(
        run: &ResponseRun,
        paths: &[String],
        width: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        use WorkspaceReviewAction::{Apply, Discard};
        let id = run.assistant_id();
        let busy = matches!(
            run.workspace_review_status,
            Some(WorkspaceReviewStatus::Running(_))
        );
        let failure = matches!(
            run.workspace_review_status,
            Some(WorkspaceReviewStatus::Failed(_))
        );
        let retry =
            |which| run.workspace_review_status == Some(WorkspaceReviewStatus::Failed(which));
        let explanation = Self::apply_summary(paths, failure);
        let inline = width >= px(674.) && !failure && cx.theme().font_size <= px(17.);
        let action = |key: &'static str, label: &'static str, which| {
            let b = Button::new(key)
                .debug_selector(move || key.into())
                .label(label)
                .accessibility_label(label)
                .disabled(busy)
                .h(px(46.))
                .rounded(px(9.))
                .when(width >= px(410.) && !inline, gpui_kit::Styled::flex_1)
                .when(width < px(410.), |b| b.w_full().flex_none())
                .text_size(px(16.))
                .when(which == Apply, |b| b.primary().icon(IconName::Check))
                .when(which == Discard, |b| b.bg(cx.theme().button))
                .on_click(cx.listener(move |m, _, w, cx| {
                    if m.tab
                        .id
                        .and_then(|t| m.response_runs.run_for_conversation(t))
                        .is_some_and(|r| r.assistant_id() == id)
                    {
                        m.resolve_workspace_review(id, which, w, cx);
                    }
                }));
            tabbable_button(b, !busy).raised(true)
        };
        let heading = h_flex()
            .gap(px(10.))
            .items_center()
            .child(
                Icon::new(Glyph::Bookmark)
                    .text_color(cx.theme().magenta)
                    .size(px(21.)),
            )
            .child(div().text_size(px(18.)).font_semibold().child(if busy {
                "Updating review…"
            } else {
                "Review changes"
            }));
        let actions = h_flex()
            .when(width < px(410.), gpui_kit::Styled::flex_col)
            .when(!inline, gpui_kit::Styled::w_full)
            .gap(px(12.))
            .child(action(
                "workspace-review-discard",
                if retry(Discard) {
                    "Retry discard"
                } else if inline {
                    "Discard"
                } else {
                    "Discard changes"
                },
                Discard,
            ))
            .child(action(
                "workspace-review-primary",
                if retry(Apply) {
                    "Retry apply"
                } else {
                    "Apply changes"
                },
                Apply,
            ));
        let details = v_flex().min_w_0().gap(px(4.)).child(heading).child(
            div()
                .text_color(cx.theme().muted_foreground)
                .text_size(px(15.))
                .line_height(px(21.))
                .max_h(px(80.))
                .overflow_y_scrollbar()
                .child(explanation),
        );
        visual::decision(cx)
            .w_full()
            .flex_none()
            .px(px(16.))
            .py(px(14.))
            .gap(px(12.))
            .when(inline, |v| v.flex_row().items_center().justify_between())
            .child(details.when(inline, gpui_kit::Styled::flex_1))
            .child(actions)
            .into_any_element()
    }
}
