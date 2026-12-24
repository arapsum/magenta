use gpui_kit::component::input::{Textarea, TextareaState};
use magenta_core::{AgentOwnerQuestion, MAX_AGENT_OWNER_REPLY_BYTES, MessageId};

use super::*;
use crate::app::runs::ResponseRun;

pub(super) struct QuestionReply {
    target: ReviewTarget,
    id: usize,
    input: Entity<TextareaState>,
    _subscription: Subscription,
}

impl MainView {
    pub(in crate::app) fn open_agent_question_from_conversation(
        &mut self,
        message: MessageId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(run) = self.response_runs.run_for_message(message) else {
            return;
        };
        if self.tab.id != Some(run.conversation.id) || run.owner_question().is_none() {
            return;
        }
        let target = run.review_target();
        if self.can_open_dialog(cx) {
            self.open_review_inbox(window, cx);
            self.show_question_reply(target, window, cx);
        }
    }

    pub(super) fn show_question_reply(
        &mut self,
        target: ReviewTarget,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let Some(question) = self
            .response_runs
            .run_for_message(target.message)
            .filter(|run| run.conversation.id == target.conversation)
            .and_then(ResponseRun::owner_question)
        else {
            return false;
        };
        let Some(inbox) = &mut self.review_inbox else {
            return false;
        };
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .rows(3)
                .placeholder("Your reply")
        });
        let subscription = cx.subscribe(&input, |_, _, _: &InputEvent, cx| cx.notify());
        input.read(cx).focus_handle(cx).focus(window, cx);
        inbox.question = Some(QuestionReply {
            target,
            id: question.id,
            input,
            _subscription: subscription,
        });
        cx.notify();
        true
    }

    fn close_question_reply(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let initial_target = self.initial_review_target();
        if let Some(inbox) = &mut self.review_inbox {
            inbox.question = None;
            inbox.initial_target = initial_target;
            inbox.entry_focus.focus(window, cx);
            cx.notify();
        }
    }

    fn question_reply_run(
        &self,
        reply: &QuestionReply,
    ) -> Option<(&ResponseRun, &AgentOwnerQuestion)> {
        let run = self.response_runs.run_for_message(reply.target.message)?;
        let question = run.owner_question()?;
        (run.conversation.id == reply.target.conversation && question.id == reply.id)
            .then_some((run, question))
    }

    fn send_question_reply(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(reply) = self
            .review_inbox
            .as_ref()
            .and_then(|inbox| inbox.question.as_ref())
        else {
            return;
        };
        let message = reply.target.message;
        let answer = reply.input.read(cx).value();
        if self
            .response_runs
            .reply_to_owner_question(message, reply.id, &answer)
        {
            self.sync_run(message, cx);
            self.close_question_reply(window, cx);
        }
    }

    fn stop_question_run(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(reply) = self
            .review_inbox
            .as_ref()
            .and_then(|inbox| inbox.question.as_ref())
            && self.question_reply_run(reply).is_some()
        {
            self.stop_run(reply.target.message, window, cx);
            self.close_question_reply(window, cx);
        }
    }

    pub(super) fn render_question_reply(
        &self,
        reply: &QuestionReply,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let target = reply.target;
        let live = self.question_reply_run(reply);
        v_flex()
            .debug_selector(|| "review-owner-question".into())
            .w_full()
            .gap(px(12.))
            .p(px(6.))
            .child(
                h_flex()
                    .justify_between()
                    .gap(px(6.))
                    .child(
                        Button::new("back-to-review-list")
                            .ghost()
                            .small()
                            .label("Back to inbox")
                            .on_click(cx.listener(|main, _, window, cx| {
                                main.close_question_reply(window, cx)
                            }))
                            .map(|button| tabbable_button(button, true)),
                    )
                    .when(live.is_some(), |row| {
                        row.child(
                            Button::new("question-open-conversation")
                                .ghost()
                                .small()
                                .label("Open conversation")
                                .on_click(cx.listener(move |main, _, window, cx| {
                                    main.open_review_conversation(target, window, cx);
                                }))
                                .map(|button| tabbable_button(button, true)),
                        )
                    }),
            )
            .child(live.map_or_else(
                || {
                    div()
                        .id("review-question-closed")
                        .role(Role::Status)
                        .child("This question is closed.")
                        .into_any_element()
                },
                |(run, question)| {
                    Self::question_reply_form(reply, run, question, cx).into_any_element()
                },
            ))
    }

    fn question_reply_form(
        reply: &QuestionReply,
        run: &ResponseRun,
        question: &AgentOwnerQuestion,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let value = reply.input.read(cx).value();
        let valid = AgentOwnerQuestion::accepts_reply(&value);
        let title =
            crate::components::conversation::polished_conversation_title(&run.conversation.title);
        v_flex()
            .w_full()
            .gap(px(9.))
            .child(div().text_size(px(15.)).font_semibold().child(title))
            .when_some(run.conversation.workspace_root.as_ref(), |this, root| {
                this.child(
                    div()
                        .w_full()
                        .truncate()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .child(root.display().to_string()),
                )
            })
            .child(
                div()
                    .id("review-question-text")
                    .max_h(px(120.))
                    .overflow_y_scrollbar()
                    .text_size(px(14.))
                    .child(question.prompt.clone()),
            )
            .child(
                v_flex()
                    .id("review-question-limits")
                    .debug_selector(|| "review-question-limits".into())
                    .gap(px(2.))
                    .text_color(cx.theme().muted_foreground)
                    .text_size(px(12.))
                    .child(format!(
                        "Remaining after this reply • {} continuation rounds • {} tool calls",
                        question.remaining_rounds, question.remaining_tool_calls
                    ))
                    .child("Magenta has no monetary limit for this run."),
            )
            .child(
                div()
                    .debug_selector(|| "review-question-reply-input".into())
                    .child(
                        Textarea::new(&reply.input)
                            .w_full()
                            .aria_label("Reply to the project agent"),
                    ),
            )
            .when(value.len() > MAX_AGENT_OWNER_REPLY_BYTES, |form| {
                form.child(
                    div()
                        .id("review-question-reply-too-long")
                        .role(Role::Alert)
                        .text_size(px(12.))
                        .text_color(cx.theme().danger)
                        .child("Shorten your reply to 8 KiB."),
                )
            })
            .child(
                h_flex()
                    .justify_end()
                    .gap(px(8.))
                    .child(
                        Button::new("review-question-stop")
                            .debug_selector(|| "review-question-stop".into())
                            .outline()
                            .small()
                            .label("Stop run")
                            .on_click(
                                cx.listener(|main, _, window, cx| {
                                    main.stop_question_run(window, cx)
                                }),
                            )
                            .map(|button| tabbable_button(button, true)),
                    )
                    .child(
                        Button::new("review-question-send")
                            .debug_selector(|| "review-question-send".into())
                            .primary()
                            .small()
                            .label("Reply and resume")
                            .disabled(!valid)
                            .on_click(cx.listener(|main, _, window, cx| {
                                main.send_question_reply(window, cx)
                            }))
                            .map(|button| tabbable_button(button, valid)),
                    ),
            )
    }
}
