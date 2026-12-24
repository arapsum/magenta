use super::*;
use gpui_kit::component::Disableable as _;
use magenta_core::{ConversationMatch, MessageId, MessageRole};

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub(super) enum FindInThread {
    Open,
    PreviousQuestion,
    NextQuestion,
    Close,
    Previous,
    Next,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    let shortcut = if cfg!(target_os = "macos") {
        "cmd-f"
    } else {
        "ctrl-f"
    };
    let outside_editors = Some("!AgentWorkbench && !AttachmentPreview");
    let find_input = Some("ThreadFind > Input");
    cx.bind_keys([
        KeyBinding::new(
            "alt-pageup",
            FindInThread::PreviousQuestion,
            outside_editors,
        ),
        KeyBinding::new("alt-pagedown", FindInThread::NextQuestion, outside_editors),
        KeyBinding::new(shortcut, FindInThread::Open, outside_editors),
        KeyBinding::new("escape", FindInThread::Close, Some("ThreadFind")),
        KeyBinding::new("escape", FindInThread::Close, find_input),
        KeyBinding::new("enter", FindInThread::Next, find_input),
        KeyBinding::new("shift-enter", FindInThread::Previous, find_input),
    ]);
}

pub(super) struct ThreadFind {
    pub(super) input: Entity<InputState>,
    return_focus: Option<FocusHandle>,
    pub(super) conversation: Option<ConversationId>,
    revision: u64,
    task: Option<Task<()>>,
    hits: Vec<ConversationMatch>,
    selected: usize,
    status: FindStatus,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum FindStatus {
    #[default]
    Idle,
    Searching,
    LoadingMessage,
    Ready,
    Failed,
}

impl ThreadFind {
    pub(super) fn subscribe(
        &self,
        window: &Window,
        cx: &mut Context<'_, MainView>,
    ) -> Subscription {
        cx.subscribe_in(
            &self.input,
            window,
            |main, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    main.search_thread(window, cx);
                }
            },
        )
    }

    pub(super) const fn is_loading_message(&self) -> bool {
        matches!(self.status, FindStatus::LoadingMessage)
    }

    pub(super) fn new(window: &mut Window, cx: &mut Context<'_, MainView>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Find in conversation…"));
        Self {
            input,
            return_focus: None,
            conversation: None,
            revision: 0,
            task: None,
            hits: Vec::new(),
            selected: 0,
            status: FindStatus::Idle,
        }
    }

    fn invalidate(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.task.take();
    }

    fn status_label(&self) -> String {
        match self.status {
            FindStatus::Idle => String::new(),
            FindStatus::Searching => "Searching…".into(),
            FindStatus::LoadingMessage => "Loading…".into(),
            FindStatus::Failed => "Unavailable".into(),
            FindStatus::Ready if self.hits.is_empty() => "No matches".into(),
            FindStatus::Ready => format!("{} of {}", self.selected + 1, self.hits.len()),
        }
    }

    #[cfg(test)]
    pub(super) fn current_hit(&self) -> Option<MessageId> {
        self.hits
            .get(self.selected)
            .filter(|_| self.status == FindStatus::Ready)
            .map(|hit| hit.message_id)
    }
}

impl MainView {
    pub(super) fn on_thread_find_action(
        &mut self,
        action: FindInThread,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_open_dialog(cx) {
            return;
        }
        match action {
            FindInThread::PreviousQuestion | FindInThread::NextQuestion => {
                self.jump_question(action == FindInThread::NextQuestion, window, cx);
            }
            FindInThread::Open => self.open_thread_find(window, cx),
            FindInThread::Close => self.close_thread_find(true, window, cx),
            FindInThread::Previous => self.step_thread_find(-1, window, cx),
            FindInThread::Next => self.step_thread_find(1, window, cx),
        }
    }

    fn open_thread_find(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(id) = self.tab.id.filter(|_| self.can_edit_history()) else {
            return;
        };
        if self.thread_find.conversation.is_none() {
            self.thread_find.return_focus = window.focused(cx);
            self.thread_find.conversation = Some(id);
        } else {
            self.thread_find.input.update(cx, |input, cx| {
                input.set_selected_range(0..input.value().len(), cx);
            });
        }
        self.thread_find
            .input
            .read(cx)
            .focus_handle(cx)
            .focus(window, cx);
        cx.notify();
    }

    pub(super) fn close_thread_find(
        &mut self,
        restore_focus: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.thread_find.conversation.take().is_none() {
            return;
        }
        let return_focus = self.thread_find.return_focus.take();
        self.thread_find.invalidate();
        self.thread_find.hits.clear();
        self.thread_find.status = FindStatus::Idle;
        self.thread_find
            .input
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.mark_thread_hit(None, cx);
        if restore_focus {
            if let Some(focus) = return_focus {
                focus.focus(window, cx);
            } else {
                self.focus_handle.focus(window, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn search_thread(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(id) = self.thread_find.conversation else {
            return;
        };
        self.thread_find.invalidate();
        self.thread_find.hits.clear();
        self.thread_find.selected = 0;
        self.mark_thread_hit(None, cx);
        let query = self.thread_find.input.read(cx).value().trim().to_owned();
        if query.is_empty() {
            self.thread_find.status = FindStatus::Idle;
            cx.notify();
            return;
        }
        self.thread_find.status = FindStatus::Searching;
        let revision = self.thread_find.revision;
        let history = self.history.clone();
        self.thread_find.task = Some(cx.spawn_in(window, async move |view, window| {
            window
                .background_executor()
                .timer(Duration::from_millis(if cfg!(test) { 0 } else { 120 }))
                .await;
            let hits = history.find_in_conversation(id, query).await;
            _ = view.update_in(window, |main, window, cx| {
                if !main.thread_find_is_current(id, revision) {
                    return;
                }
                main.thread_find.task = None;
                match hits {
                    Ok(hits) => {
                        main.thread_find.hits = hits;
                        main.thread_find.status = FindStatus::Ready;
                        main.reveal_thread_hit(window, cx);
                    }
                    Err(error) => {
                        tracing::error!(kind = ?error.kind, operation = "history.find_in_conversation");
                        main.thread_find.status = FindStatus::Failed;
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn step_thread_find(&mut self, offset: isize, window: &Window, cx: &mut Context<'_, Self>) {
        let count = self.thread_find.hits.len();
        if self.thread_find.conversation.is_none() || count == 0 {
            return;
        }
        self.thread_find.selected = (self.thread_find.selected.cast_signed() + offset)
            .rem_euclid(count.cast_signed())
            .cast_unsigned();
        self.reveal_thread_hit(window, cx);
    }

    fn thread_find_is_current(&self, id: ConversationId, revision: u64) -> bool {
        self.thread_find.conversation == Some(id)
            && self.tab.id == Some(id)
            && self.thread_find.revision == revision
    }

    fn mark_thread_hit(&self, message: Option<MessageId>, cx: &mut Context<'_, Self>) -> bool {
        self.tab
            .conversation
            .update(cx, |view, cx| view.mark_find_hit(message, cx))
    }

    fn reveal_thread_hit(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let Some(hit) = self.thread_find.hits.get(self.thread_find.selected) else {
            return;
        };
        let Some(id) = self.thread_find.conversation else {
            return;
        };
        let (message, sequence) = (hit.message_id, hit.message_sequence);
        self.thread_find.invalidate();
        if self.mark_thread_hit(Some(message), cx) {
            self.thread_find.status = FindStatus::Ready;
            cx.notify();
            return;
        }
        if self.page_task.take().is_some() {
            self.tab
                .conversation
                .update(cx, ConversationView::cancel_page_load);
        }
        self.thread_find.status = FindStatus::LoadingMessage;
        let revision = self.thread_find.revision;
        let history = self.history.clone();
        self.thread_find.task = Some(cx.spawn_in(window, async move |view, window| {
            let result = history.load_around(id, sequence).await;
            _ = view.update_in(window, |main, _, cx| {
                if !main.thread_find_is_current(id, revision) {
                    return;
                }
                main.thread_find.task = None;
                match result {
                    Ok(loaded)
                        if loaded
                            .page
                            .messages
                            .iter()
                            .any(|item| item.message.id == message) =>
                    {
                        let loaded = main.response_runs.overlay_page(loaded);
                        main.tab
                            .conversation
                            .update(cx, |view, cx| view.load_page(loaded, cx));
                        if let Some(run) = main.response_runs.run_for_conversation(id) {
                            main.sync_run(run.assistant_id(), cx);
                        }
                        main.mark_thread_hit(Some(message), cx);
                        main.thread_find.status = FindStatus::Ready;
                        main.update_composer_availability(cx);
                    }
                    Ok(_) => main.thread_find.status = FindStatus::Failed,
                    Err(error) => {
                        tracing::error!(kind = ?error.kind, operation = "history.find_page");
                        main.thread_find.status = FindStatus::Failed;
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn render_thread_find(&self, cx: &Context<'_, Self>) -> Option<AnyElement> {
        self.thread_find.conversation?;
        let count = self.thread_find.hits.len();
        let status = self.thread_find.status_label();
        Some(
            v_flex()
                .id("thread-find")
                .key_context("ThreadFind")
                .role(Role::Search)
                .aria_label("Find in conversation")
                .flex_none()
                .gap(px(7.))
                .px(px(14.))
                .py(px(9.))
                .items_center()
                .bg(cx.theme().background)
                .border_b_1()
                .border_color(cx.theme().border)
                .child(
                    h_flex()
                        .w_full()
                        .max_w(px(736.))
                        .min_w_0()
                        .gap(px(4.))
                        .child(
                            Input::new(&self.thread_find.input)
                                .cleanable(true)
                                .accessibility_id("thread-find-input")
                                .aria_label("Find in conversation")
                                .role(Role::SearchInput)
                                .prefix(Icon::new(IconName::Search).xsmall())
                                .small()
                                .flex_1()
                                .min_w_0(),
                        )
                        .child(
                            div()
                                .id("thread-find-status")
                                .debug_selector(|| "thread-find-status".into())
                                .role(Role::Status)
                                .aria_label(status.clone())
                                .flex_none()
                                .rounded(px(5.))
                                .when(!status.is_empty(), |pill| {
                                    pill.px(px(7.)).py(px(3.)).bg(cx.theme().secondary)
                                })
                                .text_size(px(12.))
                                .text_color(if self.thread_find.status == FindStatus::Failed {
                                    cx.theme().danger
                                } else {
                                    cx.theme().secondary_foreground
                                })
                                .child(status),
                        )
                        .child(Self::thread_find_button(
                            "thread-find-previous",
                            IconName::ChevronUp,
                            "Previous match (Shift+Enter)",
                            FindInThread::Previous,
                            count == 0,
                            cx,
                        ))
                        .child(Self::thread_find_button(
                            "thread-find-next",
                            IconName::ChevronDown,
                            "Next match (Enter)",
                            FindInThread::Next,
                            count == 0,
                            cx,
                        ))
                        .child(Self::thread_find_button(
                            "thread-find-close",
                            IconName::Close,
                            "Close find (Escape)",
                            FindInThread::Close,
                            false,
                            cx,
                        )),
                )
                .child(self.thread_find_preview(cx))
                .into_any_element(),
        )
    }

    fn thread_find_preview(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let state = &self.thread_find;
        let row = h_flex()
            .w_full()
            .max_w(px(736.))
            .min_w_0()
            .h(px(19.))
            .gap(px(8.))
            .text_size(px(12.))
            .text_color(cx.theme().muted_foreground);
        if state.status == FindStatus::Ready
            && let Some(hit) = state.hits.get(state.selected)
        {
            let author = self.tab.conversation.read(cx).match_author(hit.message_id);
            return row
                .when_some(author, |row, author| {
                    let label = match author {
                        MessageRole::User => "You",
                        MessageRole::Assistant => "Magenta",
                    };
                    row.child(
                        div()
                            .id("thread-find-author")
                            .debug_selector(move || format!("thread-find-{label}"))
                            .flex_none()
                            .font_medium()
                            .text_color(cx.theme().secondary_foreground)
                            .child(label),
                    )
                    .child(div().w(px(1.)).h(px(12.)).bg(cx.theme().input))
                })
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(super::finder::highlighted_text(
                            hit.snippet.clone(),
                            hit.snippet_highlights.clone(),
                            cx,
                        )),
                );
        }
        let hint = match state.status {
            FindStatus::Searching => "Searching all messages in this chat…",
            FindStatus::LoadingMessage => "Opening the matching message…",
            FindStatus::Ready => "Try a shorter phrase or another spelling.",
            FindStatus::Failed => "Change the search text to try again.",
            FindStatus::Idle => "Enter for next match  ·  Shift+Enter for previous",
        };
        row.child(div().min_w_0().truncate().child(hint))
    }

    fn thread_find_button(
        id: &'static str,
        icon: IconName,
        label: &'static str,
        action: FindInThread,
        disabled: bool,
        cx: &Context<'_, Self>,
    ) -> Button {
        Button::new(id)
            .debug_selector(move || id.into())
            .ghost()
            .size(px(26.))
            .p_0()
            .small()
            .icon(icon)
            .tooltip(label)
            .accessibility_id(id)
            .accessibility_label(label)
            .disabled(disabled)
            .on_click(cx.listener(move |main, _, window, cx| {
                main.on_thread_find_action(action, window, cx);
            }))
    }
}
