use super::*;
use crate::app::transient::{Answer, Status};
use futures_util::StreamExt as _;
use magenta_core::{
    AssistantTextPhase, EffortLevel, GenerationEvent, GenerationStream,
    project_tasks::{Contribution, TaskVersion},
};
use std::rc::Rc;

pub(super) fn configuration(model: &ModelDescriptor, preferred: &EffortLevel) -> GenerationConfig {
    let effort = model
        .available_efforts()
        .iter()
        .find(|effort| effort.wire_value() == preferred.wire_value())
        .unwrap_or(&model.default_effort);
    GenerationConfig::new(model.provider.clone(), model.id.clone(), effort.clone())
        .with_limits(model.limits)
}

pub(super) struct AgentRun {
    request: Rc<()>,
    version: TaskVersion,
    pub(super) id: u64,
    pub(super) write_error: Option<BoardError>,
    generation: GenerationConfig,
    planning: bool,
    handoff: bool,
    pub(super) answer: Answer,
}

impl AgentRun {
    pub(super) fn owns(&self, task: &ProjectTask) -> bool {
        self.version == task.version()
    }
    pub(super) const fn reviewing(&self) -> bool {
        !self.planning && self.active()
    }
    pub(super) const fn active(&self) -> bool {
        self.answer.task.is_some()
    }

    pub(super) fn unsaved(&self) -> bool {
        self.answer.status == Status::Complete
    }

    pub(super) const fn handoff(&self) -> bool {
        self.handoff
    }

    pub(super) const fn cancel_handoff(&mut self) {
        self.handoff = false;
    }

    pub(super) const fn interrupted(&self) -> bool {
        matches!(self.answer.status, Status::Interrupted(_))
    }

    pub(super) fn plan_conflict(&self) -> bool {
        self.planning && self.unsaved() && self.write_error == Some(BoardError::Conflict)
    }

    pub(super) fn pending_review(&self) -> bool {
        !self.planning && self.unsaved()
    }

    fn change(&self) -> Change {
        let item = Contribution {
            generation: self.generation.clone(),
            text: self.answer.text.clone(),
        };
        Change::Append(
            self.version,
            if self.planning {
                Step::Plan(item)
            } else {
                Step::Review(item)
            },
        )
    }
}

impl TaskPanel {
    pub(in crate::app) fn disconnect(&mut self) {
        self.stop();
        self.agents = None;
    }

    pub(super) fn stop(&mut self) {
        if let Some(run) = &mut self.run {
            run.cancel_handoff();
            run.answer.stop();
        }
    }

    fn prepare_run(
        &self,
        handoff: bool,
        main: &MainView,
        cx: &App,
    ) -> Result<(TaskVersion, bool, GenerationConfig, GenerationStream), &'static str> {
        if main.close_requested.is_requested()
            || (!handoff && main.finder_project(cx).as_ref() != Some(&self.origin))
            || self.revision != self.latest()
        {
            return Err("Reopen the current task in its original project.");
        }
        let Some(task) = self.selected_task() else {
            return Err("Select a task.");
        };
        if self.outdated(task) {
            return Err("This task changed. Reload the board before starting work.");
        }
        let prompt = assignment(task).ok_or("This task is waiting for you.")?;
        let planning = task.stage() == Stage::NeedsPlan;
        let agents = self
            .agents
            .as_ref()
            .ok_or("Connect a model and reopen project tasks.")?;
        let available = main
            .account_state
            .connected()
            .filter(|account| {
                main.model_catalog_state.is_loaded()
                    && crate::settings::active_backend(cx).matches(&account.provider)
            })
            .ok_or("Wait for your model to reconnect.")?;
        if handoff && planning {
            return Err("The saved plan is unavailable.");
        }
        for agent in &agents[usize::from(!planning)..] {
            if agent.provider != available.provider
                || !main
                    .models
                    .iter()
                    .any(|model| configuration(model, &agent.effort) == *agent)
            {
                return Err("A selected model changed. Reopen project tasks to choose again.");
            }
        }
        let generation = agents[usize::from(!planning)].clone();
        let stream = main
            .send_message
            .temporary_chat(&generation, &[], &prompt)?;
        Ok((task.version(), planning, generation, stream))
    }
}

impl MainView {
    pub(super) fn start_task_stage(
        &mut self,
        handoff: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(panel) = self
            .project_tasks
            .as_ref()
            .filter(|p| !p.busy() && !p.dirty(cx))
        else {
            return;
        };
        let Some(id) = panel.selected else { return };
        let prepared = panel.prepare_run(handoff, self, cx);
        let Some(panel) = &mut self.project_tasks else {
            return;
        };
        let (version, planning, generation, mut stream) = match prepared {
            Ok(run) => run,
            Err(error) => {
                panel.error = Some(error.into());
                cx.notify();
                return;
            }
        };
        let request = Rc::new(());
        let expected = request.clone();
        let task = cx.spawn_in(window, async move |view, window| {
            loop {
                let event = stream.next().await;
                if matches!(
                    event,
                    Some(Ok(GenerationEvent::TextDeltaWithPhase {
                        phase: AssistantTextPhase::Commentary,
                        ..
                    }))
                ) {
                    continue;
                }
                let more = view.update_in(window, |main, window, cx| {
                    let Some(panel) = &mut main.project_tasks else {
                        return false;
                    };
                    let follow = panel.run_selected();
                    let Some(run) = panel
                        .run
                        .as_mut()
                        .filter(|run| Rc::ptr_eq(&run.request, &expected) && run.active())
                    else {
                        return false;
                    };
                    let keep_reading = run.answer.accept(event, cx);
                    if follow && panel.scroll.max_offset().y + panel.scroll.offset().y <= px(2.) {
                        panel.scroll.scroll_to_bottom();
                    }
                    if !keep_reading && run.unsaved() {
                        main.save_contribution(window, cx);
                    }
                    cx.notify();
                    keep_reading
                });
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        });
        panel.error = None;
        panel.run = Some(AgentRun {
            request,
            version,
            id,
            write_error: None,
            planning,
            handoff: planning,
            answer: Answer::new(generation.model.0.clone(), task),
            generation,
        });
        if !panel.minimized() && !panel.on_board() && panel.focus.contains_focused(window, cx) {
            panel.focus.focus(window, cx);
        }
        panel.scroll.scroll_to_bottom();
        cx.notify();
    }

    pub(super) fn save_contribution(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if let Some(run) = self
            .project_tasks
            .as_ref()
            .and_then(|panel| panel.run.as_ref())
            && run.unsaved()
            && run.write_error != Some(BoardError::Conflict)
        {
            self.persist_tasks(Some(run.change()), window, cx);
        }
    }
}
