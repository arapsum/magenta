//! Temporary conversations have no conversation ID, stored draft or recovery path.
mod render;
mod side;

use super::transient::{Answer, Status};
use super::*;
use crate::components::RenderedUserSegment;
use futures_util::StreamExt as _;
use gpui_kit::{App, ScrollHandle, component::input::TextareaState};
use magenta_core::{ContextBudgetReport, GenerationConfig, GenerationStream};

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
pub(super) enum TemporaryAction {
    Open,
    Send,
    Back,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    #[cfg(target_os = "macos")]
    let (open, send) = ("cmd-shift-m", "cmd-enter");
    #[cfg(not(target_os = "macos"))]
    let (open, send) = ("ctrl-shift-m", "ctrl-enter");
    let dialog = Some("TemporaryChat || (TemporaryChat > Input)");
    cx.bind_keys([
        KeyBinding::new(open, TemporaryAction::Open, None),
        KeyBinding::new(send, TemporaryAction::Send, dialog),
        KeyBinding::new("escape", TemporaryAction::Back, dialog),
    ]);
}

pub(super) struct TemporaryChat {
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    input: Entity<TextareaState>,
    _subscription: Subscription,
    scroll: ScrollHandle,
    generation: Option<GenerationConfig>,
    turns: Vec<Turn>,
    confirming: bool,
    side: Option<side::SideChat>,
}

struct Turn {
    origin: GenerationConfig,
    question: String,
    segments: Vec<RenderedUserSegment>,
    answer: Answer,
    added_to_draft: bool,
}

impl TemporaryChat {
    pub(super) fn confirm_window_close(
        &mut self,
        window: &Window,
        cx: &mut Context<'_, MainView>,
    ) -> bool {
        if self.turns.is_empty() && self.input.read(cx).value().is_empty() {
            return false;
        }
        self.confirming = true;
        cx.defer_in(window, |main, window, cx| {
            if let Some(chat) = main.temporary.as_ref().filter(|chat| chat.confirming) {
                chat.focus.focus(window, cx);
            }
        });
        cx.notify();
        true
    }
    fn running(&self) -> bool {
        self.turns
            .last()
            .is_some_and(|turn| turn.answer.task.is_some())
    }

    fn completed(&self) -> Vec<(String, String)> {
        self.turns
            .iter()
            .filter(|turn| turn.answer.status == Status::Complete)
            .map(|turn| (turn.question.clone(), turn.answer.text.clone()))
            .collect()
    }

    fn destination(&self, main: &MainView, cx: &App) -> Result<&GenerationConfig, &'static str> {
        let generation = self
            .generation
            .as_ref()
            .ok_or("Open a new temporary chat with a connected provider and an available model.")?;
        if main.available_generation(cx).as_ref() != Some(generation) {
            return Err(
                "The model changed or is unavailable. Reopen temporary chat to start over.",
            );
        }
        if self.turns.len() >= 32 {
            return Err("32 messages sent. Copy what you need and start a new temporary chat.");
        }
        Ok(generation)
    }

    fn budget(&self, main: &MainView, cx: &App) -> Result<ContextBudgetReport, &'static str> {
        let generation = self.destination(main, cx)?;
        SendMessage::temporary_budget(generation, &self.completed(), &self.question(cx)?)
    }

    fn stop(&mut self) {
        if let Some(turn) = self.turns.last_mut() {
            turn.answer.stop();
        }
    }

    pub(super) fn disconnect(&mut self) {
        self.stop();
        // Never resume a prior conversation under a new account, even for the same model.
        self.generation = None;
    }
}

impl MainView {
    pub(super) fn on_temporary_action(
        &mut self,
        action: TemporaryAction,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match action {
            TemporaryAction::Open => self.open_temporary(window, cx),
            TemporaryAction::Send => self.send_temporary(window, cx),
            TemporaryAction::Back => self.temporary_back(window, cx),
        }
    }

    pub(super) fn open_temporary(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.can_open_dialog(cx) {
            return;
        }
        self.close_thread_find(false, window, cx);
        let return_focus = window.focused(cx);
        let generation = self.available_generation(cx);
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(2)
                .placeholder(if generation.is_some() {
                    "Message the selected model…"
                } else {
                    "Draft only. Connect a model before sending."
                })
        });
        let subscription = cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        input.focus_handle(cx).focus(window, cx);
        self.temporary = Some(TemporaryChat {
            focus: cx.focus_handle(),
            return_focus,
            input,
            _subscription: subscription,
            scroll: ScrollHandle::new(),
            generation,
            turns: Vec::new(),
            confirming: false,
            side: None,
        });
        cx.notify();
    }

    fn send_temporary(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(chat) = self.temporary.as_ref() else {
            return;
        };
        if chat.confirming || chat.running() || self.close_requested.is_requested() {
            return;
        }
        let Ok(generation) = chat.destination(self, cx) else {
            return;
        };
        let Ok(question) = chat.question(cx) else {
            return;
        };
        let Ok(stream) = self
            .send_message
            .temporary_chat(generation, &chat.completed(), &question)
        else {
            return;
        };
        let origin = generation.clone();
        let answer = Answer::new(generation.model.0.clone(), Self::read_temporary(stream, cx));
        if let Some(chat) = &mut self.temporary {
            chat.turns.push(Turn {
                origin,
                segments: RenderedUserSegment::parse(&question, cx),
                question,
                answer,
                added_to_draft: false,
            });
            chat.scroll.scroll_to_bottom();
            chat.input
                .update(cx, |input, cx| input.set_value("", window, cx));
            chat.input.focus_handle(cx).focus(window, cx);
            cx.notify();
        }
    }

    fn read_temporary(mut stream: GenerationStream, cx: &Context<'_, Self>) -> Task<()> {
        cx.spawn(async move |view, cx| {
            loop {
                let event = stream.next().await;
                let more = view.update(cx, |main, cx| {
                    let Some(chat) = &mut main.temporary else {
                        return false;
                    };
                    let Some(turn) = chat.turns.last_mut() else {
                        return false;
                    };
                    let more = turn.answer.accept(event, cx);
                    if chat.scroll.max_offset().y + chat.scroll.offset().y <= px(2.) {
                        chat.scroll.scroll_to_bottom();
                    }
                    cx.notify();
                    more
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        })
    }

    fn temporary_back(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(chat) = &mut self.temporary else {
            return;
        };
        if chat.confirming {
            chat.confirming = false;
            chat.input.focus_handle(cx).focus(window, cx);
        } else if !chat.turns.is_empty() || !chat.input.read(cx).value().is_empty() {
            chat.confirming = true;
            chat.focus.focus(window, cx);
        } else {
            self.discard_temporary(window, cx);
        }
        cx.notify();
    }

    fn discard_temporary(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(chat) = self.temporary.take() {
            // Dropping the turn cancels its task, including an in-flight provider stream.
            chat.return_focus
                .as_ref()
                .unwrap_or(&self.focus_handle)
                .focus(window, cx);
            cx.notify();
        }
    }
}
