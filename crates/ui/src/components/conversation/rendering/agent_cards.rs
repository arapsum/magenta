use super::super::*;
use crate::components::visual::tabbable_button;

pub(super) fn render_approval_actions(
    message_id: MessageId,
    request_id: &str,
    approve_label: &str,
    can_approve_for_run: bool,
    view: &Entity<ConversationView>,
) -> AnyElement {
    let reject_view = view.clone();
    let approve_view = view.clone();
    let run_approval_view = view.clone();
    let reject_request = request_id.to_owned();
    let approve_request = request_id.to_owned();
    let run_request = request_id.to_owned();
    h_flex()
        .justify_end()
        .gap(px(6.))
        .child(
            Button::new(("agent-reject", message_id.0))
                .outline()
                .small()
                .label("Reject")
                .accessibility_label("Reject this tool request")
                .on_click(move |_, _, cx| {
                    reject_view.update(cx, |view, cx| {
                        view.decide_agent_approval(
                            message_id,
                            &reject_request,
                            magenta_core::AgentApprovalDecision::Reject,
                            cx,
                        );
                    });
                })
                .map(|button| tabbable_button(button, true)),
        )
        .child(
            Button::new(("agent-approve", message_id.0))
                .small()
                .label(approve_label)
                .accessibility_label("Approve this tool request")
                .when(can_approve_for_run, Button::outline)
                .when(!can_approve_for_run, Button::primary)
                .tooltip("Allow this operation once")
                .on_click(move |_, _, cx| {
                    approve_view.update(cx, |view, cx| {
                        view.decide_agent_approval(
                            message_id,
                            &approve_request,
                            magenta_core::AgentApprovalDecision::Approve,
                            cx,
                        );
                    });
                })
                .map(|button| tabbable_button(button, true)),
        )
        .when(can_approve_for_run, |this| {
            this.child(
                Button::new(("agent-approve-run", message_id.0))
                    .primary()
                    .small()
                    .label("Allow edits for this run")
                    .tooltip(
                        "Allow file edits for this agent run only. Commands and protected files still require approval.",
                    )
                    .on_click(move |_, _, cx| {
                        run_approval_view.update(cx, |view, cx| {
                            view.decide_agent_approval(
                                message_id,
                                &run_request,
                                magenta_core::AgentApprovalDecision::ApproveWorkspaceEditsForRun,
                                cx,
                            );
                        });
                    })
                    .map(|button| tabbable_button(button, true)),
            )
        })
        .into_any_element()
}
