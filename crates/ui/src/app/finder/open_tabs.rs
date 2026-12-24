//! Window-local search. Keep draft contents out of history queries and results.
use super::*;
use crate::app::runs::RunIndicator;

pub(super) struct TabResult {
    pub(super) key: u64,
    title: String,
    subtitle: String,
    current: bool,
}

impl MainView {
    pub(super) fn tab_results(&self, query: &str, cx: &gpui_kit::App) -> Vec<TabResult> {
        let query = query.to_lowercase();
        let (filters, words): (Vec<_>, Vec<_>) = query
            .split_whitespace()
            .partition(|word| word.starts_with("is:"));
        self.open_tabs()
            .enumerate()
            .filter_map(|(index, tab)| {
                let key = tab.key();
                let current = key == self.tab.key();
                let composer = tab.composer.read(cx);
                let draft = composer.has_draft(cx);
                let activity = tab.id.and_then(|id| self.response_runs.indicator(id));
                let unread = tab.id.is_some_and(|id| self.response_runs.is_unread(id));
                let other = self.other_pane_key() == Some(key);
                if !filters.iter().all(|filter| match *filter {
                    "is:draft" => draft,
                    "is:idle" => self.idle_tab(tab, cx),
                    "is:pinned" => tab.pinned,
                    "is:active" => current,
                    "is:unread" => unread,
                    "is:running" => activity == Some(RunIndicator::Running),
                    "is:review" => matches!(
                        activity,
                        Some(RunIndicator::AwaitingApproval | RunIndicator::AwaitingReply)
                    ),
                    "is:failed" => matches!(
                        activity,
                        Some(RunIndicator::FailedReply | RunIndicator::Unsaved)
                    ),
                    _ => false,
                }) {
                    return None;
                }
                let title = self.tab_title(tab, cx);
                let mut info = vec![format!("Tab {}", index + 1)];
                if other {
                    info.push("Other pane".into());
                }
                if tab.pinned {
                    info.push("Pinned".into());
                }
                if draft {
                    info.push("Draft".into());
                }
                if let Some(status) = activity {
                    info.push(status.label().into());
                }
                if let Some(root) = composer.workspace_root() {
                    let name = self.project_for_history(root, cx).name;
                    if name != title {
                        info.push(name);
                    }
                }
                if let Some(selection) = composer.selected_generation() {
                    info.push(selection.model.0);
                }
                let subtitle = info.join(" · ");
                if !words.is_empty() {
                    let metadata = format!("{title} {subtitle}").to_lowercase();
                    let mut text = None;
                    if !words.iter().all(|word| {
                        metadata.contains(word)
                            || (draft
                                && text
                                    .get_or_insert_with(|| composer.prompt_text(cx).to_lowercase())
                                    .contains(word))
                    }) {
                        return None;
                    }
                }
                Some(TabResult {
                    key,
                    title,
                    subtitle,
                    current,
                })
            })
            .collect()
    }

    pub(super) fn select_finder_tab(
        &mut self,
        key: u64,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.finder_open.is_open()
            || self.finder_scope != FinderScope::Tabs
            || !self.open_tabs().any(|tab| tab.key() == key)
        {
            return;
        }
        self.close_finder(window, cx);
        if key == self.tab.key() {
            self.focus_conversation_input(window, cx);
        } else {
            self.start_navigation(history::Navigation::SelectTab(key), window, cx);
        }
    }

    pub(super) fn open_selected_beside(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.finder_open.is_open() || self.finder_scope != FinderScope::Tabs {
            return;
        }
        let query = self.finder_input.read(cx).value().trim().to_owned();
        if let Some(tab) = self.tab_results(&query, cx).get(self.finder_selected) {
            self.open_beside(tab.key, window, cx);
        }
    }

    fn open_beside(&mut self, key: u64, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.finder_open.is_open()
            || self.finder_scope != FinderScope::Tabs
            || key == self.tab.key()
            || !self.open_tabs().any(|tab| tab.key() == key)
        {
            return;
        }
        self.close_finder(window, cx);
        self.start_navigation(history::Navigation::Split(Some(key)), window, cx);
    }

    fn tab_row(&self, index: usize, row: TabResult, cx: &Context<'_, Self>) -> AnyElement {
        let current = row.current;
        let selected = self.finder_selected == index;
        let key = row.key;
        let select = Button::new(("finder-open-tab", key))
            .debug_selector(move || format!("finder-open-tab-{index}"))
            .ghost()
            .small()
            .selected(selected)
            .role(Role::ListBoxOption)
            .accessibility_label(format!(
                "{}, {}{}",
                row.title,
                row.subtitle,
                if row.current { ", current" } else { "" }
            ))
            .flex_1()
            .min_w_0()
            .h(px(51.))
            .px(px(10.))
            .rounded(px(8.))
            .when(selected, |item| {
                item.bg(cx.theme().accent)
                    .text_color(cx.theme().accent_foreground)
            })
            .child(
                h_flex()
                    .w_full()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .truncate()
                                    .font_medium()
                                    .text_size(px(13.))
                                    .child(row.title),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(11.))
                                    .text_color(cx.theme().muted_foreground)
                                    .child(row.subtitle),
                            ),
                    )
                    .when(row.current, |item| {
                        item.child(
                            div()
                                .flex_none()
                                .text_size(px(11.))
                                .text_color(cx.theme().muted_foreground)
                                .child("Current"),
                        )
                    }),
            )
            .on_click(cx.listener(move |main, _, window, cx| {
                main.select_finder_tab(key, window, cx);
            }));
        h_flex()
            .w_full()
            .min_w_0()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .child(select)
            .when(!current, |item| {
                item.child(
                    Button::new(("finder-open-beside", key))
                        .debug_selector(move || format!("finder-open-beside-{index}"))
                        .ghost()
                        .small()
                        .compact()
                        .flex_none()
                        .icon(Icon::new(gpui_kit::assets::IconName::Columns2))
                        .accessibility_label("Open beside current chat")
                        .tooltip("Open beside current chat (Alt+Enter)")
                        .on_click(cx.listener(move |main, _, window, cx| {
                            main.open_beside(key, window, cx);
                        })),
                )
            })
            .into_any_element()
    }

    pub(super) fn tab_rows(
        &self,
        rows: Vec<TabResult>,
        query: &str,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let cleanup = Self::idle_query(query);
        let keys: Vec<_> = rows.iter().map(|row| row.key).collect();
        let list = self
            .finder_list()
            .when(rows.is_empty(), |list| {
                list.child(crate::components::visual::empty_state(
                    gpui_kit::assets::IconName::AppWindow,
                    if cleanup {
                        "No matching idle tabs"
                    } else {
                        "No matching tabs"
                    },
                    "Try a different title, project or draft.",
                    cx,
                ))
            })
            .children(
                rows.into_iter()
                    .enumerate()
                    .map(|(index, row)| self.tab_row(index, row, cx)),
            );
        v_flex()
            .flex_1()
            .min_h_0()
            .child(list)
            .when(cleanup, |panel| panel.child(self.idle_footer(keys, cx)))
            .when(!cleanup, |panel| {
                panel.child(
                    div()
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(cx.theme().muted_foreground)
                        .p(px(10.))
                        .child("Filter by status with is:draft, is:idle or is:unread"),
                )
            })
            .into_any_element()
    }
}
