use std::collections::HashMap;

use gpui_kit::component::{
    WindowExt as _,
    notification::{Notification, NotificationType},
};
use gpui_kit::{Context, Window};
use magenta_application::{RecoveredWorkspaceReview, WorkspaceReviewRecovery};
use magenta_core::{ConversationId, ConversationSummary, MessageId, MessageSequence};

use super::{super::MainView, ResponseRun, ResponseRunCoordinator, RunSaveState};
use crate::{
    ErrorPresentation, ErrorSeverity,
    components::conversation::{
        GenerationProgress, LiveRunMessage, WorkspaceReviewAction, WorkspaceReviewStatus,
    },
};

impl MainView {
    pub(in crate::app) fn ensure_final_proposal(
        &mut self,
        window: &Window,
        cx: &Context<'_, Self>,
    ) {
        if !self.tab.workbench_open
            || self.response_runs.preview_task.is_some()
            || self.configuration.is_some()
            || self.coding_agents.visible()
        {
            return;
        }
        let Some(run) = self
            .tab
            .id
            .and_then(|tid| self.response_runs.run_for_conversation(tid))
        else {
            return;
        };
        let id = run.assistant_id();
        if run.is_active()
            || run.is_unsaved()
            || self.dock.review.raw == Some(id)
            || self.response_runs.control_tasks.contains_key(&id)
        {
            return;
        }
        let Some(controller) = run
            .controller
            .as_ref()
            .filter(|ctrl| ctrl.is_workspace_review_for(id))
        else {
            return;
        };
        let Some(bench) = self.tab.workbench.as_ref().map(|w| w.read(cx)) else {
            return;
        };
        let Some(path) = bench.pending_preview(id) else {
            return;
        };
        if self
            .dock
            .review
            .requested
            .as_ref()
            .is_some_and(|(msg, p)| *msg == id && p == path)
            || bench.project_git().map(|v| v.0) != self.tab.composer.read(cx).workspace_root()
            || run.conversation.workspace_root != self.tab.composer.read(cx).workspace_root()
            || !controller
                .recovered_workspace_paths()
                .is_some_and(|paths| paths.iter().any(|p| p == path))
        {
            return;
        }
        let path = path.to_owned();
        self.dock.review.requested = Some((id, path.clone()));
        self.load_proposal(id, path, true, window, cx);
    }

    pub(in crate::app) fn preview_workspace_change(
        &mut self,
        id: MessageId,
        path: String,
        window: &Window,
        cx: &Context<'_, Self>,
    ) {
        self.load_proposal(id, path, false, window, cx);
    }

    fn load_proposal(
        &mut self,
        id: MessageId,
        path: String,
        background: bool,
        window: &Window,
        cx: &Context<'_, Self>,
    ) {
        let Some(run) = self.response_runs.run_for_message(id) else {
            return;
        };
        let Some(controller) = run.controller.clone() else {
            return;
        };
        let conversation = run.conversation.id;
        if self.tab.id != Some(conversation) || !controller.is_workspace_review_for(id) {
            return;
        }
        let generation = self.load_generation;
        self.response_runs.preview_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = controller.preview_workspace_change(path.clone()).await;
            _ = view.update_in(window, |main, window, cx| {
                main.response_runs.preview_task = None;
                if main.load_generation != generation
                    || main.tab.id != Some(conversation)
                    || main.response_runs.control_tasks.contains_key(&id)
                    || !controller.is_workspace_review_for(id)
                {
                    return;
                }
                if background
                    && (!main.tab.workbench_open
                        || main
                            .tab
                            .workbench
                            .as_ref()
                            .and_then(|w| w.read(cx).pending_preview(id))
                            != Some(path.as_str()))
                {
                    main.dock.review.requested = None;
                    return;
                }
                match result {
                    Ok(Some(change)) if change.path == path => {
                        let opening = !main.tab.workbench_open;
                        main.show_workspace_change(conversation, change, window, cx);
                        if let Some(workbench) = &main.tab.workbench {
                            workbench.update(cx, |b, _| b.own_preview(id, &path));
                        }
                        if opening {
                            main.reveal_review_actions(id, window, cx);
                        }
                    }
                    Ok(None) => {
                        window.push_notification(
                            Notification::new()
                                .title("New directory")
                                .message("This staged directory has no file contents to preview.")
                                .autohide(true),
                            cx,
                        );
                    }
                    Ok(Some(_)) | Err(_) => {
                        window.push_notification(
                            Notification::new()
                                .title("Couldn’t preview this edit")
                                .message("Check whether the project or the file has changed.")
                                .with_type(NotificationType::Warning)
                                .autohide(true),
                            cx,
                        );
                    }
                }
                cx.notify();
            });
        }));
    }

    // Opening the split workbench reflows the response and can push the
    // decision buttons off screen. Measure after the new layout is visible.
    pub(in crate::app) fn reveal_review_actions(
        &self,
        id: MessageId,
        window: &mut Window,
        cx: &Context<'_, Self>,
    ) {
        let generation = self.load_generation;
        cx.on_next_frame(window, move |main, _, cx| {
            if generation == main.load_generation
                && main
                    .response_runs
                    .run_for_message(id)
                    .is_some_and(|run| run.has_workspace_review() || run.is_awaiting_approval())
            {
                main.tab.conversation.update(cx, |conversation, cx| {
                    conversation.reveal_review_actions(id, cx);
                });
            }
        });
    }

    pub(in crate::app) fn install_recovered_reviews(
        &mut self,
        summaries: Vec<ConversationSummary>,
        archived: Vec<ConversationSummary>,
        recovery: WorkspaceReviewRecovery,
        cx: &mut Context<'_, Self>,
    ) {
        self.response_runs
            .unavailable_review_projects
            .clone_from(&recovery.unavailable_projects);
        self.response_runs
            .unavailable_review_projects
            .sort_unstable();
        self.response_runs.unavailable_review_projects.dedup();
        self.response_runs.unavailable_reviews = summaries
            .iter()
            .chain(&archived)
            .filter(|summary| {
                summary
                    .workspace_root
                    .as_ref()
                    .is_some_and(|root| recovery.unavailable_projects.contains(root))
            })
            .map(|summary| summary.id)
            .collect();
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.set_history(summaries, cx);
            sidebar.set_archived_history(archived, cx);
        });

        for review in recovery.reviews {
            let id = review.conversation.id;
            let message = review.assistant.message.id;
            if self.response_runs.runs.contains_key(&message)
                || self
                    .response_runs
                    .queued_reviews
                    .get(&id)
                    .is_some_and(|queue| {
                        queue
                            .iter()
                            .any(|queued| queued.assistant.message.id == message)
                    })
            {
                continue;
            }
            if self.response_runs.run_for_conversation(id).is_some() {
                self.response_runs
                    .queued_reviews
                    .entry(id)
                    .or_default()
                    .push_back(review);
            } else {
                self.install_review(review, cx);
            }
        }
    }

    pub(in crate::app) fn history_warning(&self) -> Option<ErrorPresentation> {
        self.history_error.or_else(|| {
            let id = self.tab.id?;
            self.response_runs.unavailable_reviews.contains(&id).then_some(ErrorPresentation {
                code: "MAG-REVIEW-HISTORY",
                severity: ErrorSeverity::Warning,
                title: "Couldn’t check this project for unfinished edits",
                message: "Check that Magenta’s project data is accessible, then retry to resume this conversation.",
            })
        })
    }

    pub(super) fn show_next_review(
        &mut self,
        id: ConversationId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(queue) = self.response_runs.queued_reviews.get_mut(&id) else {
            return;
        };
        let next = queue.pop_front();
        if queue.is_empty() {
            self.response_runs.queued_reviews.remove(&id);
        }
        if let Some(next) = next {
            self.install_review(next, cx);
            if self.tab.id == Some(id)
                && self.loading_conversation.is_none()
                && self.deferred_navigation.is_none()
                && !self.has_dialog()
            {
                self.navigate(Some(id), window, cx);
            }
        }
    }

    fn install_review(&mut self, recovered: RecoveredWorkspaceReview, cx: &mut Context<'_, Self>) {
        let RecoveredWorkspaceReview {
            conversation,
            assistant,
            controller,
        } = recovered;
        let id = assistant.message.id;
        let progress = GenerationProgress::new(
            id,
            assistant.generation.provider.clone(),
            Some(assistant.generation.clone()),
        );
        let status = (!controller.has_pending_workspace_review())
            .then_some(WorkspaceReviewStatus::Failed(WorkspaceReviewAction::Finish));
        self.response_runs
            .active_by_conversation
            .insert(conversation.id, id);
        self.response_runs.runs.insert(
            id,
            ResponseRun {
                conversation,
                user: None,
                assistant: LiveRunMessage {
                    message: assistant.message,
                    sequence: Some(assistant.sequence),
                    created_at: assistant.created_at,
                    generation: assistant.generation,
                    omitted_context_messages: assistant.omitted_context_messages,
                    replaces: None,
                },
                progress,
                streaming: false,
                controller: Some(controller),
                workspace_review_status: status,
                pending_approval: None,
                live_commands: HashMap::new(),
                save_state: RunSaveState::Saved,
            },
        );
        self.sync_run(id, cx);
    }
}

impl ResponseRunCoordinator {
    pub(in crate::app) fn recovered_review_target(
        &self,
        id: ConversationId,
    ) -> Option<(MessageSequence, MessageId)> {
        let run = self.run_for_conversation(id)?;
        run.controller
            .as_ref()?
            .is_recovered_review()
            .then_some((run.assistant.sequence?, run.assistant_id()))
    }
}
