use super::*;
use crate::components::{MessageMarkdown, tabbable_button, visual::TabbableButton};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::{Disableable as _, text::TextView};

impl Comparison {
    pub(super) fn results(
        &self,
        round: &Round,
        main: &MainView,
        width: gpui_kit::Pixels,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let narrow = width < px(810.);
        let current = self
            .focused_side
            .or_else(|| narrow.then_some(self.narrow_side));
        let panels = h_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .w_full()
            .overflow_hidden()
            .items_stretch()
            .px(px(12.))
            .pb(px(12.))
            .gap(px(12.))
            .children(
                (0..2)
                    .filter(|index| current.is_none_or(|side| side == *index))
                    .map(|index| self.panel(round, index, main, cx)),
            );
        let stack_footer = width < px(910.);
        let controls = Self::identity_controls(round, stack_footer, cx);
        let (stacked, inline) = if stack_footer {
            (controls, None)
        } else {
            (None, controls)
        };
        v_flex()
            .w_full()
            .min_w_0()
            .min_h_0()
            .flex_1()
            .overflow_hidden()
            .child(self.question(&round.question, cx))
            .child(panels)
            .when_some(round.retry_notice(main), |column, notice| {
                column.child(Self::recovery(notice, main, cx))
            })
            .children(stacked.map(|controls| {
                h_flex()
                    .min_w_0()
                    .flex_none()
                    .px(px(14.))
                    .py(px(7.))
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(controls)
            }))
            .child(
                Self::footer(cx)
                    .child(Self::view_switch(current, narrow, cx))
                    .children(inline)
                    .child(Self::result_actions(round, width < px(500.), cx)),
            )
            .into_any_element()
    }

    fn recovery(
        notice: &'static str,
        main: &MainView,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        h_flex()
            .flex_none()
            .min_w_0()
            .px(px(16.))
            .pb(px(8.))
            .gap(px(8.))
            .child(
                div()
                    .id("compare-recovery")
                    .role(Role::Status)
                    .aria_label(notice)
                    .flex_1()
                    .min_w_0()
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(cx.theme().muted_foreground)
                    .child(notice)
                    .test_support(),
            )
            .when(main.account_state.connected().is_none(), |row| {
                let copy = Button::new("compare-copy-question")
                    .debug_selector(|| "compare-copy-question".into())
                    .small()
                    .outline()
                    .label("Copy question")
                    .accessibility_label("Copy question")
                    .on_click(cx.listener(|main, _, _, cx| main.copy_comparison_question(cx)));
                row.child(tabbable_button(copy, true))
            })
    }

    fn result_actions(
        round: &Round,
        compact: bool,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let running = round.running();
        let complete = round.complete();
        let edit = Button::new("compare-edit")
            .debug_selector(|| "compare-edit".into())
            .outline()
            .small()
            .tooltip("Clear both replies and edit the question or settings")
            .disabled(running)
            .label(if compact { "Edit" } else { "Edit comparison" })
            .accessibility_label("Edit comparison")
            .on_click(cx.listener(|main, _, window, cx| {
                if let Some(dialog) = &mut main.comparison
                    && dialog.round.as_ref().is_some_and(|round| !round.running())
                {
                    dialog.round = None;
                    dialog.prompt.focus_handle(cx).focus(window, cx);
                    main.refresh_comparison_models(window, cx);
                    cx.notify();
                }
            }));
        let synthesis = Button::new("compare-synthesis")
            .debug_selector(|| "compare-synthesis".into())
            .primary()
            .small()
            .label("Draft synthesis")
            .disabled(!complete)
            .tooltip(if complete {
                "Open an editable draft in a new tab"
            } else {
                "Both replies must finish to draft a synthesis"
            })
            .on_click(
                cx.listener(|main, _, window, cx| main.draft_comparison_synthesis(window, cx)),
            );
        h_flex()
            .flex_none()
            .gap(px(6.))
            .child(tabbable_button(edit, !running))
            .child(tabbable_button(synthesis, complete))
    }

    fn identity_controls(
        round: &Round,
        stacked: bool,
        cx: &Context<'_, MainView>,
    ) -> Option<AnyElement> {
        match round.identities {
            Identities::Visible | Identities::Revealed(None) => None,
            Identities::Hidden => {
                Some(Self::vote_controls(round.complete(), stacked, cx).into_any_element())
            }
            Identities::Revealed(Some(preference)) => Some(
                div()
                    .id("compare-preference")
                    .debug_selector(|| "compare-preference".into())
                    .role(Role::Status)
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(match preference {
                        Preference::A => "You preferred A",
                        Preference::B => "You preferred B",
                        Preference::Tie => "You voted for a tie",
                    })
                    .into_any_element(),
            ),
        }
    }

    fn vote_controls(
        complete: bool,
        stacked: bool,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let reveal = Button::new("compare-reveal")
            .debug_selector(|| "compare-reveal".into())
            .ghost()
            .small()
            .label("Reveal models")
            .on_click(cx.listener(|main, _, window, cx| main.reveal_comparison(None, window, cx)));
        h_flex()
            .min_w_0()
            .flex_1()
            .gap(px(10.))
            .when(stacked, gpui_kit::Styled::justify_between)
            .when(!stacked, gpui_kit::Styled::justify_center)
            .items_center()
            .child(if complete {
                Self::vote_choices(cx).into_any_element()
            } else {
                div()
                    .min_w_0()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child("Both replies must finish to vote.")
                    .into_any_element()
            })
            .child(tabbable_button(reveal, true))
    }

    fn vote_choices(cx: &Context<'_, MainView>) -> impl IntoElement {
        h_flex()
            .items_center()
            .gap(px(4.))
            .child(div().mr(px(3.)).text_size(px(12.)).child("Prefer"))
            .children(
                [
                    ("compare-vote-a", "A", "Prefer reply A", Preference::A),
                    ("compare-vote-b", "B", "Prefer reply B", Preference::B),
                    ("compare-vote-tie", "Tie", "Vote for a tie", Preference::Tie),
                ]
                .map(|(id, label, aria_label, vote)| {
                    tabbable_button(
                        Button::new(id)
                            .debug_selector(move || id.into())
                            .outline()
                            .small()
                            .label(label)
                            .accessibility_label(aria_label)
                            .on_click(cx.listener(move |main, _, window, cx| {
                                main.reveal_comparison(Some(vote), window, cx);
                            })),
                        true,
                    )
                }),
            )
    }

    fn question(&self, question: &SharedString, cx: &Context<'_, MainView>) -> impl IntoElement {
        let toggle = Button::new("compare-toggle-question")
            .ghost()
            .xsmall()
            .debug_selector(|| "compare-toggle-question".into())
            .label(if self.question_expanded {
                "Collapse"
            } else {
                "Expand"
            })
            .accessibility_label(if self.question_expanded {
                "Collapse original question"
            } else {
                "Expand original question"
            })
            .on_click(cx.listener(|main, event, window, cx| {
                if let Some(dialog) = &mut main.comparison {
                    dialog.question_expanded = !dialog.question_expanded;
                    if dialog.question_expanded
                        && matches!(event, gpui_kit::ClickEvent::Keyboard(_))
                    {
                        dialog.question_focus.focus(window, cx);
                    }
                    cx.notify();
                }
            }));
        h_flex()
            .id("compare-prompt")
            .debug_selector(|| "compare-prompt".into())
            .flex_none()
            .min_w_0()
            .min_h(px(48.))
            .gap(px(10.))
            .items_center()
            .px(px(16.))
            .py(px(8.))
            .child(
                div()
                    .text_color(cx.theme().muted_foreground)
                    .text_size(px(12.))
                    .font_medium()
                    .child("Question"),
            )
            .child(if self.question_expanded {
                Self::scroll_region(
                    div()
                        .id("compare-question-text")
                        .flex_1()
                        .min_w_0()
                        .max_h(px(96.))
                        .pr(px(10.))
                        .child(
                            div()
                                .debug_selector(|| "compare-original-text".into())
                                .child(question.clone()),
                        ),
                    "Original question",
                    &self.question_scroll,
                    &self.question_focus,
                    cx,
                )
                .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(question.replace(['\r', '\n'], " "))
                    .into_any_element()
            })
            .child(tabbable_button(toggle, true))
    }

    fn view_switch(
        current: Option<usize>,
        narrow: bool,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        h_flex().items_center().gap(px(4.)).children(
            [
                (None, "Both", "both"),
                (Some(0), "A", "0"),
                (Some(1), "B", "1"),
            ]
            .into_iter()
            .filter(|(side, _, _)| side.is_some() || !narrow)
            .map(|(side, label, name)| {
                let button = Button::new(("compare-focus", side.unwrap_or(2)))
                    .debug_selector(move || format!("compare-focus-{name}"))
                    .small()
                    .ghost()
                    .selected(current == side)
                    .toggled(current == side)
                    .label(label)
                    .accessibility_label(side.map_or_else(
                        || "Show both replies".to_owned(),
                        |n| format!("Read reply {}", SIDES[n]),
                    ))
                    .on_click(cx.listener(move |main, _, window, cx| {
                        if let Some(dialog) = &mut main.comparison {
                            // Never leave focus on the reply that just disappeared.
                            if let Some(index) = side {
                                dialog.reply_focus[index].focus(window, cx);
                            }
                            dialog.focused_side = side;
                            cx.notify();
                        }
                    }));
                tabbable_button(button, true)
            }),
        )
    }

    fn panel(
        &self,
        round: &Round,
        index: usize,
        main: &MainView,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let answer = &round.replies[index].answer;
        let scroll = &self.scroll[index];
        let body = div()
            .id(("comparison-answer", index))
            .debug_selector(move || format!("compare-answer-{index}"))
            .flex_1()
            .min_h_0()
            .min_w_0()
            .w_full()
            .child(
                v_flex()
                    .w_full()
                    .min_w_0()
                    .p(px(15.))
                    .gap(px(10.))
                    .when_some(answer.formatted.as_ref(), |column, body| {
                        column.child(
                            div()
                                .debug_selector(move || format!("compare-markdown-{index}"))
                                .w_full()
                                .min_w_0()
                                .child(round.markdown(body, index, cx)),
                        )
                    })
                    .when(
                        matches!(answer.status, Status::Interrupted(reason) if reason != "Stopped" || round.retry_allowed),
                        |column| {
                            column.child(
                                div()
                                    .id(("compare-status", index))
                                    .role(Role::Status)
                                    .text_color(cx.theme().muted_foreground)
                                    .text_size(px(12.))
                                    .child(answer.status.label()),
                            )
                        },
                    ),
            );
        v_flex()
            .id(("compare-card", index))
            .track_focus(&self.reply_scope[index])
            .debug_selector(move || format!("compare-card-{index}"))
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .overflow_hidden()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(px(10.))
            .bg(cx.theme().background)
            .child(Self::answer_header(round, index, main, cx))
            .child(Self::scroll_region(
                body,
                ["Reply A", "Reply B"][index],
                scroll,
                &self.reply_focus[index],
                cx,
            ))
            .into_any_element()
    }

    fn answer_header(
        round: &Round,
        index: usize,
        main: &MainView,
        cx: &Context<'_, MainView>,
    ) -> impl IntoElement {
        let reply = &round.replies[index];
        let answer = &reply.answer;
        let hidden = round.hidden();
        let status = match answer.status {
            Status::Interrupted(reason) if reason != "Stopped" => "Incomplete",
            _ => answer.status.label(),
        };
        let (name, details) = if hidden {
            ("Model hidden".to_owned(), status.to_owned())
        } else {
            let effort = match &reply.generation.effort {
                EffortLevel::None => "Effort off".to_owned(),
                level => format!("{} effort", level.label()),
            };
            let details = match (&answer.status, answer.usage) {
                (Status::Complete, Some(counts)) => format!(
                    "{effort}  ·  {}\u{a0}input / {}\u{a0}output tokens",
                    counts.input_tokens, counts.output_tokens
                ),
                _ => format!("{effort}  ·  {status}"),
            };
            (answer.model.clone(), details)
        };
        h_flex()
            .id(("compare-heading", index))
            .debug_selector(move || format!("compare-heading-{index}"))
            .w_full()
            .flex_none()
            .min_h(px(64.))
            .py(px(8.))
            .items_center()
            .gap(px(10.))
            .px(px(14.))
            .bg(cx.theme().muted.opacity(0.35))
            .border_b_1()
            .border_color(cx.theme().border)
            .child(Self::marker(index, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(
                        div()
                            .when(!hidden, |title| {
                                title.debug_selector(move || format!("compare-identity-{index}"))
                            })
                            .font_semibold()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(name),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .line_height(px(16.))
                            .text_size(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .child(details),
                    ),
            )
            .when(!answer.text.is_empty(), |row| {
                row.child(round.copy_reply_button(index, cx))
            })
            .child(Self::reply_action(round, index, main, cx))
    }

    fn reply_action(
        round: &Round,
        index: usize,
        main: &MainView,
        cx: &Context<'_, MainView>,
    ) -> TabbableButton {
        let answer = &round.replies[index].answer;
        let button = Button::new(("comparison-reply-action", index))
            .small()
            .outline();
        if answer.task.is_some() {
            return tabbable_button(
                button
                    .debug_selector(move || format!("compare-stop-{index}"))
                    .label("Stop")
                    .accessibility_label(format!("Stop reply {}", SIDES[index]))
                    .on_click(cx.listener(move |main, _, _, cx| {
                        if let Some(round) = main
                            .comparison
                            .as_mut()
                            .and_then(|dialog| dialog.round.as_mut())
                        {
                            round.replies[index].answer.stop();
                            cx.notify();
                        }
                    })),
                true,
            );
        }
        let label = if answer.status == Status::Complete {
            "Rerun"
        } else {
            "Retry"
        };
        let available = round.retry_generation(index, main, cx);
        let enabled = available.is_ok();
        let tooltip = available
            .err()
            .unwrap_or("Send a new request for this reply with the same model and effort");
        tabbable_button(
            button
                .debug_selector(move || format!("compare-rerun-{index}"))
                .icon(IconName::RefreshCw)
                .label(label)
                .accessibility_label(format!("{label} reply {}", SIDES[index]))
                .tooltip(tooltip)
                .disabled(!enabled)
                .on_click(
                    cx.listener(move |main, _, _, cx| main.rerun_comparison_reply(index, cx)),
                ),
            enabled,
        )
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Target {
    Question,
    Reply(usize),
    Code(usize, usize),
}

pub(super) struct Confirmation {
    target: Target,
    _expiry: gpui_kit::Task<()>,
}

impl Round {
    fn copied(&self) -> Option<Target> {
        self.copy_confirmation.as_ref().map(|copy| copy.target)
    }

    pub(super) fn copied_question(&self) -> bool {
        self.copied() == Some(Target::Question)
    }

    fn copy_reply_button(&self, side: usize, cx: &Context<'_, MainView>) -> TabbableButton {
        let target = Target::Reply(side);
        let button = copy_button(
            ("comparison-copy", side),
            ["Copy reply A as Markdown", "Copy reply B as Markdown"][side],
            self.copied() == Some(target),
        )
        .on_click(cx.listener(move |main, _, _, cx| {
            main.copy_comparison(target, |round| round.replies[side].answer.text.clone(), cx);
        }));
        tabbable_button(button, true)
    }

    fn markdown(
        &self,
        markdown: &MessageMarkdown,
        side: usize,
        cx: &Context<'_, MainView>,
    ) -> TextView {
        let main = cx.weak_entity();
        let copied = self.copied();
        // This non-virtualized TextView visits the fences in document order.
        // Layout can revisit a block before paint. Reuse its ordinal then.
        let starts = parking_lot::Mutex::new(Vec::new());
        markdown.render(cx).code_block_actions(move |block, _, _| {
            let offset = block.span.map_or(0, |span| span.start);
            let ordinal = {
                let mut starts = starts.lock();
                starts.binary_search(&offset).unwrap_or_else(|index| {
                    starts.insert(index, offset);
                    index
                })
            } + 1;
            let target = Target::Code(side, offset);
            let view = main.clone();
            let code = block.code();
            let button = copy_button(
                (["comparison-code-a", "comparison-code-b"][side], offset),
                format!("Copy code block {ordinal} from reply {}", SIDES[side]),
                copied == Some(target),
            )
            .on_click(move |_, _, cx| {
                cx.stop_propagation();
                _ = view.update(cx, |main, cx| {
                    main.copy_comparison(target, |_| code.to_string(), cx);
                });
            });
            tabbable_button(button, true)
        })
    }
}

fn copy_button(id: (&'static str, usize), label: impl Into<SharedString>, copied: bool) -> Button {
    let label = label.into();
    Button::new(id)
        .icon(if copied {
            IconName::Check
        } else {
            IconName::Copy
        })
        .ghost()
        .xsmall()
        .tooltip(if copied {
            "Copied".into()
        } else {
            label.clone()
        })
        .accessibility_label(label)
}

impl MainView {
    fn copy_comparison_question(&mut self, cx: &mut Context<'_, Self>) {
        self.copy_comparison(Target::Question, |round| round.question.to_string(), cx);
    }

    fn copy_comparison(
        &mut self,
        target: Target,
        text: impl FnOnce(&Round) -> String,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(round) = self
            .comparison
            .as_mut()
            .and_then(|dialog| dialog.round.as_mut())
        else {
            return;
        };
        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text(round)));
        // Replacing the timer also cancels it. A confirmation never
        // disables a control or needs to read the system clipboard.
        round.copy_confirmation = Some(Confirmation {
            target,
            _expiry: cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(2))
                    .await;
                _ = view.update(cx, |main, cx| {
                    if let Some(round) = main.comparison.as_mut().and_then(|d| d.round.as_mut()) {
                        round.copy_confirmation = None;
                        cx.notify();
                    }
                });
            }),
        });
        cx.notify();
    }
}
