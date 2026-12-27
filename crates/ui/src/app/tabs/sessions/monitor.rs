//! Following a session is local to this view. Only Open changes tabs or read state.
use super::*;
use crate::components::{tabbable_button, visual};
use gpui_kit::component::Disableable as _;

// Labels and cells share the same shrinking columns beside the fixed reader.
fn monitor_columns(
    project: gpui_kit::SharedString,
    conversation: impl IntoElement,
    activity: impl IntoElement,
    status: impl IntoElement,
) -> gpui_kit::Div {
    let column = || div().min_w_0().flex_1().truncate();
    h_flex()
        .w_full()
        .gap(px(12.))
        .items_center()
        .child(
            column()
                .max_w(px(174.))
                // A multi-component label starts with the part that distinguishes
                // otherwise identical folders. Single folder names often differ at the end.
                .when(!project.contains(std::path::MAIN_SEPARATOR), |cell| {
                    cell.text_ellipsis_start()
                })
                .child(project),
        )
        // Reserve room for the provider mark and the action that needs
        // attention before sharing the remaining width between columns.
        .child(column().flex_basis(px(44.)).child(conversation))
        .child(column().flex_basis(px(40.)).child(activity))
        .child(column().min_w(px(112.)).max_w(px(128.)).child(status))
}

fn excerpt(text: &str) -> String {
    let mut chars = text.chars();
    let mut body: String = chars.by_ref().take(2000).collect();
    if chars.next().is_some() {
        body.push('…');
    }
    body
}

impl MainView {
    fn monitor_header(
        &self,
        board: &SessionBoard,
        count: usize,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let close = Button::new("close-session-board")
            .debug_selector(|| "close-session-board".into())
            .ghost()
            .accessibility_label("Close session board")
            .tooltip("Close (Esc)")
            .icon(IconName::Close)
            .on_click(cx.listener(|m, _, w, cx| m.close_session_board(w, cx)));
        let can_edit = self.can_edit_history();
        let attention = self.has_attention();
        let total = format!("{count} session{}", if count == 1 { "" } else { "s" });
        let heading = h_flex()
            .id("session-board-heading")
            .role(Role::Heading)
            .aria_label(format!("Session board · {total}"))
            .flex_grow(1.)
            .items_center()
            .gap(px(16.))
            .child(
                div()
                    .font_family(crate::settings::display_font(cx))
                    .text_size(px(33.))
                    .line_height(px(44.))
                    .font_semibold()
                    .child("Session board"),
            )
            .child(
                div()
                    .id("session-count")
                    .debug_selector(|| "session-count".into())
                    .text_color(cx.theme().muted_foreground)
                    .child(total),
            );
        let actions = h_flex()
            .items_center()
            .flex_wrap()
            .gap(px(12.))
            .child(tabbable_button(
                Button::new("session-jump-attention")
                    .debug_selector(|| "session-jump-attention".into())
                    .ghost()
                    .disabled(!attention)
                    .label("Attention  F8")
                    .on_click(cx.listener(|m, _, w, cx| m.jump_from_session_board(w, cx))),
                attention,
            ))
            .child(Self::session_agents_button(cx))
            .child(tabbable_button(
                Button::new("session-prepare-drafts")
                    .debug_selector(|| "session-prepare-drafts".into())
                    .disabled(!can_edit)
                    .label("Prepare drafts…")
                    .on_click(cx.listener(|m, _, w, cx| m.begin_multi_chat_drafts(w, cx))),
                can_edit,
            ));
        // Keep the entry focus in the top corner even when the tools wrap.
        h_flex()
            .items_start()
            .flex_none()
            .gap(px(16.))
            .mb(px(15.))
            .child(
                h_flex()
                    .min_w_0()
                    .flex_1()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.))
                    .child(heading)
                    .child(actions),
            )
            .child(
                div()
                    .flex_none()
                    .pt(px(6.))
                    .child(tabbable_button(close, true).with_focus(Some(&board.entry_focus))),
            )
            .into_any_element()
    }

    pub(super) fn monitor(&self, board: &SessionBoard, cx: &Context<'_, Self>) -> AnyElement {
        let rows = self.session_rows(cx);
        let projects = self.session_project_labels(&rows, cx);
        let selected = rows.iter().enumerate().find(|(_, r)| {
            board
                .following
                .is_some_and(|t| t.row_id() == r.target.row_id())
        });
        let header = self.monitor_header(board, rows.len(), cx);
        let mut list = v_flex()
            .id("session-board-list")
            // The focus ring extends past the row on all four sides.
            .px(px(4.))
            .pb(px(4.))
            .min_h_0()
            .flex_1()
            .overflow_y_scrollbar();
        for group in SessionGroup::ALL {
            let matching = rows.iter().enumerate().filter(|(_, r)| r.group == group);
            let n = matching.clone().count();
            if n == 0 {
                continue;
            }
            list = list
                .child(
                    div()
                        .id(("session-section", group as usize))
                        .role(Role::Heading)
                        .aria_label(format!("{} · {n}", group.title()))
                        .debug_selector(move || format!("session-group-{group:?}"))
                        .mt(px(14.))
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .py(px(16.))
                        .font_semibold()
                        .text_color(match group {
                            SessionGroup::Attention => cx.theme().magenta,
                            SessionGroup::InProgress => cx.theme().success,
                            SessionGroup::Unread => cx.theme().blue,
                            SessionGroup::Idle => cx.theme().muted_foreground,
                        })
                        .child(format!("{}    {n}", group.title())),
                )
                .children(matching.map(|(index, row)| {
                    self.monitor_row(
                        index,
                        row,
                        projects[index].clone(),
                        board.row_focus.get(&row.target.row_id()),
                        selected.is_some_and(|(_, s)| s.target == row.target),
                        cx,
                    )
                }));
        }
        h_flex()
            .id("session-board")
            .debug_selector(|| "session-board".into())
            .role(Role::Dialog)
            .aria_label("Session board")
            .track_focus(&board.focus)
            .tab_group()
            .key_context("SessionBoard")
            .focus_trap("session-board-focus", &board.focus)
            .absolute()
            .top(crate::components::titlebar::TITLE_BAR_HEIGHT)
            .left(Self::rail_width(px(1160.)))
            .right_0()
            .bottom_0()
            .items_stretch()
            .bg(cx.theme().background)
            .occlude()
            .on_scroll(|_, _, cx| cx.stop_propagation())
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .p(px(32.))
                    .child(header)
                    .when_some(board.notice.clone(), gpui_kit::ParentElement::child)
                    .child(
                        monitor_columns(
                            "Project".into(),
                            "Conversation",
                            "Latest activity",
                            "Status",
                        )
                        .px(px(22.))
                        .text_color(cx.theme().muted_foreground),
                    )
                    .child(list),
            )
            .children(selected.map(|(i, r)| self.monitor_detail(board, r, projects[i].clone(), cx)))
            .into_any_element()
    }

    fn monitor_row(
        &self,
        index: usize,
        row: &SessionRow,
        project: Option<gpui_kit::SharedString>,
        focus: Option<&FocusHandle>,
        selected: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let target = row.target;
        let unread = target
            .conversation()
            .is_some_and(|id| self.response_runs.is_unread(id));
        let status = if row.group == SessionGroup::InProgress {
            "In progress"
        } else if row.group == SessionGroup::Attention {
            if unread { "Unread · Review" } else { "Review" }
        } else if unread {
            "Unread"
        } else if row.active {
            "Open"
        } else if row.closed {
            "Closed tab"
        } else {
            row.group.title()
        };
        let chat = target
            .conversation()
            .and_then(|id| self.sidebar.read(cx).saved_chat(id));
        let project = project.unwrap_or_else(|| "No project".into());
        let activity = target
            .conversation()
            .and_then(|id| self.response_runs.run_for_conversation(id))
            .and_then(|run| run.assistant.message.assistant_trace.entries.last())
            .filter(|_| row.group == SessionGroup::InProgress)
            .map_or_else(|| row.status.to_owned(), |e| e.title.clone());
        let desc = format!("{project} · {} · {activity} · {status}", row.title);
        let b = Button::new(target.row_id())
            .debug_selector(move || format!("session-row-{index}"))
            .ghost()
            .h(px(47.))
            .selected(selected)
            .flex_none()
            .w_full()
            .rounded(px(10.))
            .accessibility_label(desc.clone())
            .tooltip(desc)
            .when(selected, |b| {
                b.bg(cx.theme().tab_active)
                    .text_color(cx.theme().sidebar_accent_foreground)
            })
            .child(
                monitor_columns(
                    project,
                    h_flex()
                        .items_center()
                        .w_full()
                        .gap(px(10.))
                        .child(
                            crate::components::provider_icon(chat.map(|s| &s.provider))
                                .size(px(16.)),
                        )
                        .child(
                            div()
                                .min_w_0()
                                .flex_1()
                                .truncate()
                                .when(matches!(target, SessionTarget::Agent(_)), |title| {
                                    title.text_ellipsis_start()
                                })
                                .font_semibold()
                                .child(row.title.clone()),
                        ),
                    activity,
                    row.status_line(status, cx),
                )
                .px(px(8.)),
            )
            .on_click(cx.listener(move |m, _, _, cx| {
                if let Some(board) = &mut m.tabs.sessions {
                    board.following = Some(target);
                    cx.notify();
                }
            }));
        tabbable_button(b, true)
            .with_focus(focus)
            .raised(selected)
            .into_any_element()
    }
    fn session_activity(
        &self,
        row: &SessionRow,
        project: Option<gpui_kit::SharedString>,
        run: Option<&crate::app::runs::ResponseRun>,
        cx: &App,
    ) -> AnyElement {
        let mut body = v_flex()
            .gap(px(26.))
            .min_h_0()
            .flex_1()
            .overflow_y_scrollbar()
            .when_some(project, |v, name| {
                v.child(div().text_color(cx.theme().muted_foreground).child(name))
            })
            .child(
                div()
                    .text_size(px(24.))
                    .font_semibold()
                    .child(row.title.clone()),
            )
            .child(row.status_line(row.status, cx).font_medium().text_color(
                if row.group == SessionGroup::Attention {
                    cx.theme().magenta
                } else {
                    cx.theme().secondary_foreground
                },
            ));
        if let Some(run) = run {
            let message = &run.assistant.message;
            if let Some(prompt) = &run.user {
                body = body.child(
                    visual::dialogue("session-prompt", true, cx)
                        .text_size(visual::body_size(cx))
                        .line_height(visual::body_leading(cx))
                        .child(excerpt(&prompt.message.content)),
                );
            }
            if !message.content.is_empty() {
                body = body.child(
                    self.reply_bubble("session-response", run, px(17.), cx)
                        .text_size(visual::body_size(cx))
                        .line_height(visual::body_leading(cx))
                        .child(excerpt(&message.content)),
                );
            }
            if !message.assistant_trace.entries.is_empty() {
                body = body.child(
                    v_flex()
                        .gap(px(18.))
                        .p(px(18.))
                        .rounded(px(13.))
                        .bg(cx.theme().tab_bar)
                        .shadow(visual::inset(cx))
                        .when(message.assistant_trace.entries.len() > 32, |body| {
                            body.child("Latest 32 steps")
                        })
                        .children(
                            message
                                .assistant_trace
                                .entries
                                .iter()
                                .rev()
                                .take(32)
                                .rev()
                                .map(|e| {
                                    v_flex().gap(px(6.)).child(e.title.clone()).child(
                                        div()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("{:?}", e.status)),
                                    )
                                }),
                        ),
                );
            }
        }

        body.into_any_element()
    }

    fn monitor_detail(
        &self,
        board: &SessionBoard,
        row: &SessionRow,
        project: Option<gpui_kit::SharedString>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let target = row.target;
        let run = target
            .conversation()
            .and_then(|id| self.response_runs.run_for_conversation(id));
        let name = row.name(project.as_deref());
        let body = self.session_activity(row, project, run, cx);
        v_flex()
            .id("session-reader")
            .role(Role::Group)
            .aria_label(format!("Following {name} · {}", row.status))
            .debug_selector(|| "session-reader".into())
            .w(px(452.))
            .flex_none()
            .bg(cx.theme().sidebar)
            .border_l_1()
            .border_color(cx.theme().border)
            .p(px(30.))
            .gap(px(30.))
            .child(body)
            .child(self.session_controls(board, row, &name, true, cx))
            .into_any_element()
    }

    pub(super) fn session_controls(
        &self,
        board: &SessionBoard,
        row: &SessionRow,
        name: &str,
        wide: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let target = row.target;
        let stop = target
            .conversation()
            .and_then(|id| self.response_runs.run_for_conversation(id))
            .filter(|r| r.is_active())
            .map(crate::app::runs::ResponseRun::assistant_id);
        let action = row.open_label();
        let open = Button::new("session-open")
            .debug_selector(|| "session-open".into())
            .primary()
            .label(if wide { action } else { "Open" })
            .accessibility_label(format!("{action} · {name}"))
            .when(wide, |b| b.h(px(48.)).flex_1())
            .on_click(cx.listener(move |m, _, w, cx| m.open_session_target(target, w, cx)));
        h_flex()
            .flex_none()
            .when(wide, gpui_kit::Styled::w_full)
            .gap(px(if wide { 14. } else { 8. }))
            .when_some(stop, |v, id| {
                v.child(
                    tabbable_button(
                        Button::new("session-stop")
                            .debug_selector(|| "session-stop".into())
                            .accessibility_label(format!("Stop · {name}"))
                            .label("Stop")
                            .when(wide, |b| b.h(px(48.)))
                            .on_click(cx.listener(move |m, _, w, cx| {
                                if m.response_runs
                                    .run_for_message(id)
                                    .is_some_and(crate::app::runs::ResponseRun::is_active)
                                {
                                    if let Some(board) = &m.tabs.sessions {
                                        // The saved run may leave this list. Close stays mounted.
                                        board.entry_focus.focus(w, cx);
                                    }
                                    m.stop_run(id, w, cx);
                                }
                            })),
                        true,
                    )
                    .with_focus(Some(&board.stop_focus))
                    .raised(wide),
                )
            })
            .child(
                tabbable_button(open, true)
                    .with_focus(Some(&board.open_focus))
                    .raised(wide),
            )
            .into_any_element()
    }
}
