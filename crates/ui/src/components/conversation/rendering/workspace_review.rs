use super::super::*;
use crate::components::visual::tabbable_button;

impl ConversationView {
    pub(super) fn render_workspace_review(
        &self,
        message_id: MessageId,
        cx: &App,
        view: &Entity<Self>,
    ) -> Option<AnyElement> {
        use WorkspaceReviewAction::{Apply, Discard, Finish};
        use WorkspaceReviewStatus::{Failed, Running};

        let controller = self.agent_controller.as_ref()?;
        let pending = controller.is_workspace_review_for(message_id);
        let status = self
            .workspace_review_status
            .filter(|(id, _)| *id == message_id)
            .map(|(_, status)| status);
        if self.streaming_message.is_some() || (!pending && status.is_none()) {
            return None;
        }

        let busy = matches!(status, Some(Running(_)));
        let decision = controller.unsaved_review_decision();
        let (primary_action, primary_label) = if decision.is_some() {
            (Finish, "Retry save")
        } else if !pending && matches!(status, Some(Failed(_))) {
            (Finish, "Retry review")
        } else if status == Some(Failed(Apply)) {
            (Apply, "Retry apply")
        } else {
            (Apply, "Apply to project")
        };
        let discard_view = view.clone();
        let primary_view = view.clone();

        Some(
            v_flex()
                .w_full()
                .overflow_hidden()
                .rounded(px(14.))
                .border_1()
                .border_color(cx.theme().border.opacity(0.68))
                .bg(crate::components::visual::surface(
                    crate::components::visual::SurfaceLevel::Raised,
                    cx,
                ))
                .child(review_heading(status, controller, cx))
                .when_some(
                    controller
                        .recovered_workspace_paths()
                        .filter(|_| pending && !busy),
                    |this, paths| this.child(recovered_paths(message_id, &paths, view, cx)),
                )
                .child(
                    h_flex()
                        .p(px(10.))
                        .border_t_1()
                        .border_color(cx.theme().border.opacity(0.48))
                        .justify_end()
                        .gap(px(6.))
                        .when(decision.is_none(), |this| {
                            this.child(
                                div()
                                    .debug_selector(|| "workspace-review-discard".into())
                                    .child(
                                        Button::new(("discard-agentfs", message_id.0))
                                            .outline()
                                            .small()
                                            .disabled(busy)
                                            .label(if status == Some(Failed(Discard)) {
                                                "Retry discard"
                                            } else {
                                                "Discard changes"
                                            })
                                            .on_click(move |_, window, cx| {
                                                discard_view.update(cx, |view, cx| {
                                                    view.resolve_workspace_review(
                                                        message_id, Discard, window, cx,
                                                    );
                                                });
                                            })
                                            .map(|button| tabbable_button(button, !busy)),
                                    ),
                            )
                        })
                        .child(
                            div()
                                .debug_selector(|| "workspace-review-primary".into())
                                .child(
                                    Button::new(("apply-agentfs", message_id.0))
                                        .primary()
                                        .small()
                                        .disabled(busy)
                                        .label(primary_label)
                                        .on_click(move |_, window, cx| {
                                            primary_view.update(cx, |view, cx| {
                                                view.resolve_workspace_review(
                                                    message_id,
                                                    primary_action,
                                                    window,
                                                    cx,
                                                );
                                            });
                                        })
                                        .map(|button| tabbable_button(button, !busy)),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }
}

fn recovered_paths(
    message_id: MessageId,
    paths: &[String],
    view: &Entity<ConversationView>,
    cx: &App,
) -> impl IntoElement {
    div()
        .id(("review-files", message_id.0))
        .max_h(px(132.))
        .w_full()
        .overflow_y_scrollbar()
        .child(
            v_flex()
                .px(px(10.))
                .pb(px(8.))
                .gap(px(2.))
                .children(paths.iter().enumerate().map(|(index, path)| {
                    let path = path.clone();
                    let view = view.clone();
                    div()
                        .debug_selector(move || format!("review-file-{index}"))
                        .child(
                            Button::new(format!("preview-review-{}-{index}", message_id.0))
                                .ghost()
                                .small()
                                .w_full()
                                .accessibility_label(format!("Preview {path}"))
                                .tooltip(format!("Preview {path}"))
                                .child(
                                    h_flex()
                                        .w_full()
                                        .gap(px(6.))
                                        .child(
                                            div().min_w_0().flex_1().truncate().child(path.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_color(cx.theme().muted_foreground)
                                                .child("Preview"),
                                        ),
                                )
                                .on_click(move |_, _, cx| {
                                    view.update(cx, |_, cx| {
                                        cx.emit(ConversationViewEvent::PreviewWorkspaceChange(
                                            message_id,
                                            path.clone(),
                                        ));
                                    });
                                })
                                .map(|button| tabbable_button(button, true)),
                        )
                })),
        )
}

fn review_heading(
    status: Option<WorkspaceReviewStatus>,
    controller: &AgentApprovalController,
    cx: &App,
) -> impl IntoElement {
    use WorkspaceReviewStatus::{Failed, Running};

    let (title, description) = review_copy(status, controller);
    let announcement =
        description.map_or_else(|| title.to_owned(), |details| format!("{title}. {details}"));
    h_flex()
        .id("workspace-review-status")
        .role(if matches!(status, Some(Failed(_))) {
            Role::Alert
        } else {
            Role::Status
        })
        .aria_label(announcement)
        .p(px(13.))
        .items_start()
        .gap(px(9.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size(px(30.))
                .rounded(px(8.))
                .bg(cx.theme().accent.opacity(0.5))
                .child(
                    Icon::empty()
                        .path("icons/agent-shield-check.svg")
                        .small()
                        .text_color(cx.theme().muted_foreground),
                ),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(3.))
                .child(
                    div()
                        .debug_selector(move || match status {
                            Some(Failed(_)) => "workspace-review-failed".into(),
                            Some(Running(_)) => "workspace-review-running".into(),
                            None => "workspace-review-ready".into(),
                        })
                        .font_medium()
                        .child(title),
                )
                .children(description.map(|description| {
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(description)
                })),
        )
}

fn review_copy(
    status: Option<WorkspaceReviewStatus>,
    controller: &AgentApprovalController,
) -> (&'static str, Option<&'static str>) {
    use WorkspaceReviewAction::{Apply, Discard, Finish};
    use WorkspaceReviewStatus::{Failed, Running};

    if let Some(decision) = controller.unsaved_review_decision() {
        let title = if decision == magenta_core::AgentSessionState::Applied {
            "Edits applied, but the decision wasn’t saved"
        } else {
            "Edits discarded, but the decision wasn’t saved"
        };
        return (
            title,
            Some("Retry saving to finish the review. Project files won’t change."),
        );
    }

    match status {
        None if controller.is_recovered_review() => (
            "Recovered project edits",
            Some(
                "Preview the edits saved before Magenta closed. Apply them to the project or discard them.",
            ),
        ),
        Some(Failed(Finish)) if controller.is_recovered_review() => (
            "Couldn’t verify the recovered edits",
            Some(
                "Check the original project and its files. Retry the review or discard it without changing project files.",
            ),
        ),
        Some(Running(Finish)) => ("Checking workspace changes…", None),
        Some(Running(Apply)) => ("Applying workspace changes…", None),
        Some(Running(Discard)) => ("Discarding workspace changes…", None),
        Some(Failed(Apply)) => (
            "Couldn’t apply workspace changes",
            Some(
                "Check the project for conflicting edits, then retry or discard the staged changes.",
            ),
        ),
        Some(Failed(Discard)) => (
            "Couldn’t discard workspace changes",
            Some("The review is still open. You can retry discarding the changes."),
        ),
        Some(Failed(Finish)) => (
            "Couldn’t check workspace changes",
            Some("Retry the review or discard the staged changes."),
        ),
        None => (
            "Workspace changes are ready",
            Some("Review the workspace edits before applying them to the project."),
        ),
    }
}
