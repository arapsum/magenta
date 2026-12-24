//! Local history views. Every jump or quote requires an explicit action.
mod external;
mod insights;
mod references;
mod render;
mod tools;

use super::*;
use crate::components::tabbable_button;
use gpui_kit::{App, EventEmitter, ScrollHandle, assets::IconName as Glyph};
use magenta_core::activity::{ActivityPage, ToolActivity, ToolFilter};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Scope {
    Insights,
    Tools,
    Chats,
    Session,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
enum PanelAction {
    Back,
    OpenFirst,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    cx.bind_keys([
        KeyBinding::new(
            "escape",
            PanelAction::Back,
            Some("HistoryActivity || (HistoryActivity > Input)"),
        ),
        KeyBinding::new(
            "enter",
            PanelAction::OpenFirst,
            Some("HistoryActivity > Input"),
        ),
    ]);
}

pub(super) struct Activity {
    pub(super) view: Entity<ActivityPanel>,
    return_focus: Option<FocusHandle>,
    target: (u64, Option<ConversationId>),
    _subscription: Subscription,
}

impl MainView {
    pub(super) fn open_activity(
        &mut self,
        scope: Scope,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_open_dialog(cx) {
            return;
        }
        let return_focus = window.focused(cx);
        self.close_thread_find(false, window, cx);
        let history = self.history.clone();
        let target = (self.tab.key(), self.tab.id);
        let can_quote = self.can_quote_in_draft(cx);
        let view = cx.new(|cx| ActivityPanel::new(scope, history, target.1, can_quote, window, cx));
        let subscription = cx.subscribe_in(&view, window, |main, _, event, window, cx| {
            main.finish_activity(event, window, cx);
        });
        self.activity = Some(Activity {
            view,
            return_focus,
            target,
            _subscription: subscription,
        });
        self.update_composer_availability(cx);
        cx.notify();
    }

    fn finish_activity(&mut self, event: &Event, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self.activity.take() else {
            return;
        };
        let same_tab = panel.target == (self.tab.key(), self.tab.id);
        match event {
            Event::Close if !same_tab => self.focus_conversation_input(window, cx),
            Event::Quote(text) => {
                if same_tab && self.can_quote_in_draft(cx) && self.can_open_dialog(cx) {
                    self.tab.composer.update(cx, |composer, cx| {
                        composer.append_quote(text, window, cx);
                    });
                    self.reveal_chat(window, cx);
                    self.focus_conversation_input(window, cx);
                } else {
                    panel.view.update(cx, |view, cx| {
                        view.error = Some(
                            "The original draft is unavailable. Reopen from an editable chat."
                                .into(),
                        );
                        view.can_quote = false;
                        cx.notify();
                    });
                    self.activity = Some(panel);
                }
            }
            Event::Close => panel
                .return_focus
                .as_ref()
                .unwrap_or(&self.focus_handle)
                .focus(window, cx),
            Event::Open(tool) => self.start_navigation(
                history::Navigation::Turn(tool.conversation_id, tool.sequence, tool.message_id),
                window,
                cx,
            ),
        }
        self.update_composer_availability(cx);
        cx.notify();
    }
}

enum Event {
    Close,
    Open(ToolActivity),
    Quote(String),
}

impl EventEmitter<Event> for ActivityPanel {}

pub(super) struct ActivityPanel {
    history: ConversationHistory,
    scope: Scope,
    focus: FocusHandle,
    search: Entity<InputState>,
    _subscription: Subscription,
    scroll: ScrollHandle,
    task: Option<Task<()>>,
    error: Option<String>,
    report: Option<insights::Report>,
    days: u32,
    problems: bool,
    tools: Option<ActivityPage<ToolActivity>>,
    source_chat: Option<ConversationId>,
    can_quote: bool,
    preview: Option<references::Preview>,
    chats: Vec<references::Match>,
    reader: external::Reader,
}

impl ActivityPanel {
    fn new(
        scope: Scope,
        history: ConversationHistory,
        source_chat: Option<ConversationId>,
        can_quote: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Find a tool, status or chat"));
        let subscription = cx.subscribe_in(
            &search,
            window,
            |panel, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change) {
                    panel.search_changed(window, cx);
                }
            },
        );
        let mut panel = Self {
            history,
            scope,
            focus: cx.focus_handle(),
            search,
            _subscription: subscription,
            task: None,
            error: None,
            report: None,
            days: 7,
            problems: false,
            tools: None,
            source_chat,
            can_quote,
            chats: Vec::new(),
            preview: None,
            reader: external::Reader::default(),
            scroll: ScrollHandle::new(),
        };
        panel.switch(scope, window, cx);
        panel
    }

    fn switch(&mut self, scope: Scope, window: &mut Window, cx: &mut Context<'_, Self>) {
        if scope == Scope::Session {
            self.reader.close_preview();
        } else {
            self.reader = external::Reader::default();
        }
        self.preview = None;
        self.scope = scope;
        self.task = None;
        self.error = None;
        self.scroll.set_offset(gpui_kit::Point::default());
        self.search.update(cx, |input, cx| {
            input.set_placeholder(
                match scope {
                    Scope::Chats => references::CHATS_HINT,
                    Scope::Session => external::SESSION_HINT,
                    _ => "Find a tool, status or chat",
                },
                window,
                cx,
            );
            input.set_value("", window, cx);
        });
        match self.scope {
            Scope::Chats => {
                self.search.focus_handle(cx).focus(window, cx);
                self.load_chats(false, window, cx);
            }
            Scope::Session => self.focus.focus(window, cx),
            Scope::Insights => {
                self.focus.focus(window, cx);
                self.load_report(window, cx);
            }
            Scope::Tools => {
                self.search.focus_handle(cx).focus(window, cx);
                self.load_tools(false, window, cx);
            }
        }
        cx.notify();
    }

    fn search_changed(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.preview.is_some() {
            return;
        }
        self.scroll.set_offset(gpui_kit::Point::default());
        match self.scope {
            Scope::Tools => self.load_tools(true, window, cx),
            Scope::Chats => self.load_chats(true, window, cx),
            Scope::Session => self.filter_session(window, cx),
            Scope::Insights => {}
        }
    }

    fn open_first(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.preview.is_some() || self.task.is_some() {
            return;
        }
        match self.scope {
            Scope::Tools => {
                if let Some(tool) = self.tools.as_ref().and_then(|t| t.entries.first()) {
                    cx.emit(Event::Open(tool.clone()));
                }
            }
            Scope::Chats => {
                if let Some(id) = self.chats.first().map(|chat| chat.id) {
                    self.load_digest(id, window, cx);
                }
            }
            Scope::Session => self.preview_first_message(window, cx),
            Scope::Insights => {}
        }
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.preview.take().is_some() {
            self.reader.close_preview();
            self.search.focus_handle(cx).focus(window, cx);
            cx.notify();
        } else {
            cx.emit(Event::Close);
        }
    }
}
