//! Optional, transient two-model comparison. Only the reviewed question is sent.
mod render;
mod results;

use std::{
    hash::{BuildHasher as _, RandomState},
    rc::Rc,
};

use super::transient::{Answer, Status};
use super::*;
use futures_util::StreamExt as _;
use gpui_kit::{
    App, ScrollHandle,
    component::{
        IndexPath,
        input::TextareaState,
        select::{SearchableVec, SelectEvent, SelectItem, SelectState},
    },
};
use magenta_core::{ContextBudgetReport, EffortLevel, GenerationConfig, GenerationStream};

const SIDES: [&str; 2] = ["A", "B"];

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

type Models = SearchableVec<ModelChoice>;
type Levels = SearchableVec<Level>;

#[derive(Clone)]
struct ModelChoice {
    id: String,
    name: SharedString,
}

impl SelectItem for ModelChoice {
    type Value = String;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn value(&self) -> &Self::Value {
        &self.id
    }

    fn matches(&self, query: &str) -> bool {
        let query = query.to_lowercase();
        self.name.to_lowercase().contains(&query) || self.id.to_lowercase().contains(&query)
    }
}

#[derive(Clone)]
struct Level(EffortLevel);

impl SelectItem for Level {
    type Value = EffortLevel;

    fn title(&self) -> SharedString {
        self.0.label().to_owned().into()
    }

    fn value(&self) -> &Self::Value {
        &self.0
    }
}

#[derive(Clone, Copy)]
enum EffortChoice<'a> {
    Initial(Option<&'a EffortLevel>),
    ChangeModel,
    Refresh,
}

fn effort_options(
    model: Option<&ModelDescriptor>,
    current: Option<&EffortLevel>,
    choice: EffortChoice<'_>,
) -> (Levels, Option<IndexPath>) {
    let Some(model) = model else {
        return (SearchableVec::new(Vec::new()), None);
    };
    let available = model.available_efforts();
    let position = |effort: &EffortLevel| {
        available
            .iter()
            .position(|item| item.wire_value() == effort.wire_value())
    };
    let default = || position(&model.default_effort).unwrap_or(0);
    let selected = match choice {
        EffortChoice::Initial(preferred) => {
            Some(preferred.and_then(position).unwrap_or_else(default))
        }
        EffortChoice::ChangeModel => Some(current.and_then(position).unwrap_or_else(default)),
        EffortChoice::Refresh => current.and_then(position),
    };
    (
        SearchableVec::new(available.iter().cloned().map(Level).collect::<Vec<_>>()),
        selected.map(IndexPath::new),
    )
}

pub(super) struct Comparison {
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    prompt: Entity<TextareaState>,
    pickers: [Entity<SelectState<Models>>; 2],
    effort_pickers: [Entity<SelectState<Levels>>; 2],
    _subscriptions: Vec<Subscription>,
    setup_scroll: ScrollHandle,
    setup_focus: FocusHandle,
    setup_sections: [FocusHandle; 3],
    question_scroll: ScrollHandle,
    question_focus: FocusHandle,
    reply_focus: [FocusHandle; 2],
    reply_scope: [FocusHandle; 2],
    narrow_side: usize,
    pub(super) scroll: [ScrollHandle; 2],
    focused_side: Option<usize>,
    catalog_initialized: bool,
    question_expanded: bool,
    blind: bool,
    pub(super) round: Option<Round>,
}

pub(super) struct Round {
    question: SharedString,
    pub(super) replies: [Reply; 2],
    identities: Identities,
    retry_allowed: bool,
    copy_confirmation: Option<results::Confirmation>,
}

pub(super) struct Reply {
    generation: GenerationConfig,
    request: Rc<()>,
    pub(super) answer: Answer,
}

#[derive(Clone, Copy)]
enum Preference {
    A,
    B,
    Tie,
}

enum Identities {
    Visible,
    Hidden,
    Revealed(Option<Preference>),
}

impl Round {
    fn running(&self) -> bool {
        self.replies.iter().any(|reply| reply.answer.task.is_some())
    }

    fn complete(&self) -> bool {
        self.replies
            .iter()
            .all(|reply| reply.answer.status == Status::Complete)
    }

    const fn hidden(&self) -> bool {
        matches!(self.identities, Identities::Hidden)
    }

    fn synthesis_draft(&self) -> Option<String> {
        self.complete().then(|| {
            let [a, b] = &self.replies;
            format!(
                "Synthesize an answer from both replies. Flag unresolved disagreements.\n\n## Original question\n\n{}\n\n## Reply A\n\n{}\n\n## Reply B\n\n{}",
                self.question, a.answer.text, b.answer.text,
            )
        })
    }

    fn retry_notice(&self, main: &MainView) -> Option<&'static str> {
        if main.account_state.connected().is_none() {
            Some(if self.copied_question() {
                "Disconnected. Question copied. Close and reconnect. In Compare, select all and paste."
            } else {
                "Disconnected. Copy the question last. Close and reconnect. In Compare, select all and paste."
            })
        } else if !self.retry_allowed {
            Some("Connection changed. Edit clears both replies and keeps your question.")
        } else if matches!(main.model_catalog_state, ModelCatalogState::Failed(_)) {
            if self.running() {
                Some("Model list unavailable. Finish or stop the active replies before editing.")
            } else {
                Some("Model list unavailable. Edit clears both replies. Then choose Reload models.")
            }
        } else {
            None
        }
    }

    fn retry_generation(
        &self,
        side: usize,
        main: &MainView,
        cx: &App,
    ) -> Result<GenerationConfig, &'static str> {
        let reply = &self.replies[side];
        if reply.answer.task.is_some() {
            return Err("This reply is still running.");
        }
        if let Some(notice) = self.retry_notice(main) {
            return Err(notice);
        }
        let original = &reply.generation;
        if main
            .account_state
            .connected()
            .is_none_or(|account| account.provider != original.provider)
            || !crate::settings::active_backend(cx).matches(&original.provider)
        {
            return Err("The connection changed. Edit the comparison to start again.");
        }
        if !main.model_catalog_state.is_loaded() {
            return Err("Wait for the model list to load.");
        }
        let original_id = &original.model;
        let model = main
            .models
            .iter()
            .find(|model| {
                model.provider == original.provider
                    && &model.id == original_id
                    && model
                        .available_efforts()
                        .iter()
                        .any(|effort| effort.wire_value() == original.effort.wire_value())
            })
            .ok_or("This reply’s original model or effort is unavailable.")?;
        let generation = original.clone().with_limits(model.limits);
        if generation.limits != original.limits {
            SendMessage::temporary_budget(&generation, &[], &self.question)?;
        }
        Ok(generation)
    }
}

impl Comparison {
    pub(super) fn stop(&mut self) {
        if let Some(round) = &mut self.round {
            // An account transition ends this round's permission to send.
            round.retry_allowed = false;
            for reply in &mut round.replies {
                reply.answer.stop();
            }
        }
    }

    fn set_effort_options(
        &self,
        side: usize,
        model: Option<&ModelDescriptor>,
        choice: EffortChoice<'_>,
        window: &mut Window,
        cx: &mut Context<'_, MainView>,
    ) {
        self.effort_pickers[side].update(cx, |picker, cx| {
            let (options, selected) = effort_options(model, picker.selected_value(), choice);
            picker.set_items(options, window, cx);
            picker.set_selected_index(selected, window, cx);
            cx.notify();
        });
    }

    fn selected_model<'a>(
        &self,
        index: usize,
        main: &'a MainView,
        cx: &App,
    ) -> Option<&'a ModelDescriptor> {
        let account = main.account_state.connected()?;
        let id = self.pickers[index].read(cx).selected_value()?;
        main.models
            .iter()
            .find(|model| &model.id.0 == id && model.provider == account.provider)
    }

    fn efforts<'a>(
        &self,
        models: [&'a ModelDescriptor; 2],
        cx: &App,
    ) -> Result<[&'a EffortLevel; 2], &'static str> {
        let effort = |index: usize| {
            let selected =
                self.effort_pickers[index]
                    .read(cx)
                    .selected_value()
                    .ok_or(if self.blind {
                        [
                            "Choose a new effort for model 1.",
                            "Choose a new effort for model 2.",
                        ][index]
                    } else {
                        [
                            "Choose a new effort for model A.",
                            "Choose a new effort for model B.",
                        ][index]
                    })?;
            models[index]
                .available_efforts()
                .iter()
                .find(|item| item.wire_value() == selected.wire_value())
                .ok_or("A selected model no longer supports its chosen effort.")
        };
        Ok([effort(0)?, effort(1)?])
    }

    fn models<'a>(
        &self,
        main: &'a MainView,
        cx: &App,
    ) -> Result<[&'a ModelDescriptor; 2], &'static str> {
        let account = main
            .account_state
            .connected()
            .ok_or("Connect your account to compare models.")?;
        if matches!(main.model_catalog_state, ModelCatalogState::Failed(_)) {
            return Err("Could not load the model list.");
        }
        if !main.model_catalog_state.is_loaded()
            || !crate::settings::active_backend(cx).matches(&account.provider)
        {
            return Err("Wait for the model list to load.");
        }
        if main.models.len() < 2
            && main
                .models
                .first()
                .is_none_or(|m| m.available_efforts().len() < 2)
        {
            return Err("Comparison needs two models or two effort levels.");
        }
        let selected = |side| {
            self.selected_model(side, main, cx).ok_or(if self.blind {
                [
                    "List changed. Choose model 1.",
                    "List changed. Choose model 2.",
                ][side]
            } else {
                [
                    "List changed. Choose model A.",
                    "List changed. Choose model B.",
                ][side]
            })
        };
        Ok([selected(0)?, selected(1)?])
    }

    fn budgets(&self, main: &MainView, cx: &App) -> Result<[ContextBudgetReport; 2], &'static str> {
        let models = self.models(main, cx)?;
        SendMessage::comparison_budgets_with_efforts(
            &self.prompt.read(cx).value(),
            models,
            self.efforts(models, cx)?,
        )
    }
}

impl MainView {
    pub(super) fn open_comparison(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.can_open_dialog(cx) {
            return;
        }
        self.close_thread_find(false, window, cx);
        let return_focus = window.focused(cx);
        let prompt = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .placeholder("Enter the question for both replies…")
                .default_value(text)
        });
        let mut subscriptions = vec![cx.subscribe(&prompt, |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        })];
        let pickers = [0, 1].map(|side| {
            let picker = cx.new(|cx| {
                SelectState::new(Models::new(Vec::new()), None, window, cx).searchable(true)
            });
            subscriptions.push(cx.subscribe_in(
                &picker,
                window,
                move |main, _, event: &SelectEvent<Models>, window, cx| {
                    let SelectEvent::Confirm(id) = event;
                    main.reconcile_comparison_effort(side, id.as_deref(), window, cx);
                },
            ));
            picker
        });
        let effort_pickers = [0, 1].map(|_| {
            let picker = cx.new(|cx| SelectState::new(Levels::new(Vec::new()), None, window, cx));
            subscriptions
                .push(cx.subscribe(&picker, |_, _, _: &SelectEvent<Levels>, cx| cx.notify()));
            picker
        });
        // A resize must keep the active reply, including its Stop and Rerun controls.
        let reply_scope = [0, 1].map(|side| {
            let focus = cx.focus_handle().tab_stop(false);
            subscriptions.push(cx.on_focus_in(&focus, window, move |main, _, _| {
                if let Some(dialog) = &mut main.comparison {
                    dialog.narrow_side = side;
                }
            }));
            focus
        });
        let setup_scroll = ScrollHandle::new();
        let setup_sections = std::array::from_fn(|index| {
            let focus = cx.focus_handle().tab_stop(false);
            let scroll = setup_scroll.clone();
            subscriptions.push(cx.on_focus_in(&focus, window, move |_, _, cx| {
                if scroll.max_offset().y > px(0.) {
                    scroll.scroll_to_item(index);
                    cx.notify();
                }
            }));
            focus
        });
        prompt.focus_handle(cx).focus(window, cx);
        self.comparison = Some(Comparison {
            focus: cx.focus_handle(),
            return_focus,
            prompt,
            pickers,
            effort_pickers,
            setup_scroll,
            setup_sections,
            setup_focus: cx.focus_handle().tab_stop(true),
            question_scroll: ScrollHandle::new(),
            question_focus: cx.focus_handle().tab_stop(true),
            reply_scope,
            reply_focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
            narrow_side: 0,
            scroll: std::array::from_fn(|_| ScrollHandle::new()),
            focused_side: None,
            catalog_initialized: false,
            question_expanded: false,
            blind: false,
            _subscriptions: subscriptions,
            round: None,
        });
        self.refresh_comparison_models(window, cx);
        cx.defer_in(window, Self::sync_prompt_feedback);
        cx.notify();
    }

    /// Seed defaults once. A later catalog update must never substitute
    /// another model or effort underneath a question awaiting review.
    pub(super) fn refresh_comparison_models(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        // Editing a result during a failed refresh must preserve both
        // selections until we can reconcile them with the next catalog.
        if !self.model_catalog_state.is_loaded() {
            return;
        }
        let Some(dialog) = self
            .comparison
            .as_ref()
            .filter(|dialog| dialog.round.is_none())
        else {
            return;
        };
        let choices = self
            .models
            .iter()
            .map(|model| ModelChoice {
                id: model.id.0.clone(),
                name: model.display_name.clone().into(),
            })
            .collect::<Vec<_>>();
        let position = |id: &String| choices.iter().position(|item| &item.id == id);
        let initial = !dialog.catalog_initialized && !choices.is_empty();
        let generation = initial.then(|| self.available_generation(cx)).flatten();
        let indices = if initial {
            let first = generation
                .as_ref()
                .and_then(|g| position(&g.model.0))
                .unwrap_or(0);
            let second = (0..choices.len()).find(|i| *i != first).unwrap_or(first);
            [Some(first), Some(second)]
        } else {
            dialog
                .pickers
                .each_ref()
                .map(|picker| picker.read(cx).selected_value().and_then(position))
        };

        for (side, index) in indices.into_iter().enumerate() {
            let model = index.and_then(|i| self.models.get(i));
            dialog.pickers[side].update(cx, |picker, cx| {
                picker.set_items(Models::new(choices.clone()), window, cx);
                picker.set_selected_index(index.map(IndexPath::new), window, cx);
                cx.notify();
            });
            let choice = match (initial, side, model) {
                (false, _, _) => EffortChoice::Refresh,
                (true, 0, _) => EffortChoice::Initial(generation.as_ref().map(|g| &g.effort)),
                (true, _, Some(m)) if indices[0] == indices[1] => {
                    let other = dialog.effort_pickers[0]
                        .read(cx)
                        .selected_value()
                        .unwrap_or(&m.default_effort);
                    EffortChoice::Initial(
                        m.available_efforts()
                            .iter()
                            .find(|level| level.wire_value() != other.wire_value()),
                    )
                }
                _ => EffortChoice::Initial(None),
            };
            dialog.set_effort_options(side, model, choice, window, cx);
        }
        if initial && let Some(dialog) = &mut self.comparison {
            dialog.catalog_initialized = true;
        }
    }

    fn reconcile_comparison_effort(
        &self,
        side: usize,
        id: Option<&str>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(dialog) = self
            .comparison
            .as_ref()
            .filter(|dialog| dialog.round.is_none())
        else {
            return;
        };
        let model = self
            .models
            .iter()
            .find(|model| Some(model.id.0.as_str()) == id);
        dialog.set_effort_options(side, model, EffortChoice::ChangeModel, window, cx);
        cx.notify();
    }

    fn start_comparison(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.close_requested.is_requested() {
            return;
        }
        let Some(dialog) = self
            .comparison
            .as_ref()
            .filter(|dialog| dialog.round.is_none())
        else {
            return;
        };
        let Ok(models) = dialog.models(self, cx) else {
            return;
        };
        let Ok(efforts) = dialog.efforts(models, cx) else {
            return;
        };
        let question = dialog.prompt.read(cx).value();
        let Ok(streams) = self
            .send_message
            .compare_text_with_efforts(&question, models, efforts)
        else {
            return;
        };
        let [first, second] = streams;
        let mut sources = [
            (models[0], efforts[0], first),
            (models[1], efforts[1], second),
        ];
        if dialog.blind && RandomState::new().hash_one(()) & 1 == 1 {
            sources.swap(0, 1);
        }
        let [a, b] = sources;
        let replies = [(0, a), (1, b)].map(|(side, (model, effort, stream))| {
            let generation =
                GenerationConfig::new(model.provider.clone(), model.id.clone(), effort.clone())
                    .with_limits(model.limits);
            Self::stream_comparison(side, model.display_name.clone(), generation, stream, cx)
        });
        let identities = if dialog.blind {
            Identities::Hidden
        } else {
            Identities::Visible
        };
        if let Some(dialog) = &mut self.comparison {
            dialog.round = Some(Round {
                question,
                replies,
                identities,
                retry_allowed: true,
                copy_confirmation: None,
            });
            dialog.scroll = std::array::from_fn(|_| ScrollHandle::new());
            dialog.focused_side = None;
            dialog.narrow_side = 0;
            dialog.question_scroll = ScrollHandle::new();
            dialog.question_expanded = false;
            dialog.focus.focus(window, cx);
        }
        cx.notify();
    }

    fn reveal_comparison(
        &mut self,
        preference: Option<Preference>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(dialog) = &mut self.comparison else {
            return;
        };
        let Some(round) = &mut dialog.round else {
            return;
        };
        if round.hidden() && (preference.is_none() || round.complete()) {
            round.identities = Identities::Revealed(preference);
            dialog.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn draft_comparison_synthesis(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.close_requested.is_requested() {
            return;
        }
        let Some(prompt) = self
            .comparison
            .as_ref()
            .and_then(|dialog| dialog.round.as_ref())
            .and_then(Round::synthesis_draft)
        else {
            return;
        };
        self.comparison = None;
        self.open_prompt_in_new_tab(prompt, window, cx);
    }

    fn rerun_comparison_reply(&mut self, side: usize, cx: &mut Context<'_, Self>) {
        if self.close_requested.is_requested() {
            return;
        }
        let Some(round) = self
            .comparison
            .as_ref()
            .and_then(|dialog| dialog.round.as_ref())
        else {
            return;
        };
        let Ok(generation) = round.retry_generation(side, self, cx) else {
            return;
        };
        let Ok(stream) = self
            .send_message
            .temporary_chat(&generation, &[], &round.question)
        else {
            return;
        };
        let model = round.replies[side].answer.model.clone();
        let reply = Self::stream_comparison(side, model, generation, stream, cx);
        if let Some(dialog) = &mut self.comparison
            && let Some(round) = &mut dialog.round
        {
            round.copy_confirmation = None;
            round.replies[side] = reply;
            dialog.scroll[side] = ScrollHandle::new();
            if let Identities::Revealed(preference) = &mut round.identities {
                *preference = None;
            }
            cx.notify();
        }
    }

    fn stream_comparison(
        side: usize,
        model: String,
        generation: GenerationConfig,
        mut stream: GenerationStream,
        cx: &Context<'_, Self>,
    ) -> Reply {
        let request = Rc::new(());
        let current_request = Rc::clone(&request);
        let task = cx.spawn(async move |view, cx| {
            loop {
                let event = stream.next().await;
                let keep_reading = view.update(cx, |main, cx| {
                    let Some(round) = main
                        .comparison
                        .as_mut()
                        .and_then(|dialog| dialog.round.as_mut())
                    else {
                        return false;
                    };
                    let reply = &mut round.replies[side];
                    if !Rc::ptr_eq(&reply.request, &current_request) {
                        return false;
                    }
                    let more = reply.answer.accept(event, cx);
                    cx.notify();
                    more
                });
                if !matches!(keep_reading, Ok(true)) {
                    break;
                }
            }
        });
        Reply {
            generation,
            request,
            answer: Answer::new(model, task),
        }
    }

    fn dismiss_comparison(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(dialog) = self.comparison.take() {
            dialog
                .return_focus
                .as_ref()
                .unwrap_or(&self.focus_handle)
                .focus(window, cx);
            cx.defer_in(window, Self::sync_prompt_feedback);
            // Dropping the dialog drops both tasks and their provider streams.
            cx.notify();
        }
    }
}
