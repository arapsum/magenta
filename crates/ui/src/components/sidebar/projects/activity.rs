use std::collections::HashMap;

use gpui_kit::component::spinner::Spinner;

use super::*;

const PRIORITY: [ConversationActivity; 6] = [
    ConversationActivity::AwaitingApproval,
    ConversationActivity::AwaitingReply,
    ConversationActivity::Unsaved,
    ConversationActivity::FailedReply,
    ConversationActivity::Running,
    ConversationActivity::NewReply,
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ProjectActivity([usize; PRIORITY.len()]);

impl ProjectActivity {
    pub(super) fn combined<'a>(items: impl IntoIterator<Item = &'a Self>) -> Self {
        let mut total = Self::default();
        for item in items {
            for (sum, count) in total.0.iter_mut().zip(item.0) {
                *sum += count;
            }
        }
        total
    }

    fn active(self) -> impl Iterator<Item = (ConversationActivity, usize)> {
        PRIORITY
            .into_iter()
            .zip(self.0)
            .filter(|&(_, count)| count > 0)
    }

    pub(super) fn description(self) -> Option<String> {
        let statuses: Vec<_> = self
            .active()
            .map(|(status, count)| format!("{} ({count})", status.label()))
            .collect();
        (!statuses.is_empty()).then(|| statuses.join(" · "))
    }

    pub(super) fn in_progress(self) -> bool {
        self.active().any(|(status, _)| {
            matches!(
                status,
                ConversationActivity::Running
                    | ConversationActivity::AwaitingApproval
                    | ConversationActivity::AwaitingReply
            )
        })
    }

    pub(super) fn render(self, cx: &App) -> Option<AnyElement> {
        let (primary, _) = self.active().next()?;
        let total: usize = self.0.iter().sum();
        Some(
            h_flex()
                .flex_none()
                .items_center()
                .gap(px(3.))
                .min_w(px(13.))
                .child(activity_icon(primary, cx))
                .when(total > 1, |row| {
                    row.child(
                        div()
                            .text_size(px(10.))
                            .text_color(cx.theme().muted_foreground)
                            .child(total.to_string()),
                    )
                })
                .into_any_element(),
        )
    }
}

impl SidebarView {
    pub(super) fn project_activities(&self) -> HashMap<&Path, ProjectActivity> {
        let mut items = HashMap::<_, ProjectActivity>::new();
        for conversation in self.conversations.iter().chain(&self.archived) {
            if conversation.mode == magenta_core::ConversationMode::Agent
                && let (Some(root), Some(activity)) = (
                    conversation.workspace_root.as_deref(),
                    conversation.activity,
                )
            {
                let index = PRIORITY
                    .iter()
                    .position(|status| *status == activity)
                    .expect("all conversation activities have a priority");
                items.entry(root).or_default().0[index] += 1;
            }
        }
        items
    }
}

pub(in crate::components::sidebar) fn activity_icon(
    activity: ConversationActivity,
    cx: &App,
) -> AnyElement {
    match activity {
        ConversationActivity::Running => Spinner::new()
            .xsmall()
            .color(cx.theme().warning)
            .into_any_element(),
        ConversationActivity::AwaitingApproval => Icon::empty()
            .path("icons/agent-shield-check.svg")
            .xsmall()
            .text_color(cx.theme().warning)
            .into_any_element(),
        ConversationActivity::AwaitingReply => Icon::new(gpui_kit::assets::IconName::MessageSquare)
            .xsmall()
            .text_color(cx.theme().warning)
            .into_any_element(),
        ConversationActivity::NewReply => div()
            .flex_none()
            .rounded_full()
            .size(px(7.))
            .bg(cx.theme().success)
            .into_any_element(),
        ConversationActivity::FailedReply | ConversationActivity::Unsaved => {
            Icon::new(IconName::CircleX)
                .xsmall()
                .text_color(cx.theme().danger)
                .into_any_element()
        }
    }
}
