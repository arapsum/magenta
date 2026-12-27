use super::*;
use magenta_agents::terminal::{Parser, Replies, display};

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum State {
    Starting,
    Ready,
    Working,
    Stopping,
    Exited,
}

impl State {
    pub const fn busy(self) -> bool {
        matches!(self, Self::Starting | Self::Working | Self::Stopping)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TerminalView {
    Direct,
    Chat,
}

pub(super) struct Session {
    pub id: u64,
    pub launch: Launch,
    pub control: Control,
    pub bookmark: Option<Bookmark>,
    pub version: String,
    pub state: State,
    pub notice: Option<&'static str>,
    pub input: Entity<TextareaState>,
    pub answer: Entity<TextareaState>,
    pub pending: Vec<Decision>,
    pub choices: Vec<Choice>,
    pub unread: bool,
    pub review: Option<changes::Review>,
    pub log: transcript::Log,
    pub scroll: ScrollHandle,
    terminal_view: TerminalView,
    pub terminal: Option<Parser<Replies>>,
    pub surface_focus: FocusHandle,
    pub end_focus: FocusHandle,
    pub recovery_focus: FocusHandle,
    pub keep_focus: FocusHandle,
    pub decision_scroll: ScrollHandle,
    pub invalid_choice: bool,
    pub confirm_end: bool,
    _terminal_keys: Option<Subscription>,
    _reader: Task<()>,
}

impl Session {
    pub const fn chat_view(&self) -> bool {
        matches!(self.terminal_view, TerminalView::Chat)
    }

    pub const fn toggle_view(&mut self) {
        self.terminal_view = match self.terminal_view {
            TerminalView::Chat => TerminalView::Direct,
            TerminalView::Direct => TerminalView::Chat,
        };
    }

    fn new_draft(draft: String, window: &mut Window, cx: &mut App) -> Entity<TextareaState> {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(2)
                .placeholder("Message the agent…")
        });
        input.update(cx, |v, cx| v.set_value(draft, window, cx));
        input
    }

    pub fn start(
        id: u64,
        launch: Launch,
        resume: Option<String>,
        draft: String,
        window: &mut Window,
        cx: &mut Context<'_, MainView>,
    ) -> Self {
        let input = Self::new_draft(draft, window, cx);
        let terminal = (launch.profile().transport == Transport::Terminal).then(display);
        let surface_focus = cx.focus_handle().tab_stop(true);
        let keys = terminal
            .as_ref()
            .map(|_| terminal::key_handler(surface_focus.clone(), cx));
        let resumed = resume.is_some();
        let mut recorded = false;
        let (control, events) = magenta_agents::connect(launch.clone(), resume);
        let reader = cx.spawn_in(window, async move |view, cx| {
            while let Ok(event) = events.recv().await {
                let ended = view
                    .update_in(cx, |main, window, cx| {
                        let visible = main.agent_center_visible(window, cx)
                            && main.coding_agents.active == Some(id);
                        let desk = &mut main.coding_agents;
                        let focused = desk
                            .panel
                            .as_ref()
                            .is_some_and(|p| p.focus.contains_focused(window, cx));
                        let Some(session) = desk.sessions.iter_mut().find(|s| s.id == id) else {
                            return true;
                        };
                        let before = session.pending.first().map(|d| d.serial);
                        let mut prompted = false;
                        let mut redraw = visible;
                        for next in std::iter::once(event)
                            .chain(std::iter::from_fn(|| events.try_recv().ok()).take(96))
                        {
                            prompted |= matches!(next, Event::Message { user: true, .. });
                            // Drain hidden output without re-rendering the active workspace.
                            redraw |= !matches!(
                                next,
                                Event::Output(_) | Event::Message { .. } | Event::Tool { .. }
                            );
                            session.accept(next, visible, cx);
                        }
                        let changed = before != session.pending.first().map(|d| d.serial);
                        let ended = session.state == State::Exited;
                        if changed {
                            session.reset_answer(window, cx);
                        }
                        if (changed || ended) && visible && focused && !session.confirm_end {
                            session.focus(window, cx);
                        }
                        // A fresh idle connection may have no durable history yet.
                        if !recorded
                            && (resumed || prompted)
                            && let Some(bookmark) = session.bookmark.clone()
                        {
                            recorded = true;
                            let old = desk.library.clone();
                            desk.library.remember(bookmark);
                            desk.save(old, cx);
                        }
                        if redraw {
                            cx.notify();
                        }
                        ended
                    })
                    .unwrap_or(true);
                if ended {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(12))
                    .await;
            }
        });
        Self {
            id,
            launch,
            control,
            bookmark: None,
            version: String::new(),
            state: State::Starting,
            notice: None,
            input,
            answer: cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(2)
                    .placeholder("Your answer…")
            }),
            pending: vec![],
            choices: vec![],
            unread: false,
            review: None,
            log: transcript::Log::default(),
            scroll: ScrollHandle::new(),
            terminal_view: TerminalView::Direct,
            terminal,
            surface_focus,
            end_focus: cx.focus_handle().tab_stop(true),
            recovery_focus: cx.focus_handle().tab_stop(true),
            keep_focus: cx.focus_handle().tab_stop(true),
            decision_scroll: ScrollHandle::new(),
            invalid_choice: false,
            _terminal_keys: keys,
            confirm_end: false,
            _reader: reader,
        }
    }

    fn accept(&mut self, event: Event, visible: bool, cx: &mut App) {
        match event {
            Event::Ready {
                id,
                resumable,
                version,
            } => {
                self.state = State::Ready;
                self.version = version;
                if resumable {
                    self.bookmark = Some(Bookmark {
                        profile: self.launch.profile().clone(),
                        folder: self.launch.folder().into(),
                        executable: self.launch.executable().into(),
                        session: id,
                    });
                }
            }
            Event::Output(bytes) => {
                if let Some(parser) = &mut self.terminal {
                    parser.process(&bytes);
                    let reply = parser.callbacks_mut().take();
                    if !reply.is_empty() {
                        self.send(Command::Keys(reply));
                    }
                }
            }
            Event::Choices(choices) => self.choices = choices,
            Event::Decision(decision) => {
                self.review = None;
                self.pending.push(decision);
            }
            Event::Resolved(serial) => self.pending.retain(|d| d.serial != serial),
            Event::Notice(message) => self.notice = Some(message),
            Event::Done(message) => {
                self.state = State::Ready;
                self.unread = !visible;
                self.log.finish(cx);
                if message != "Complete" {
                    self.notice = Some(message);
                }
            }
            Event::Message { user, text } => self.log.message(user, &text, cx),
            Event::Tool { id, title, state } => self.log.tool(id, &title, &state, cx),
            Event::Exited => {
                self.state = State::Exited;
                self.pending.clear();
                self.confirm_end = false;
                self.log.finish(cx);
                self.unread = !visible;
            }
        }
        if self.scroll.max_offset().y + self.scroll.offset().y <= px(3.) {
            self.scroll.scroll_to_bottom();
        }
    }

    pub const fn status(&self) -> &'static str {
        if !self.pending.is_empty() {
            return "Needs a decision";
        }
        match self.state {
            State::Starting => "Connecting…",
            State::Working => "Working",
            State::Stopping => "Stopping…",
            State::Ready if self.unread => "Reply ready",
            State::Ready => "Ready",
            State::Exited => "Ended",
        }
    }

    fn reset_answer(&mut self, window: &mut Window, cx: &mut App) {
        self.invalid_choice = false;
        self.decision_scroll = ScrollHandle::new();
        self.answer.update(cx, |v, cx| v.set_value("", window, cx));
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        if self.confirm_end {
            self.keep_focus.focus(window, cx);
        } else if self.state == State::Exited && self.review.is_none() {
            if self.input.read(cx).value().is_empty() {
                self.end_focus.focus(window, cx);
            } else {
                self.recovery_focus.focus(window, cx);
            }
        } else if self.review.is_some()
            || (self.terminal.is_some() && !self.chat_view())
            || self.pending.first().is_some_and(|d| !d.question)
        {
            self.surface_focus.focus(window, cx);
        } else if self.pending.first().is_some_and(|d| d.question) {
            self.answer.focus_handle(cx).focus(window, cx);
        } else {
            self.input.focus_handle(cx).focus(window, cx);
        }
    }

    pub fn send(&mut self, command: Command) -> bool {
        if let Err(message) = self.control.send(command) {
            self.notice = Some(message);
            return false;
        }
        true
    }
}

impl MainView {
    pub(super) fn agent_submit(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(session) = self.coding_agents.current() else {
            return;
        };
        if session.confirm_end || session.review.is_some() {
            return;
        }
        if session.terminal.is_some() {
            session.submit_terminal(window, cx);
            cx.notify();
            return;
        }
        if let Some(decision) = session.pending.first() {
            if decision.question && session.answer.focus_handle(cx).is_focused(window) {
                let value = session.answer.read(cx).value().to_string();
                if !value.trim().is_empty() {
                    let target = (session.id, decision.serial);
                    self.decide_agent(target, Answer::Text(value), window, cx);
                }
            }
            return;
        }
        if session.state != State::Ready {
            return;
        }
        let text = session.input.read(cx).value().to_string();
        if !text.trim().is_empty() && session.send(Command::Prompt(text)) {
            session.state = State::Working;
            session.notice = None;
            session
                .input
                .update(cx, |input, cx| input.set_value("", window, cx));
            session.focus(window, cx);
            session.scroll.scroll_to_bottom();
        }
        cx.notify();
    }

    pub(super) fn decide_agent(
        &mut self,
        (session, serial): (u64, u64),
        answer: Answer,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(s) = self.coding_agents.current()
            && s.id == session
            && !s.confirm_end
            && let Some(decision) = s.pending.first()
            && decision.serial == serial
        {
            if let Answer::Text(text) = &answer
                && !decision.choices.is_empty()
                && !decision.choices.contains(text)
            {
                s.invalid_choice = true;
            } else if s.send(Command::Answer { serial, answer }) {
                s.pending.remove(0);
                s.reset_answer(window, cx);
            }
            s.focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn stop_agent(&mut self, id: u64, serial: Option<u64>, cx: &mut Context<'_, Self>) {
        if let Some(s) = self.coding_agents.current()
            && s.id == id
            && s.state == State::Working
            && !s.confirm_end
            && s.pending.first().map(|d| d.serial) == serial
            && s.send(Command::Cancel)
        {
            s.state = State::Stopping;
            cx.notify();
        }
    }

    pub(super) fn end_agent(
        &mut self,
        id: u64,
        confirmed: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(s) = self.coding_agents.current()
            && s.id == id
            && confirmed == s.confirm_end
        {
            if s.state == State::Exited && (confirmed || s.input.read(cx).value().is_empty()) {
                self.remove_agent(window, cx);
                return;
            }
            if confirmed {
                s.control.end();
                s.state = State::Stopping;
                s.confirm_end = false;
                // Keep focus mounted while waiting for the process to exit.
                if let Some(panel) = &self.coding_agents.panel {
                    panel.focus.focus(window, cx);
                }
            } else {
                s.confirm_end = true;
                s.focus(window, cx);
            }
            cx.notify();
        }
    }

    pub(super) fn handoff_agent(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(s) = self.coding_agents.session() else {
            return;
        };
        let Some(last) = s.log.latest() else {
            return;
        };
        let draft = format!(
            "Review this handoff from {} and verify the work in this folder.\n\n{last}",
            s.launch.profile().name
        );
        self.start_agent_setup(Some(s.launch.folder().into()), draft, window, cx);
    }
}
