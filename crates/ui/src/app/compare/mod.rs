//! Optional, transient two-model comparison. Only the reviewed question is sent.
mod render;

use super::*;
use futures_util::StreamExt as _;
use gpui_kit::{
    App,
    component::{
        IndexPath,
        input::TextareaState,
        select::{SearchableVec, SelectEvent, SelectState},
    },
};
use magenta_core::{
    ContextBudgetReport, FinishReason, GenerationEvent, GenerationStream, ProviderError,
};

#[derive(Clone, Debug, Default, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta)]
struct DismissComparison;

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    cx.bind_keys([KeyBinding::new(
        "escape",
        DismissComparison,
        Some("CompareModels || (CompareModels > Input)"),
    )]);
}

type Models = SearchableVec<String>;

pub(super) struct Comparison {
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    prompt: Entity<TextareaState>,
    pickers: [Entity<SelectState<Models>>; 2],
    _subscriptions: Vec<Subscription>,
    pub(super) answers: Option<[Answer; 2]>,
}

pub(super) struct Answer {
    model: String,
    pub(super) text: String,
    pub(super) status: &'static str,
    task: Option<Task<()>>,
}

impl Answer {
    fn accept(&mut self, event: Option<Result<GenerationEvent, ProviderError>>) -> bool {
        match event {
            Some(Ok(
                GenerationEvent::TextDelta(text)
                | GenerationEvent::TextDeltaWithPhase { delta: text, .. },
            )) => {
                self.text.push_str(&text);
                self.status = "Responding…";
                return true;
            }
            Some(Ok(GenerationEvent::Completed(outcome))) => {
                self.status = match outcome.finish_reason {
                    FinishReason::Stop if !self.text.is_empty() => "Complete",
                    FinishReason::Length => "Output limit reached",
                    FinishReason::ContentFilter => "Response filtered",
                    _ => "Incomplete response",
                };
            }
            Some(Err(error)) => {
                self.status = crate::provider_error_presentation(error.kind).message;
            }
            None => self.status = "Connection ended before the answer finished.",
            _ => return true,
        }
        self.task = None;
        false
    }

    fn stop(&mut self) {
        if self.task.take().is_some() {
            self.status = "Stopped";
        }
    }
}

impl Comparison {
    fn models<'a>(
        &self,
        main: &'a MainView,
        cx: &App,
    ) -> Result<[&'a ModelDescriptor; 2], &'static str> {
        let AccountState::Connected(account) = &main.account_state else {
            return Err("Connect your account to compare models.");
        };
        if !main.model_catalog_state.is_loaded() || main.models.len() < 2 {
            return Err("Comparison needs two available models.");
        }
        let selected = |side: usize| {
            let id = self.pickers[side].read(cx).selected_value();
            main.models
                .iter()
                .find(|model| Some(&model.id.0) == id && model.provider == account.provider)
                .ok_or("Choose an available model on each side.")
        };
        Ok([selected(0)?, selected(1)?])
    }

    fn budgets(&self, main: &MainView, cx: &App) -> Result<[ContextBudgetReport; 2], &'static str> {
        SendMessage::comparison_budgets(&self.prompt.read(cx).value(), self.models(main, cx)?)
    }
}

impl MainView {
    pub(super) fn open_comparison(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.comparison.is_some()
            || self.library.is_some()
            || self.has_review_or_notes()
            || self.export.is_some()
            || self.pending_deletion.is_some()
            || self.finder_open.is_open()
            || self.close_requested.is_requested()
            || self.tab.conversation.read(cx).attachment_preview_is_open()
        {
            return;
        }
        self.close_thread_find(false, window, cx);
        let return_focus = window.focused(cx);
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(4)
                .placeholder("Ask both models the same question…")
                .default_value(text)
        });
        let mut subscriptions = vec![cx.subscribe(&prompt, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })];
        let ids = self
            .models
            .iter()
            .map(|m| m.id.0.clone())
            .collect::<Vec<_>>();
        let pickers = [0, 1].map(|index| {
            let selected = (index < ids.len()).then(|| IndexPath::new(index));
            let picker = cx.new(|cx| {
                SelectState::new(SearchableVec::new(ids.clone()), selected, window, cx)
                    .searchable(true)
            });
            subscriptions
                .push(cx.subscribe(&picker, |_, _, _: &SelectEvent<Models>, cx| cx.notify()));
            picker
        });
        prompt.focus_handle(cx).focus(window, cx);
        self.comparison = Some(Comparison {
            focus: cx.focus_handle(),
            return_focus,
            prompt,
            pickers,
            _subscriptions: subscriptions,
            answers: None,
        });
        cx.notify();
    }

    fn start_comparison(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(dialog) = self
            .comparison
            .as_ref()
            .filter(|dialog| dialog.answers.is_none())
        else {
            return;
        };
        let Ok(models) = dialog.models(self, cx) else {
            return;
        };
        let Ok([a, b]) = self
            .send_message
            .compare_text(&dialog.prompt.read(cx).value(), models)
        else {
            return;
        };
        let [left, right] = models.map(|model| model.id.0.clone());
        let answers = [
            Self::stream_comparison(0, left, a, cx),
            Self::stream_comparison(1, right, b, cx),
        ];
        if let Some(dialog) = &mut self.comparison {
            dialog.answers = Some(answers);
            dialog.focus.focus(window, cx);
        }
        cx.notify();
    }

    fn stream_comparison(
        side: usize,
        model: String,
        mut stream: GenerationStream,
        cx: &Context<'_, Self>,
    ) -> Answer {
        let task = cx.spawn(async move |view, cx| {
            loop {
                let event = stream.next().await;
                let keep_reading = view.update(cx, |main, cx| {
                    let Some(answers) = main
                        .comparison
                        .as_mut()
                        .and_then(|dialog| dialog.answers.as_mut())
                    else {
                        return false;
                    };
                    let answer = &mut answers[side];
                    if answer.task.is_none() {
                        return false;
                    }
                    let more = answer.accept(event);
                    cx.notify();
                    more
                });
                if !matches!(keep_reading, Ok(true)) {
                    break;
                }
            }
        });
        Answer {
            model,
            text: String::new(),
            status: "Waiting for response…",
            task: Some(task),
        }
    }

    fn dismiss_comparison(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(dialog) = self.comparison.take() {
            dialog
                .return_focus
                .as_ref()
                .unwrap_or(&self.focus_handle)
                .focus(window, cx);
            // Dropping the dialog drops both tasks and their provider streams.
            cx.notify();
        }
    }
}
