use gpui_kit::component::{Disableable as _, checkbox::Checkbox, input::Textarea};
use gpui_kit::{Pixels, Size, assets::IconName as Glyph};

use super::*;
use crate::components::{tabbable_button, visual::FloatingSurface as _};

impl SessionGroup {
    pub(super) const ALL: [Self; 4] = [Self::Attention, Self::InProgress, Self::Unread, Self::Idle];

    pub(super) const fn title(self) -> &'static str {
        match self {
            Self::Attention => "Needs attention",
            Self::InProgress => "In progress",
            Self::Unread => "Unread replies",
            Self::Idle => "Idle",
        }
    }
}

impl MainView {
    pub(in crate::app) fn render_session_board(
        &self,
        viewport: Size<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Option<AnyElement> {
        let board = self.tabs.sessions.as_ref()?;
        // A reply can finish without a click. Keep focus inside the board
        // when its Stop button disappears. Other controls retain focus.
        if board.stop_focus.is_focused(window)
            && !board
                .following
                .and_then(SessionTarget::conversation)
                .is_some_and(|id| self.response_runs.has_active_for(Some(id)))
        {
            board.entry_focus.focus(window, cx);
        }
        if viewport.width >= px(1160.) && board.draft.is_none() {
            return Some(self.monitor(board, cx));
        }
        let title = if board.draft.is_some() {
            "Multi-chat drafts"
        } else {
            "Session board"
        };
        let close = Button::new("close-session-board")
            .debug_selector(|| "close-session-board".into())
            .ghost()
            .small()
            .icon(IconName::Close)
            .accessibility_label("Close session board")
            .tooltip("Close (Esc)")
            .on_click(cx.listener(|main, _, window, cx| main.close_session_board(window, cx)));
        let panel = v_flex()
            .id("session-board")
            .debug_selector(|| "session-board".into())
            .role(Role::Dialog)
            .aria_label(title)
            .track_focus(&board.focus)
            .tab_group()
            .focus_trap("session-board-focus", &board.focus)
            .key_context("SessionBoard")
            .w_full()
            .max_w(px(620.))
            .h(viewport.height - px(24.))
            .min_h_0()
            .max_h(px(580.))
            .floating_panel(cx)
            .overflow_hidden()
            .child(
                h_flex()
                    .items_center()
                    .justify_between()
                    .flex_none()
                    .px(px(16.))
                    .py(px(9.))
                    .border_b_1()
                    .border_color(cx.theme().border)
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Icon::new(Glyph::Layers)
                                    .small()
                                    .text_color(cx.theme().magenta),
                            )
                            .child(div().font_semibold().text_size(px(16.)).child(title)),
                    )
                    .child(tabbable_button(close, true).with_focus(Some(&board.entry_focus))),
            )
            .child(board.draft.as_ref().map_or_else(
                || self.session_list(board, cx).into_any_element(),
                |draft| self.render_multi_chat_drafts(draft, cx).into_any_element(),
            ));
        Some(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(12.))
                .occlude()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .child(panel)
                .into_any_element(),
        )
    }

    pub(super) fn session_agents_button(cx: &Context<'_, Self>) -> AnyElement {
        tabbable_button(
            Button::new("session-agents")
                .debug_selector(|| "session-agents".into())
                .outline()
                .small()
                .label("Coding agents")
                .accessibility_label("Open coding agents")
                .on_click(cx.listener(|main, _, window, cx| {
                    main.close_session_board(window, cx);
                    main.open_coding_agents(window, cx);
                })),
            true,
        )
        .into_any_element()
    }

    fn session_list_actions(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let has_attention = self.has_attention();
        let can_edit = self.can_edit_history();
        h_flex()
            .flex_none()
            .flex_wrap()
            .gap(px(6.))
            .px(px(12.))
            .py(px(8.))
            .child(tabbable_button(
                Button::new("session-jump-attention")
                    .debug_selector(|| "session-jump-attention".into())
                    .outline()
                    .small()
                    .label("Jump to attention")
                    .tooltip("Open the next pending decision (F8)")
                    .disabled(!has_attention)
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.jump_from_session_board(window, cx);
                    })),
                has_attention,
            ))
            .child(Self::session_agents_button(cx))
            .child(tabbable_button(
                Button::new("session-prepare-drafts")
                    .debug_selector(|| "session-prepare-drafts".into())
                    .outline()
                    .small()
                    .label("Prepare drafts…")
                    .disabled(!can_edit)
                    .on_click(cx.listener(|main, _, window, cx| {
                        main.begin_multi_chat_drafts(window, cx);
                    })),
                can_edit,
            ))
    }
    fn session_list(&self, board: &SessionBoard, cx: &Context<'_, Self>) -> impl IntoElement {
        let rows = self.session_rows(cx);
        let projects = self.session_project_labels(&rows, cx);
        let followed = board
            .following
            .and_then(|t| rows.iter().position(|r| r.target.row_id() == t.row_id()));
        v_flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(self.session_list_actions(cx))
            .when_some(board.notice.as_ref(), |panel, notice| {
                panel.child(
                    div()
                        .id("multi-chat-drafts-prepared")
                        .debug_selector(|| "multi-chat-drafts-prepared".into())
                        .role(Role::Status)
                        .mx(px(12.))
                        .px(px(9.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(cx.theme().magenta.opacity(0.08))
                        .text_size(px(12.))
                        .child(notice.clone()),
                )
            })
            .child(
                v_flex()
                    .id("session-board-list")
                    .flex_1()
                    .min_h_0()
                    .gap(px(9.))
                    .p(px(12.))
                    .overflow_y_scrollbar()
                    .children(SessionGroup::ALL.into_iter().filter_map(|group| {
                        let subset = rows
                            .iter()
                            .enumerate()
                            .filter(|(_, row)| row.group == group);
                        let count = subset.clone().count();
                        (count > 0).then(|| {
                            v_flex()
                                .flex_none()
                                .gap(px(4.))
                                .child(
                                    div()
                                        .id(("session-section", group as usize))
                                        .role(Role::Heading)
                                        .aria_label(format!("{} · {count}", group.title()))
                                        .debug_selector(move || format!("session-group-{group:?}"))
                                        .px(px(6.))
                                        .py(px(4.))
                                        .text_size(px(12.))
                                        .font_medium()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(format!("{} · {count}", group.title())),
                                )
                                .children(subset.map(|(index, row)| {
                                    Self::session_row(
                                        row,
                                        index,
                                        projects[index].as_deref(),
                                        board.row_focus.get(&row.target.row_id()),
                                        followed == Some(index),
                                        cx,
                                    )
                                }))
                        })
                    })),
            )
            .when_some(followed, |panel, index| {
                let row = &rows[index];
                let name = row.name(projects[index].as_deref());
                panel.child(
                    h_flex()
                        .id("session-reader")
                        .role(Role::Group)
                        .aria_label(format!("Following {name} · {}", row.status))
                        .w_full()
                        .p(px(10.))
                        .flex_none()
                        .items_center()
                        .gap(px(8.))
                        .child(div().flex_1().min_w_0().truncate().child(name.clone()))
                        .child(self.session_controls(board, row, &name, false, cx)),
                )
            })
    }

    fn session_row(
        row: &SessionRow,
        index: usize,
        project: Option<&str>,
        focus: Option<&FocusHandle>,
        followed: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        let target = row.target;
        let mut status = row.status.to_owned();
        if row.active {
            status.push_str(if matches!(target, SessionTarget::Agent(_)) {
                " · Focused agent"
            } else {
                " · Focused tab"
            });
        } else if row.closed {
            status.push_str(" · Closed tab");
        }
        let detail = match project {
            Some(label) if matches!(target, SessionTarget::Agent(_)) => {
                // Agent titles already include the folder name. Keep a
                // disambiguating parent path, after the decision status.
                if row
                    .project
                    .as_deref()
                    .and_then(std::path::Path::file_name)
                    .is_some_and(|name| name == label)
                {
                    status.clone()
                } else {
                    format!("{status} · {label}")
                }
            }
            Some(label) => format!("{label} · {status}"),
            None => status.clone(),
        };
        let title = format!("{} · {status}", row.name(project));
        tabbable_button(
            Button::new(target.row_id())
                .debug_selector(move || format!("session-row-{index}"))
                .ghost()
                .flex_none()
                .min_h(px(46.))
                .h((theme.font_size * 2.6 + px(5.)).max(px(46.)))
                .w_full()
                .selected(followed)
                .accessibility_label(title.clone())
                .tooltip(title)
                .on_click(cx.listener(move |main, _, _, cx| {
                    if let Some(board) = &mut main.tabs.sessions {
                        board.following = Some(target);
                        cx.notify();
                    }
                }))
                .child(
                    v_flex()
                        .w_full()
                        .min_w_0()
                        .items_start()
                        .gap(px(2.))
                        .child(
                            div()
                                .w_full()
                                .truncate()
                                .when(matches!(target, SessionTarget::Agent(_)), |title| {
                                    title.text_ellipsis_start()
                                })
                                .text_size((theme.font_size - px(3.)).max(px(13.)))
                                .font_medium()
                                .child(row.title.clone()),
                        )
                        .child(
                            row.status_line(detail, cx)
                                .w_full()
                                .text_color(if row.group == SessionGroup::Attention {
                                    theme.warning
                                } else {
                                    theme.muted_foreground
                                })
                                .text_size((theme.font_size - px(4.)).max(px(12.))),
                        ),
                ),
            true,
        )
        .with_focus(focus)
    }

    fn render_multi_chat_drafts(
        &self,
        draft: &drafts::MultiChatDraft,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let selected = draft.recipients.len();
        let ready = selected > 0
            && !draft.input.read(cx).value().trim().is_empty()
            && self.can_edit_history();
        v_flex()
            .w_full()
            .flex_1()
            .min_h_0()
            .child(
                v_flex()
                    .id("multi-chat-draft-form")
                    .flex_1()
                    .min_h_0()
                    .gap(px(9.))
                    .p(px(12.))
                    .overflow_y_scrollbar()
                    .child(
                        div()
                            .flex_none()
                            .debug_selector(|| "multi-chat-draft-input".into())
                            .child(
                                Textarea::new(&draft.input)
                                    .w_full()
                                    .aria_label("Shared instruction"),
                            ),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .font_medium()
                            .child("Choose recipient tabs"),
                    )
                    .children(
                        self.open_tabs()
                            .enumerate()
                            .map(|(index, tab)| self.draft_recipient(tab, index, draft, cx)),
                    )
                    .when_some(draft.error, |form, error| {
                        form.child(
                            div()
                                .id("multi-chat-draft-changed")
                                .role(Role::Alert)
                                .text_size(px(12.))
                                .text_color(cx.theme().warning)
                                .child(error),
                        )
                    }),
            )
            .child(
                v_flex()
                    .flex_none()
                    .gap(px(8.))
                    .p(px(12.))
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .child(
                        div()
                            .text_color(cx.theme().muted_foreground)
                            .text_size(px(12.))
                            .child("Review and send each draft in its chat."),
                    )
                    .child(
                        h_flex()
                            .justify_end()
                            .flex_wrap()
                            .gap(px(7.))
                            .child(tabbable_button(
                                Button::new("cancel-multi-chat-drafts")
                                    .ghost()
                                    .small()
                                    .label("Back")
                                    .on_click(cx.listener(|main, _, window, cx| {
                                        main.discard_multi_chat_drafts(window, cx);
                                    })),
                                true,
                            ))
                            .child(tabbable_button(
                                Button::new("prepare-multi-chat-drafts")
                                    .debug_selector(|| "prepare-multi-chat-drafts".into())
                                    .primary()
                                    .small()
                                    .label(match selected {
                                        0 => "Prepare drafts".to_owned(),
                                        1 => "Prepare 1 draft".to_owned(),
                                        _ => format!("Prepare {selected} drafts"),
                                    })
                                    .disabled(!ready)
                                    .on_click(cx.listener(|main, _, window, cx| {
                                        main.prepare_multi_chat_drafts(window, cx);
                                    })),
                                ready,
                            )),
                    ),
            )
    }

    fn draft_recipient(
        &self,
        tab: &ConversationTab,
        index: usize,
        draft: &drafts::MultiChatDraft,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let key = tab.key();
        let recipient = drafts::Recipient::for_tab(tab, cx);
        let selected = draft.recipients.contains(&recipient);
        let blocker = self.draft_blocker(tab, cx);
        let title = self.tab_title(tab, cx);
        let mut detail = format!("Tab {}", index + 1);
        if key == self.tab.key() {
            detail.push_str(" · Focused");
        }
        if let Some(blocker) = blocker {
            detail.push_str(" · ");
            detail.push_str(blocker);
        }
        if let Some(root) = &recipient.workspace {
            detail.push_str(" · ");
            detail.push_str(&root.to_string_lossy());
        }
        Checkbox::new(("multi-chat-recipient", key))
            .debug_selector(move || format!("multi-chat-recipient-{index}"))
            .checked(selected)
            .disabled(blocker.is_some() && !selected)
            .w_full()
            .flex_none()
            .px(px(8.))
            .py(px(5.))
            .rounded(px(6.))
            .accessibility_label(format!("{title}, {detail}"))
            .tooltip(format!("{title} · {detail}"))
            .on_change(cx.listener(move |main, checked: &bool, _, cx| {
                main.select_draft_recipient(&recipient, *checked, cx);
            }))
            .child(
                v_flex()
                    .min_w_0()
                    .flex_1()
                    .gap(px(2.))
                    .child(div().truncate().text_size(px(13.)).child(title))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(cx.theme().muted_foreground)
                            .child(detail),
                    ),
            )
    }
}
