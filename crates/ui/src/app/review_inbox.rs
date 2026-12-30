mod page;
mod question;

use super::{
    history::Navigation,
    runs::{ReviewItem, ReviewState, ReviewTarget},
    *,
};
use crate::components::tabbable_button;
use crate::components::visual::FloatingSurface as _;
use gpui_kit::{assets::IconName as Glyph, base::TestSupportExt as _, component::Disableable as _};

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub(super) enum ReviewInboxAction {
    Open,
    Close,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    let open = if cfg!(target_os = "macos") {
        "cmd-shift-i"
    } else {
        "ctrl-shift-i"
    };
    cx.bind_keys([
        KeyBinding::new(open, ReviewInboxAction::Open, None),
        KeyBinding::new("escape", ReviewInboxAction::Close, Some("ReviewInbox")),
    ]);
}

pub(super) struct ReviewInbox {
    focus: FocusHandle,
    entry_focus: FocusHandle,
    detail_focus: FocusHandle,
    message_focus: HashMap<magenta_core::MessageId, FocusHandle>,
    plan_focus: HashMap<std::path::PathBuf, HashMap<u64, FocusHandle>>,
    plans: Vec<(std::path::PathBuf, magenta_core::project_tasks::ProjectTask)>,
    loading_plans: Option<gpui_kit::Task<()>>,
    failed_boards: std::collections::HashSet<std::path::PathBuf>,
    initial_target: Option<ReviewTarget>,
    selected: Option<ReviewTarget>,
    resolved: bool,
    return_focus: Option<FocusHandle>,
    board_fallback: Option<FocusHandle>,
    question: Option<question::QuestionReply>,
}

impl ReviewInbox {
    fn can_open_plan(&self, root: &std::path::Path) -> bool {
        self.loading_plans.is_none() && !self.failed_boards.contains(root)
    }

    fn track_plan(&mut self, root: &std::path::Path, id: u64, cx: &gpui_kit::App) {
        let by_id = if let Some(handles) = self.plan_focus.get_mut(root) {
            handles
        } else {
            self.plan_focus.entry(root.to_owned()).or_default()
        };
        by_id.entry(id).or_insert_with(|| cx.focus_handle());
    }

    fn message_handle(&self, target: ReviewTarget) -> Option<&FocusHandle> {
        if self.initial_target == Some(target) {
            Some(&self.entry_focus)
        } else {
            self.message_focus.get(&target.message)
        }
    }
}

impl MainView {
    // The dialog and two-pane page have different element trees. Retain
    // keyboard identity by request even when a resize rebuilds the list.
    pub(super) fn sync_inbox_focus(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(inbox) = self.review_inbox.as_mut() else {
            return;
        };
        // Never transfer Enter from a disappeared row or detail to a
        // different request. Keep Escape and Tab inside the inbox.
        let available = |target: ReviewTarget| {
            self.response_runs
                .run_for_message(target.message)
                .is_some_and(|run| run.review_target() == target && run.inbox_state().is_some())
        };
        // Release the entry handle before Close inherits it. A deliberate
        // Tab back to Close must still work on the next frame.
        let lost_entry = inbox
            .initial_target
            .is_some_and(|target| !available(target));
        if lost_entry {
            inbox.initial_target = None;
        }
        let expired_row = inbox.message_focus.iter().any(|(&id, handle)| {
            handle.is_focused(window)
                && self
                    .response_runs
                    .run_for_message(id)
                    .is_none_or(|run| run.inbox_state().is_none())
        });
        if expired_row
            || (lost_entry && !inbox.resolved && inbox.entry_focus.is_focused(window))
            || (inbox.detail_focus.is_focused(window)
                && (Self::content_size(window).width < px(1150.)
                    || inbox.resolved
                    || !inbox
                        .selected
                        .or(inbox.initial_target)
                        .is_some_and(available)))
        {
            inbox.focus.focus(window, cx);
        }
        for &id in self.response_runs.runs.keys() {
            inbox
                .message_focus
                .entry(id)
                .or_insert_with(|| cx.focus_handle());
        }
        if let Some((root, tasks)) = self
            .project_tasks
            .as_ref()
            .and_then(project_tasks::TaskPanel::inbox_tasks)
        {
            for task in tasks
                .iter()
                .filter(|task| task.stage() == magenta_core::project_tasks::Stage::NeedsDecision)
            {
                inbox.track_plan(root, task.id(), cx);
            }
        }
    }

    pub(super) fn on_review_inbox_action(
        &mut self,
        action: ReviewInboxAction,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match action {
            ReviewInboxAction::Open => self.open_review_inbox(window, cx),
            ReviewInboxAction::Close => self.close_review_inbox(window, cx),
        }
    }

    pub(super) fn open_review_inbox(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_open_dialog(cx) {
            return;
        }
        let focus = cx.focus_handle();
        let entry_focus = cx.focus_handle().tab_stop(true);
        let initial_target = self.initial_review_target(window);
        let return_focus = window.focused(cx);
        let board_fallback = self
            .visible_task_board()
            .and_then(|p| p.inbox_fallback(window, cx));
        entry_focus.focus(window, cx);
        self.review_inbox = Some(ReviewInbox {
            focus,
            entry_focus,
            detail_focus: cx.focus_handle(),
            message_focus: HashMap::new(),
            plan_focus: HashMap::new(),
            initial_target,
            plans: Vec::new(),
            loading_plans: None,
            failed_boards: std::collections::HashSet::new(),
            selected: None,
            resolved: false,
            return_focus,
            board_fallback,
            question: None,
        });
        self.load_inbox_plans(window, cx);
        cx.notify();
    }

    fn initial_review_target(&self, window: &Window) -> Option<ReviewTarget> {
        // The two-column inbox previews the first code review on entry.
        let wide = Self::content_size(window).width >= px(1150.);
        self.response_runs
            .inbox_items()
            .into_iter()
            .filter(|item| item.state != ReviewState::Waiting)
            .min_by_key(|item| wide && item.state != ReviewState::PendingEdits)
            .map(|item| item.target)
    }

    pub(in crate::app) fn close_review_inbox(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(inbox) = self.review_inbox.take() {
            // An external decision can remove both the board inspector and
            // the task link above chat. Never focus a detached control.
            let present = |focus: &FocusHandle| self.focus_handle.contains(focus, window);
            let origin = inbox.return_focus.as_ref().unwrap_or(&self.focus_handle);
            if present(origin) {
                origin.focus(window, cx);
            } else if let Some(card) = inbox.board_fallback.filter(present) {
                card.focus(window, cx);
            } else {
                let editor = self.tab.composer.read(cx).editor_focus(cx);
                if present(&editor) {
                    editor.focus(window, cx);
                } else {
                    self.focus_handle.focus(window, cx);
                }
            }
            cx.notify();
        }
    }

    fn open_review_target(
        &mut self,
        target: ReviewTarget,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.storage_ready.is_ready() || self.review_inbox.is_none() {
            return;
        }
        if self.show_question_reply(target, window, cx) {
            return;
        }
        self.open_review_conversation(target, window, cx);
    }

    pub(super) fn visit_review_target(
        &mut self,
        target: ReviewTarget,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.storage_ready.is_ready() || !self.can_open_dialog(cx) {
            return;
        }
        let has_question = self
            .response_runs
            .run_for_message(target.message)
            .is_some_and(|run| {
                run.conversation.id == target.conversation && run.owner_question().is_some()
            });
        if has_question {
            self.open_review_inbox(window, cx);
            if self.show_question_reply(target, window, cx) {
                return;
            }
            self.close_review_inbox(window, cx);
        }
        self.start_navigation(Navigation::Review(target), window, cx);
    }

    fn open_review_conversation(
        &mut self,
        target: ReviewTarget,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.close_review_inbox(window, cx);
        self.start_navigation(Navigation::Review(target), window, cx);
    }

    pub(super) fn show_review_message(
        &mut self,
        message: magenta_core::MessageId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.reveal_chat(window, cx);
        self.tab.conversation.update(cx, |conversation, cx| {
            conversation.scroll_to_message(message, cx);
        });
        self.reveal_review_actions(message, window, cx);
        // Older pages omit the composer, which normally takes focus when a tab opens.
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    fn first_inbox_target(inbox: &ReviewInbox, items: &[ReviewItem<'_>]) -> Option<ReviewTarget> {
        inbox.initial_target.filter(|target| {
            items
                .iter()
                .any(|item| item.target == *target && item.state != ReviewState::Waiting)
        })
    }

    fn has_review_content(&self, items: &[ReviewItem<'_>]) -> bool {
        !items.is_empty()
            || !self.recent_decisions.is_empty()
            || self.pending_plans().next().is_some()
    }

    pub(super) fn render_review_inbox(
        &self,
        width: gpui_kit::Pixels,
        cx: &Context<'_, Self>,
    ) -> Option<AnyElement> {
        let inbox = self.review_inbox.as_ref()?;
        let mut items = self.response_runs.inbox_items();
        let focus_target = Self::first_inbox_target(inbox, &items);
        let unavailable_projects = self.response_runs.unavailable_review_projects();
        if width >= px(1150.) && inbox.question.is_none() && self.has_review_content(&items) {
            items.sort_by_key(|row| row.state != ReviewState::PendingEdits);
            return Some(self.inbox_page(inbox, &items, cx));
        }
        let height = self.compact_inbox_height(inbox, &items, !unavailable_projects.is_empty());
        let body = div()
            .id("review-inbox-items")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scrollbar()
            .px(px(12.))
            .py(px(8.))
            .when_some(inbox.question.as_ref(), |this, reply| {
                this.child(self.render_question_reply(reply, cx))
            })
            .when(inbox.question.is_none(), |this| {
                this.when(
                    items.is_empty()
                        && unavailable_projects.is_empty()
                        && self.pending_plans().next().is_none()
                        && inbox.loading_plans.is_none()
                        && inbox.failed_boards.is_empty(),
                    |this| this.child(self.empty_review_inbox(cx)),
                )
                .when(!unavailable_projects.is_empty(), |this| {
                    this.child(self.unavailable_review_projects(cx))
                })
                .child(self.review_groups(&items, inbox, cx))
                .children(self.recent_decisions.iter().map(|(title, status)| {
                    div()
                        .py(px(8.))
                        .text_color(cx.theme().muted_foreground)
                        .child(format!("{title} · {status}"))
                }))
            });

        Some(
            div()
                .id("review-inbox-overlay")
                .absolute()
                .inset_0()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .child(div().absolute().inset_0().on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|main, _, window, cx| {
                        main.close_review_inbox(window, cx);
                    }),
                ))
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .p(px(18.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            v_flex()
                                .id("review-inbox")
                                .debug_selector(|| "review-inbox".into())
                                .role(Role::Dialog)
                                .aria_label("Review inbox")
                                .track_focus(&inbox.focus)
                                .tab_group()
                                .key_context("ReviewInbox")
                                .focus_trap("review-inbox-focus", &inbox.focus)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .w_full()
                                .max_w(px(580.))
                                .h_full()
                                .max_h(px(height))
                                .min_h_0()
                                .floating_panel(cx)
                                .overflow_hidden()
                                .child(Self::review_inbox_header(
                                    (inbox.question.is_none() && focus_target.is_none())
                                        .then_some(&inbox.entry_focus),
                                    cx,
                                ))
                                .child(body),
                        ),
                )
                .into_any_element(),
        )
    }

    fn compact_inbox_height(
        &self,
        inbox: &ReviewInbox,
        items: &[ReviewItem<'_>],
        unavailable: bool,
    ) -> f32 {
        if inbox.question.is_some() || unavailable {
            return 448.;
        }
        let plans = self.pending_plans().count();
        match items.len() + plans {
            0 if self.recent_decisions.is_empty() => 300.,
            4.. => 480.,
            _ => 448.,
        }
    }

    fn review_groups(
        &self,
        items: &[ReviewItem<'_>],
        inbox: &ReviewInbox,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        v_flex()
            .w_full()
            .children([true, false].into_iter().filter_map(|attention| {
                let group = items
                    .iter()
                    .filter(|item| item.state.needs_attention() == attention);
                let count = group.clone().count()
                    + if attention {
                        self.pending_plans().count()
                    } else {
                        0
                    };
                (count > 0 || (attention && !inbox.failed_boards.is_empty())).then(|| {
                    let label = if attention {
                        "Needs attention"
                    } else {
                        "In progress"
                    };
                    v_flex()
                        .w_full()
                        .gap(px(4.))
                        .pb(px(6.))
                        .when(count > 0, |column| {
                            column.child(
                                h_flex()
                                    .items_center()
                                    .px(px(6.))
                                    .py(px(7.))
                                    .gap(px(7.))
                                    .id(("review-section", usize::from(attention)))
                                    .role(Role::Heading)
                                    .aria_label(format!("{label} · {count}"))
                                    .debug_selector(move || {
                                        format!("review-section-{attention}-{count}")
                                    })
                                    .text_color(cx.theme().muted_foreground)
                                    .child(div().font_medium().text_size(px(12.)).child(label))
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .px(px(5.))
                                            .rounded(px(4.))
                                            .bg(cx.theme().foreground.opacity(0.08))
                                            .child(count.to_string()),
                                    )
                                    .test_support(),
                            )
                        })
                        .children(group.map(|item| {
                            tabbable_button(
                                self.review_inbox_row(item, items, cx),
                                item.state != ReviewState::Waiting,
                            )
                            .with_focus(
                                if item.state == ReviewState::Waiting {
                                    None
                                } else {
                                    inbox.message_handle(item.target)
                                },
                            )
                        }))
                        .when(attention, |column| {
                            column.children(self.plan_options(true, cx))
                        })
                })
            }))
    }

    fn review_inbox_header(
        focus: Option<&FocusHandle>,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        h_flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(18.))
            .py(px(10.))
            .panel_header(cx)
            .child(
                h_flex()
                    .items_center()
                    .gap(px(9.))
                    .child(
                        Icon::new(Glyph::Inbox)
                            .size(px(17.))
                            .text_color(cx.theme().magenta),
                    )
                    .child(
                        div()
                            .font_semibold()
                            .text_size(px(16.))
                            .child("Review inbox"),
                    ),
            )
            .child(
                Button::new("close-review-inbox")
                    .accessibility_id("close-review-inbox")
                    .accessibility_label("Close review inbox")
                    .tooltip("Close review inbox")
                    .ghost()
                    .small()
                    .icon(IconName::Close)
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.close_review_inbox(window, cx);
                    }))
                    .map(|button| tabbable_button(button, true).with_focus(focus)),
            )
    }

    fn review_inbox_row(
        &self,
        item: &ReviewItem<'_>,
        items: &[ReviewItem<'_>],
        cx: &Context<'_, Self>,
    ) -> Button {
        let target = item.target;
        let state = item.state;
        let label = item.label();
        let origin = item.origin(items, self.sidebar.read(cx).projects());
        let title = self
            .sidebar
            .read(cx)
            .title_for(target.conversation)
            .unwrap_or_else(|| item.title.to_owned());
        let title = crate::components::conversation::polished_conversation_title(&title);
        let accessibility_label = format!("{title} · {origin} · {label}");
        let (icon, state_color) = match state {
            ReviewState::Approval => (Glyph::TriangleAlert, cx.theme().yellow),
            ReviewState::Question => (Glyph::MessageSquare, cx.theme().yellow),
            ReviewState::PendingEdits => (Glyph::GitCompare, cx.theme().yellow),
            ReviewState::DecisionUnsaved
            | ReviewState::ResponseUnsaved
            | ReviewState::ReviewFailed => (Glyph::CircleX, cx.theme().danger),
            ReviewState::Waiting => (Glyph::Clock, cx.theme().muted_foreground),
            ReviewState::Running => (Glyph::MessageSquare, cx.theme().blue),
            _ => (Glyph::RefreshCw, cx.theme().blue),
        };
        let id = target.message.0;
        let button = Button::new(("review-inbox-message", id))
            .debug_selector(move || format!("review-inbox-message-{id}"))
            .accessibility_id(format!("review-inbox-message-{id}"))
            .tooltip(accessibility_label.clone())
            .accessibility_label(accessibility_label)
            .on_click(cx.listener(move |main, _, window, cx| {
                main.open_review_target(target, window, cx);
            }));
        Self::compact_review_row(
            button,
            (icon, state_color),
            title,
            origin,
            label,
            state != ReviewState::Waiting,
            cx,
        )
    }

    fn compact_review_row(
        button: Button,
        (icon, state_color): (Glyph, gpui_kit::Hsla),
        title: String,
        origin: String,
        label: String,
        enabled: bool,
        cx: &Context<'_, Self>,
    ) -> Button {
        button
            .ghost()
            .w_full()
            .flex_none()
            .h(px(78.))
            .rounded(px(9.))
            .border_1()
            .border_color(cx.theme().border)
            .disabled(!enabled)
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(11.))
                    .child(
                        div()
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(8.))
                            .size(px(32.))
                            .bg(state_color.opacity(0.10))
                            .child(Icon::new(icon).size(px(16.)).text_color(state_color)),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .items_start()
                            .gap(px(2.))
                            .child(div().w_full().truncate().font_medium().child(title))
                            .child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(origin),
                            )
                            .child(
                                div()
                                    .w_full()
                                    .truncate()
                                    .text_size(px(12.))
                                    .text_color(cx.theme().secondary_foreground)
                                    .child(label),
                            ),
                    )
                    .when(enabled, |this| {
                        this.child(Icon::new(IconName::ChevronRight).xsmall())
                    }),
            )
    }

    fn empty_review_inbox(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let (icon, title, detail) = match self.storage_ready {
            StorageState::Ready => (
                Glyph::Inbox,
                "Nothing to review",
                "Active replies, owner questions, permission requests and proposed changes will appear here.",
            ),
            StorageState::Loading => (Glyph::Clock, "Checking saved reviews…", ""),
            StorageState::Failed => (
                Glyph::TriangleAlert,
                "Couldn’t load saved reviews",
                "Retry to check for unfinished work.",
            ),
        };
        crate::components::visual::empty_state(icon, title, detail, cx)
            .id("review-inbox-empty")
            .debug_selector(|| "review-inbox-empty".into())
            .role(Role::Status)
            .when(self.storage_ready == StorageState::Failed, |this| {
                this.child(self.review_discovery_retry(cx))
            })
    }

    fn unavailable_review_projects(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        v_flex()
            .id("review-inbox-unavailable")
            .gap(px(6.))
            .pb(px(10.))
            .text_size(px(12.))
            .child(
                h_flex()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .font_medium()
                            .child("Couldn’t check these projects for reviews"),
                    )
                    .child(self.review_discovery_retry(cx)),
            )
            .children(
                self.response_runs
                    .unavailable_review_projects()
                    .iter()
                    .map(|root| {
                        div()
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(root.display().to_string())
                    }),
            )
    }

    fn review_discovery_retry(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        Button::new("retry-review-discovery")
            .outline()
            .small()
            .label("Retry")
            .accessibility_label("Retry checking for saved reviews")
            .disabled(self.history_task.is_some())
            .on_click(cx.listener(|main, _, window, cx| {
                main.load_history(window, cx);
            }))
            .map(|button| tabbable_button(button, self.history_task.is_none()))
    }
}
