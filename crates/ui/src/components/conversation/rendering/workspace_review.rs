use super::super::*;

impl ConversationView {
    pub(super) fn render_workspace_review(
        &self,
        message_id: MessageId,
        cx: &App,
        view: &Entity<Self>,
    ) -> Option<AnyElement> {
        let controller = self.agent_controller.as_ref()?;
        let pending = controller.is_workspace_review_for(message_id);
        let status = self
            .workspace_review_status
            .filter(|(id, _)| *id == message_id)
            .map(|(_, status)| status);
        if self.streaming_message.is_some() || (!pending && status.is_none()) {
            return None;
        }

        use WorkspaceReviewAction::{Apply, Discard, Finish};
        use WorkspaceReviewStatus::{Failed, Running};

        let busy = matches!(status, Some(Running(_)));
        let (title, description) = match status {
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
        };
        let (primary_action, primary_label) = if !pending && matches!(status, Some(Failed(_))) {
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
                .child(
                    h_flex()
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
                        ),
                )
                .child(
                    h_flex()
                        .p(px(10.))
                        .border_t_1()
                        .border_color(cx.theme().border.opacity(0.48))
                        .justify_end()
                        .gap(px(6.))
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
                                }),
                        )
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
                                }),
                        ),
                )
                .into_any_element(),
        )
    }
}
