use gpui_kit::{
    AnyElement, App, Context, IntoElement, component::h_flex, component::v_flex, div, prelude::*,
    px,
};
use magenta_core::task_queue::Change;

use super::{QueueWindow, Screen, button, heading, hint, short_oid, test_status, value};

impl QueueWindow {
    pub(super) fn page(&self, cx: &Context<'_, Self>) -> AnyElement {
        match &self.screen {
            Screen::Detail => self.detail_page(cx),
            Screen::Plan => v_flex().gap(px(12.)).child(heading("Approved plan")).child(self.plan.render(cx)).into_any_element(),
            Screen::CompareTests => self.compare_tests(cx),
            Screen::Edit(form) => form.render(self, cx),
            Screen::ClaimName(form) => form.render(self, cx),
            Screen::Test(form) => form.render(self, cx),
            Screen::ConfirmClaim(_, claim) => {
                let worktree = &claim.worktree;
                v_flex().gap(px(16.))
                    .child(heading("Review build worktree"))
                    .child(value("Claimant", claim.claimant.clone(), cx))
                    .child(value("Branch", worktree.branch.clone(), cx))
                    .child(value("Folder", worktree.destination.display().to_string(), cx))
                    .child(value("Starting commit", worktree.head.oid.clone(), cx))
                    .child(h_flex().child(button("queue-confirm-claim", "Claim and create worktree", true, !self.busy(), cx, |view, window, cx| {
                        view.confirm_claim(window, cx);
                    })))
                    .into_any_element()
            }
            Screen::ConfirmReclaim(version) => {
                let version = *version;
                confirm("Reclaim this work item?", "Find the previous checkout under Worktrees. A new claim uses a different worktree.", button(
                    "queue-confirm-reclaim", "Reclaim work item", true, !self.busy(), cx,
                    move |view, window, cx| view.edit(Change::Reclaim(version), window, cx),
                ), cx)
            }
            Screen::ConfirmReturnToBuild(version) => {
                let version = *version;
                confirm("Return this item to build?", "Submit the next worktree commit with its own test results. Check Project changes for any edits already applied.", button(
                    "queue-confirm-return", "Return to build", true, !self.busy(), cx,
                    move |view, window, cx| view.edit(Change::ReturnToBuild(version), window, cx),
                ), cx)
            }
            Screen::ConfirmRemove(version) => {
                let version = *version;
                confirm("Remove this work item?", "Its title and acceptance checks will be deleted.", button(
                    "queue-confirm-remove", "Remove work item", true, !self.busy(), cx,
                    move |view, window, cx| view.edit(Change::Remove(version), window, cx),
                ), cx)
            }
            Screen::Approve(_, target) => v_flex().gap(px(16.))
                .child(heading("Approve project integration"))
                .child(hint("Apply the reviewed patch to the original project, then commit it in Project changes.", cx))
                .child(value("Branch", target.branch.clone().unwrap_or_default(), cx))
                .child(value("Target commit", target.oid.clone(), cx))
                .child(value("Reviewed worktree commit", self.item().and_then(|item| item.state().review()).map_or_else(String::new, |review| review.tip.clone()), cx))
                .child(self.overlap_panel(cx))
                .child(h_flex().child(button("queue-approve-and-apply", "Approve and apply patch", true, !self.busy(), cx, |view, window, cx| view.approve(window, cx))))
                .into_any_element(),
            Screen::Preview(..) => div().into_any_element(),
        }
    }

    fn compare_tests(&self, cx: &Context<'_, Self>) -> AnyElement {
        use gpui_kit::component::{ActiveTheme as _, StyledExt as _};

        let items = self
            .queue()
            .into_iter()
            .flat_map(magenta_core::task_queue::Queue::items);
        v_flex()
            .gap(px(12.))
            .child(heading("Compare test results"))
            .child(hint(
                "Results recorded by the project owner for each worktree commit.",
                cx,
            ))
            .children(items.map(|item| {
                let review = item.state().review();
                let test = review.and_then(|review| review.test.as_ref());
                let (label, color) = test_status(test.map(|test| test.outcome), cx);
                v_flex()
                    .gap(px(7.))
                    .p(px(12.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .child(
                        h_flex()
                            .gap(px(10.))
                            .items_center()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_medium()
                                    .child(item.definition().title.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(px(12.))
                                    .text_color(color)
                                    .child(label),
                            ),
                    )
                    .when_some(review, |card, review| {
                        card.child(hint(format!("Commit {}", short_oid(&review.tip)), cx))
                    })
                    .when_some(test, |card, test| {
                        card.child(
                            div()
                                .font_family(cx.theme().mono_font_family.clone())
                                .text_size(px(12.))
                                .child(test.command.clone()),
                        )
                        .when(!test.notes.is_empty(), |card| {
                            card.child(hint(test.notes.clone(), cx))
                        })
                    })
            }))
            .into_any_element()
    }
}

fn confirm(title: &'static str, message: &'static str, action: AnyElement, cx: &App) -> AnyElement {
    v_flex()
        .gap(px(14.))
        .child(heading(title))
        .child(hint(message, cx))
        .child(h_flex().child(action))
        .into_any_element()
}
