//! A result preserves the original title hit. Only an explicit visit to a
//! message replaces the target. Never infer a sequence from a row number.
use super::*;
use crate::components::{tabbable_button, visual};
use magenta_core::ConversationMatch;

#[derive(Default)]
pub(in crate::app) struct Matches {
    pub rows: HashMap<ConversationId, Vec<ConversationMatch>>,
    pub index: usize,
    pub incomplete: bool,
}

impl Matches {
    pub fn target(&self, mut row: ConversationSearchResult) -> ConversationSearchResult {
        if let Some(m) = self
            .rows
            .get(&row.conversation_id)
            .and_then(|matches| matches.get(self.index))
        {
            row.message_id = Some(m.message_id);
            row.message_sequence = Some(m.message_sequence);
            row.snippet.clone_from(&m.snippet);
            row.snippet_highlights.clone_from(&m.snippet_highlights);
        }
        row
    }
}

impl MainView {
    pub(super) fn step_match(&mut self, forward: bool, cx: &mut Context<'_, Self>) {
        let query = self.finder_input.read(cx).value();
        let Some(row) = self
            .finder_rows(query.trim(), cx)
            .into_iter()
            .nth(self.finder_selected)
        else {
            return;
        };
        let Some(items) = self
            .finder_matches
            .rows
            .get(&row.result.conversation_id)
            .filter(|r| !r.is_empty())
        else {
            return;
        };
        let n = items.len();
        let pos = &mut self.finder_matches.index;
        *pos = (*pos + if forward { 1 } else { n - 1 }) % n;
        cx.notify();
    }

    fn search_result_row(&self, row: FinderRow, i: usize, cx: &Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let id = row.result.conversation_id;
        let chat = self.sidebar.read(cx).saved_chat(id);
        let active = i == self.finder_selected;
        let n = self
            .finder_matches
            .rows
            .get(&id)
            .map_or_else(|| usize::from(row.result.message_id.is_some()), Vec::len);
        let label = match n {
            0 => "Title".to_owned(),
            1 => "1 match".into(),
            n => format!("{n} matches"),
        };
        let b = Button::new(("finder-conversation", id.0))
            .debug_selector(move || format!("finder-conversation-{}", id.0))
            .role(Role::ListBoxOption)
            .selected(active)
            .accessibility_label(format!(
                "{} · {label} · {}",
                row.result.title, row.result.snippet
            ))
            .ghost()
            .w_full()
            .p_0()
            .flex_none()
            .h(px(106.))
            .rounded(px(13.))
            .when(active, |b| {
                b.bg(theme.tab_active).child(visual::selection_mark(cx))
            })
            .child(
                v_flex()
                    .w_full()
                    .px(px(16.))
                    .gap(px(8.))
                    .text_size(px(14.))
                    .child(
                        h_flex()
                            .justify_between()
                            .text_color(if active {
                                theme.sidebar_accent_foreground
                            } else {
                                theme.muted_foreground
                            })
                            .child(
                                h_flex()
                                    .gap(px(12.))
                                    .flex_1()
                                    .min_w_0()
                                    .when_some(
                                        chat.and_then(|c| c.workspace_root.as_ref())
                                            .and_then(|p| p.file_name()),
                                        |v, n| {
                                            v.child(
                                                div()
                                                    .min_w_0()
                                                    .truncate()
                                                    .child(n.to_string_lossy().into_owned()),
                                            )
                                            .child("·")
                                        },
                                    )
                                    .child(label),
                            )
                            .child(row.updated),
                    )
                    .child(
                        h_flex()
                            .gap(px(10.))
                            .items_center()
                            .child(
                                crate::components::provider_icon(chat.map(|s| &s.provider))
                                    .size(px(18.)),
                            )
                            .child(div().truncate().text_size(px(18.)).font_semibold().child(
                                highlighted_text(row.result.title, row.result.title_highlights, cx),
                            )),
                    )
                    .child(
                        div()
                            .truncate()
                            .font_family(theme.mono_font_family.clone())
                            .child(highlighted_text(
                                row.result.snippet,
                                row.result.snippet_highlights,
                                cx,
                            )),
                    ),
            )
            .on_click(cx.listener(move |m, _, _, cx| {
                m.finder_selected = i;
                m.finder_matches.index = 0;
                cx.notify();
            }));
        tabbable_button(b, true).raised(active).into_any_element()
    }

    pub(super) fn search_page(
        &self,
        width: gpui_kit::Pixels,
        rows: Vec<FinderRow>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let selected = rows
            .get(self.finder_selected)
            .map(|r| self.finder_matches.target(r.result.clone()));
        let count = rows.len();
        let hits = rows
            .iter()
            .map(|r| {
                self.finder_matches
                    .rows
                    .get(&r.result.conversation_id)
                    .map_or_else(|| usize::from(r.result.message_id.is_some()), Vec::len)
            })
            .sum::<usize>();
        let mut list = self.finder_list().p(px(16.)).gap(px(8.));
        for (i, row) in rows.into_iter().enumerate() {
            list = list.child(self.search_result_row(row, i, cx));
        }
        if self.offers_new_chat(cx) {
            list = list.child(Self::finder_new_chat_row(
                self.finder_filter.workspace_root.is_some(),
                count == self.finder_selected,
                cx.entity(),
                cx,
            ));
        }
        let preview = selected.map(|r| self.match_preview(r, cx));
        h_flex()
            .flex_1()
            .w_full()
            .min_h_0()
            .items_stretch()
            .child(
                v_flex()
                    .w((width * 0.38).min(px(584.)))
                    .h_full()
                    .bg(theme.tab_bar)
                    .border_r_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex_none()
                            .px(px(40.))
                            .pt(px(24.))
                            .pb(px(10.))
                            .font_semibold()
                            .child(format!(
                                "{count} conversations   ·   {hits} message matches{}",
                                if self.finder_matches.incomplete {
                                    " (partial)"
                                } else {
                                    ""
                                }
                            )),
                    )
                    .child(list),
            )
            .children(preview)
            .into_any_element()
    }

    fn match_button(forward: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let (key, label) = if forward {
            ("finder-next-hit", "Next match (Alt+↓)")
        } else {
            ("finder-prev-hit", "Previous match (Alt+↑)")
        };

        let b = Button::new(key)
            .ghost()
            .accessibility_label(label)
            .tooltip(label)
            .icon(if forward {
                IconName::ChevronDown
            } else {
                IconName::ChevronUp
            })
            .on_click(cx.listener(move |m, _, _, cx| m.step_match(forward, cx)));
        tabbable_button(b, true)
    }
    fn match_status(&self, result: &ConversationSearchResult) -> (String, usize) {
        let n = self
            .finder_matches
            .rows
            .get(&result.conversation_id)
            .map_or(0, Vec::len);
        let text = if n > 0 {
            format!("Match {} of {n}", self.finder_matches.index + 1)
        } else if result.message_id.is_some() {
            "Matching message".into()
        } else {
            "Title match".into()
        };
        (text, n)
    }
    fn match_preview(
        &self,
        result: ConversationSearchResult,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let (status, n) = self.match_status(&result);
        v_flex()
            .min_w_0()
            .flex_1()
            .h_full()
            .p(px(36.))
            .gap(px(26.))
            .bg(cx.theme().background)
            .child(
                h_flex()
                    .gap(px(18.))
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(
                                self.sidebar
                                    .read(cx)
                                    .saved_chat(result.conversation_id)
                                    .and_then(|s| s.workspace_root.as_ref())
                                    .and_then(|p| p.file_name())
                                    .map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
                            ),
                    )
                    .child(status)
                    .when(n > 1, |v| {
                        v.child(Self::match_button(false, cx))
                            .child(Self::match_button(true, cx))
                    }),
            )
            .child(
                div().min_h_0().flex_1().overflow_y_scrollbar().child(
                    v_flex()
                        .gap(px(18.))
                        .px(px(14.))
                        .child(
                            h_flex()
                                .items_center()
                                .gap(px(10.))
                                .child(
                                    crate::components::provider_icon(
                                        self.sidebar
                                            .read(cx)
                                            .saved_chat(result.conversation_id)
                                            .map(|r| &r.provider),
                                    )
                                    .size(px(20.)),
                                )
                                .child(
                                    div()
                                        .text_size(px(24.))
                                        .font_semibold()
                                        .child(result.title.clone()),
                                ),
                        )
                        .child(
                            visual::dialogue("search-match", false, cx)
                                .text_size(visual::body_size(cx))
                                .line_height(visual::body_leading(cx))
                                .child(highlighted_text(
                                    result.snippet.clone(),
                                    result.snippet_highlights.clone(),
                                    cx,
                                )),
                        ),
                ),
            )
            .child(
                visual::decision(cx)
                    .p(px(24.))
                    .gap(px(18.))
                    .child(if result.message_id.is_some() {
                        "Resume at this message"
                    } else {
                        "Open conversation"
                    })
                    .child(
                        h_flex().justify_end().child(
                            tabbable_button(
                                Button::new("finder-resume")
                                    .debug_selector(|| "finder-resume".into())
                                    .primary()
                                    .label("Resume conversation")
                                    .h(px(46.))
                                    .on_click(cx.listener(move |m, _, w, cx| {
                                        m.select_finder_result(result.clone(), w, cx);
                                    })),
                                true,
                            )
                            .raised(true),
                        ),
                    ),
            )
            .into_any_element()
    }
}

#[test]
fn title_and_message_positions_are_not_interchangeable() {
    let result = ConversationSearchResult {
        conversation_id: ConversationId(1),
        message_sequence: None,
        message_id: None,
        title: "Title".into(),
        title_highlights: vec![],
        snippet: String::new(),
        snippet_highlights: vec![],
        updated_at: magenta_core::Timestamp(1),
    };
    let mut m = Matches::default();
    assert_eq!(m.target(result.clone()).message_id, None);
    m.rows.insert(
        result.conversation_id,
        [3, 900]
            .map(|i| ConversationMatch {
                message_id: magenta_core::MessageId(i),
                message_sequence: magenta_core::MessageSequence(i.cast_signed() + 17),
                snippet: i.to_string(),
                snippet_highlights: vec![],
            })
            .into(),
    );
    m.index = 1;
    let target = m.target(result);
    assert_eq!(target.message_id, Some(magenta_core::MessageId(900)));
    assert_eq!(
        target.message_sequence,
        Some(magenta_core::MessageSequence(917))
    );
}
