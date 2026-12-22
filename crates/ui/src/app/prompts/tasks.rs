//! A template supplies text. Every grant and destination belongs to one manual run.
use std::path::PathBuf;

use gpui_kit::component::Disableable as _;
use magenta_application::SendTarget;
use magenta_core::{CommandId, GenerationConfig, estimate_text_tokens};

use super::{render::button, *};
use crate::components::prompt_input::PromptRequest;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Destination {
    generation: GenerationConfig,
    project: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    Chat,
    Review,
}

pub(super) struct ConfirmedTask {
    name: String,
    prompt: String,
    destination: Destination,
    scope: Scope,
}

impl MainView {
    pub(super) fn task_destination(&self, cx: &Context<'_, Self>) -> Option<Destination> {
        let composer = self.tab.composer.read(cx);
        let generation = composer.selected_generation()?;
        let backend = crate::settings::active_backend(cx);
        if !matches!(self.account_state, AccountState::Connected(_))
            || !self.model_catalog_state.is_loaded()
            || !backend.matches(&generation.provider)
            || !composer.active_model_available()
            || !composer.active_effort_available()
        {
            return None;
        }
        let project = composer.workspace_root().filter(|path| {
            backend.supports_projects()
                && self.agent.is_some()
                && self.sidebar.read(cx).project_for_root(path).is_some()
        });
        Some(Destination {
            generation,
            project,
        })
    }

    pub(super) fn run_library_task(
        &mut self,
        confirmed: &ConfirmedTask,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(dialog) = &self.library else { return };
        if self.close_requested.is_requested()
            || !self.can_edit_history()
            || dialog.target != (self.tab.key(), self.tab.id)
            || self.task_destination(cx).as_ref() != Some(&confirmed.destination)
            || !matches!(dialog.view.read(cx).screen, Screen::ReviewTask(..))
        {
            dialog.view.update(cx, |library, cx| {
                library.error = Some(
                    "The tab, model or project changed. Reopen the task to review it again.".into(),
                );
                cx.notify();
            });
            return;
        }
        let root = match confirmed.scope {
            Scope::Chat => None,
            Scope::Review => {
                let Some(root) = confirmed.destination.project.clone() else {
                    return;
                };
                Some(root)
            }
        };
        let request = PromptRequest {
            prompt: confirmed.prompt.clone().into(),
            generation: confirmed.destination.generation.clone(),
            retry_target: None,
            command_id: root.as_ref().map(|_| CommandId::new("review")),
            workspace_root: root,
            attachments: Vec::new(),
            project_excerpts: Vec::new(),
            project_instructions: None,
        };
        self.library = None;
        self.new_tab(false, window, cx);
        self.submit_to(
            &request,
            SendTarget::Task(confirmed.name.clone()),
            window,
            cx,
        );
        cx.notify();
    }
}

impl PromptLibrary {
    pub(super) fn review_task(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let previous = std::mem::replace(&mut self.screen, Screen::Browse);
        let Screen::Preview(preview) = previous else {
            self.screen = previous;
            return;
        };
        self.error = None;
        self.focus.focus(window, cx);
        self.screen = Screen::ReviewTask(preview, Scope::Chat);
        cx.notify();
    }

    fn confirm_task(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        if self.task.is_some() {
            return;
        }
        let Screen::ReviewTask(preview, scope) = &self.screen else {
            return;
        };
        let Some(destination) = self.source.task.clone() else {
            return;
        };
        let Ok(text) = preview.pattern.try_expand(&preview.values(cx)) else {
            return;
        };
        let prompt = text.trim().to_owned();
        if prompt.is_empty()
            || estimate_text_tokens(&prompt) > destination.generation.limits.input_budget_tokens()
        {
            self.error = Some("Review the task text and model input limit before running.".into());
            cx.notify();
            return;
        }
        let template = self.prompts[preview.index].clone();
        let confirmed = ConfirmedTask {
            name: template.name.clone(),
            prompt,
            destination,
            scope: *scope,
        };
        let store = self.store.clone();
        // Deleted or replaced instructions invalidate an open confirmation.
        let verify = cx
            .background_executor()
            .spawn(async move { store.load().is_ok_and(|saved| saved.contains(&template)) });
        self.task = Some(cx.spawn_in(window, async move |view, window| {
            let current = verify.await;
            _ = view.update_in(window, |library, _, cx| {
                library.task = None;
                if current {
                    cx.emit(LibraryEvent::RunTask(confirmed));
                } else {
                    library.error = Some(
                        "The saved task changed or is unavailable. Reopen the library to check it."
                            .into(),
                    );
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn task_scope(&self, scope: Scope, cx: &Context<'_, Self>) -> gpui_kit::Div {
        let busy = self.task.is_some();
        h_flex().gap(px(6.)).children(
            [
                (Scope::Chat, "task-chat", "Chat only"),
                (Scope::Review, "task-review", "Project review"),
            ]
            .into_iter()
            .map(|(choice, id, label)| {
                button(id, label)
                    .outline()
                    .selected(scope == choice)
                    .disabled(busy)
                    .on_click(cx.listener(move |library, _, _, cx| {
                        if let Screen::ReviewTask(_, active) = &mut library.screen {
                            *active = choice;
                            cx.notify();
                        }
                    }))
            }),
        )
    }

    pub(super) fn review_task_panel(
        &self,
        preview: &Preview,
        scope: Scope,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let busy = self.task.is_some();
        let prompt = preview.pattern.preview(&preview.values(cx));
        let estimate = estimate_text_tokens(prompt.trim());
        let destination = self.source.task.as_ref();
        let ready = destination
            .is_some_and(|target| estimate <= target.generation.limits.input_budget_tokens())
            && !prompt.trim().is_empty();
        let muted = cx.theme().muted_foreground;
        let mut details = v_flex().gap(px(12.)).p(px(18.)).child(
            div()
                .font_medium()
                .child(self.prompts[preview.index].name.clone()),
        );
        if let Some(target) = destination {
            let config = &target.generation;
            details = details.child(div().child(format!(
                "{} · {} · ~{estimate} input tokens",
                crate::backend::label(crate::settings::active_backend(cx)),
                config.model.0
            )));
            if let Some(path) = &target.project {
                details = details.child(self.task_scope(scope, cx));
                if scope == Scope::Review {
                    details = details.child(div().child(path.display().to_string()));
                }
            }
            details = details.child(div().text_color(muted).child(match scope {
                Scope::Chat => "Send this text in a new chat without prior messages, files or tools.",
                Scope::Review => "Run /review in a new chat. Project files, changes and retrieved context may be sent. No edits or shell commands are allowed.",
            }));
            if !ready {
                details = details.child(
                    div()
                        .text_color(cx.theme().danger)
                        .child("Check the task text and input limit."),
                );
            }
        } else {
            details = details.child(
                div()
                    .text_color(muted)
                    .child("Choose an available model and reopen the library to run a task."),
            );
        }
        details = details
            .child(
                div()
                    .rounded(px(8.))
                    .p(px(12.))
                    .bg(cx.theme().background)
                    .child(prompt.trim().to_owned()),
            )
            .child(div().text_size(px(12.)).text_color(muted).child(
                "The result stays in history. Follow or stop the run from the review inbox.",
            ));
        v_flex()
            .min_h_0()
            .flex_1()
            .child(
                div()
                    .id("task-details")
                    .debug_selector(|| "task-details".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scrollbar()
                    .child(details),
            )
            .child(
                Self::footer(cx)
                    .child(
                        button("task-back", "Back").ghost().disabled(busy).on_click(
                            cx.listener(|library, _, window, cx| library.back(window, cx)),
                        ),
                    )
                    .child(
                        button("task-confirm", if busy { "Checking…" } else { "Run once" })
                            .primary()
                            .disabled(busy || !ready)
                            .on_click(cx.listener(|library, _, window, cx| {
                                library.confirm_task(window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }
}
