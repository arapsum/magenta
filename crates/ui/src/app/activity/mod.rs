//! Local history views. Every jump or quote requires an explicit action.
mod insights;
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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
enum PanelAction {
    Back,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    cx.bind_keys([KeyBinding::new(
        "escape",
        PanelAction::Back,
        Some("HistoryActivity || (HistoryActivity > Input)"),
    )]);
}

pub(super) struct Activity {
    pub(super) view: Entity<ActivityPanel>,
    return_focus: Option<FocusHandle>,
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
        let view = cx.new(|cx| ActivityPanel::new(scope, history, window, cx));
        let subscription = cx.subscribe_in(&view, window, |main, _, event, window, cx| {
            main.finish_activity(event, window, cx);
        });
        self.activity = Some(Activity {
            view,
            return_focus,
            _subscription: subscription,
        });
        self.update_composer_availability(cx);
        cx.notify();
    }

    fn finish_activity(&mut self, event: &Event, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(panel) = self.activity.take() else {
            return;
        };
        match event {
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
}

impl ActivityPanel {
    fn new(
        scope: Scope,
        history: ConversationHistory,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder("Find a tool, status or chat"));
        let subscription = cx.subscribe_in(
            &search,
            window,
            |panel, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => panel.search_changed(window, cx),
                InputEvent::PressEnter { .. } => panel.open_first(cx),
                _ => {}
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
            scroll: ScrollHandle::new(),
        };
        panel.switch(scope, window, cx);
        panel
    }

    fn switch(&mut self, scope: Scope, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.scope = scope;
        self.task = None;
        self.error = None;
        self.scroll.set_offset(gpui_kit::Point::default());
        self.search
            .update(cx, |input, cx| input.set_value("", window, cx));
        match self.scope {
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
        self.scroll.set_offset(gpui_kit::Point::default());
        if self.scope == Scope::Tools {
            self.load_tools(true, window, cx);
        }
    }

    fn open_first(&self, cx: &mut Context<'_, Self>) {
        if self.scope == Scope::Tools
            && let Some(tool) = self.tools.as_ref().and_then(|t| t.entries.first())
        {
            cx.emit(Event::Open(tool.clone()));
        }
    }

    fn back(&mut self, cx: &mut Context<'_, Self>) {
        cx.emit(Event::Close);
    }
}
