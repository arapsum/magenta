use super::*;
use magenta_core::{MAX_PROJECT_INSTRUCTION_BYTES, ProjectInstructionStore, StorageErrorKind};

#[derive(Default)]
pub(in crate::components::prompt_input) struct Instructions {
    pub(super) store: Option<Arc<dyn ProjectInstructionStore>>,
    pub(in crate::components::prompt_input) status: Status,
    pub(in crate::components::prompt_input) saved: String,
    // An explicit empty override skips this turn even if the project has defaults.
    pub(super) turn: Option<String>,
    pub(in crate::components::prompt_input) editor: Option<Entity<TextareaState>>,
    pub(in crate::components::prompt_input) error: Option<&'static str>,
    task: Option<Task<()>>,
    editor_subscription: Option<Subscription>,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(in crate::components::prompt_input) enum Status {
    #[default]
    Ready,
    Loading,
    Saving,
    Failed,
}

#[derive(Clone, Copy)]
pub(in crate::components::prompt_input) enum Choice {
    Save,
    Once,
    Skip,
    Reset,
    Reload,
}

impl Instructions {
    pub(super) const fn ready(&self) -> bool {
        match self.status {
            Status::Ready => true,
            Status::Failed => self.turn.is_some(),
            Status::Loading | Status::Saving => false,
        }
    }

    pub(in crate::components::prompt_input) fn label(&self) -> &'static str {
        match self.status {
            Status::Loading => "Loading instructions…",
            Status::Saving => "Saving instructions…",
            Status::Failed if self.turn.is_none() => "Retry instructions",
            _ => match self.turn.as_deref() {
                Some("") => "Instructions off",
                Some(_) => "Instructions once",
                None if self.saved.is_empty() => "Instructions",
                None => "Instructions on",
            },
        }
    }
}

impl PromptComposer {
    pub(crate) fn set_instruction_store(
        &mut self,
        store: Option<Arc<dyn ProjectInstructionStore>>,
    ) {
        self.instructions.store = store;
    }

    pub(in crate::components::prompt_input) const fn has_instruction_store(&self) -> bool {
        self.instructions.store.is_some()
    }

    pub(crate) const fn saving_instructions(&self) -> bool {
        matches!(self.instructions.status, Status::Saving)
    }

    pub(crate) fn project_instructions(&self) -> Option<&str> {
        self.workspace_root.as_ref()?;
        if self.is_model_retry() {
            return None;
        }
        let value = self
            .instructions
            .turn
            .as_ref()
            .unwrap_or(&self.instructions.saved);
        (!value.is_empty()).then_some(value)
    }

    pub(super) fn reset_instructions(&mut self, turn: Option<String>, cx: &mut Context<'_, Self>) {
        self.instructions = Instructions {
            store: self.instructions.store.take(),
            turn,
            ..Instructions::default()
        };
        self.refresh_instructions(cx);
    }

    pub(crate) fn refresh_instructions(&mut self, cx: &mut Context<'_, Self>) {
        if self.instructions.task.is_some() || self.instructions.editor.is_some() {
            return;
        }
        let (Some(root), Some(store)) =
            (self.workspace_root.clone(), self.instructions.store.clone())
        else {
            return;
        };
        let read = cx
            .background_executor()
            .spawn(async move { store.load_instructions(&root) });
        self.instructions.status = Status::Loading;
        self.instructions.task = Some(cx.spawn(async move |view, cx| {
            let result = read.await;
            _ = view.update(cx, |composer, cx| {
                let state = &mut composer.instructions;
                state.task = None;
                if let Ok(text) = result {
                    state.status = Status::Ready;
                    state.saved = text;
                    state.error = None;
                } else {
                    state.status = Status::Failed;
                    state.saved.clear();
                    state.error = Some(
                        "Could not read project instructions. Retry or skip them for this turn.",
                    );
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(in crate::components::prompt_input) fn toggle_instructions(
        &mut self,
        open: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.saving_instructions() {
            return;
        }
        if open {
            let value = self.project_instructions().unwrap_or_default().to_owned();
            let editor = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .rows(5)
                    .placeholder(
                        "e.g. Use British spelling. Include a test plan with code changes.",
                    )
                    .default_value(value)
            });
            editor.focus_handle(cx).focus(window, cx);
            self.instructions.editor_subscription = Some(cx.subscribe(
                &editor,
                |composer, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        if composer.instructions.status == Status::Ready {
                            composer.instructions.error = None;
                        }
                        cx.notify();
                    }
                },
            ));
            self.instructions.editor = Some(editor);
        } else {
            self.instructions.editor = None;
            self.instructions.editor_subscription = None;
            if self.instructions.status == Status::Ready {
                self.instructions.error = None;
            }
        }
        cx.notify();
    }

    pub(in crate::components::prompt_input) fn choose_instructions(
        &mut self,
        choice: Choice,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let (Some(root), Some(store), Some(editor)) = (
            self.workspace_root.clone(),
            self.instructions.store.clone(),
            &self.instructions.editor,
        ) else {
            return;
        };
        if self.instructions.task.is_some() || !self.can_change_project() || self.is_model_retry() {
            return;
        }
        let text = editor.read(cx).value().trim().to_owned();
        if matches!(choice, Choice::Save | Choice::Once)
            && (text.len() > MAX_PROJECT_INSTRUCTION_BYTES || text.contains('\0'))
        {
            self.instructions.error = Some("Use up to 8 KiB of text without null characters.");
            cx.notify();
            return;
        }
        match choice {
            Choice::Reload => {
                self.toggle_instructions(false, window, cx);
                self.refresh_instructions(cx);
                self.focus(window, cx);
                return;
            }
            Choice::Reset => self.instructions.turn = None,
            Choice::Skip => self.instructions.turn = Some(String::new()),
            Choice::Once => self.instructions.turn = Some(text),
            Choice::Save => {
                if self.instructions.status != Status::Ready {
                    return;
                }
                let previous = self.instructions.saved.clone();
                let write = cx.background_executor().spawn(async move {
                    store
                        .save_instructions(&root, &previous, &text)
                        .map(|()| text)
                });
                self.instructions.status = Status::Saving;
                self.instructions.task = Some(cx.spawn_in(window, async move |view, window| {
                    let result = write.await;
                    _ = view.update_in(window, |composer, window, cx| {
                        let state = &mut composer.instructions;
                        state.task = None;
                        state.status = Status::Ready;
                        match result {
                            Ok(text) => {
                                state.saved = text;
                                state.turn = None;
                                let had_focus = state.editor.as_ref().is_some_and(|editor| {
                                    editor.focus_handle(cx).contains_focused(window, cx)
                                });
                                state.editor = None;
                                state.editor_subscription = None;
                                state.error = None;
                                if had_focus {
                                    composer.focus(window, cx);
                                }
                            }
                            Err(error) => {
                                if error.kind == StorageErrorKind::Conflict {
                                    state.status = Status::Failed;
                                    state.error = Some("Instructions changed elsewhere. Copy your edits before reloading.");
                                } else {
                                    state.error = Some("Could not save instructions. Your edits are still here.");
                                }
                            }
                        }
                        cx.notify();
                    });
                }));
                cx.notify();
                return;
            }
        }
        self.toggle_instructions(false, window, cx);
        self.focus(window, cx);
    }
}
