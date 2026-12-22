//! Bulk close only the inactive conversations the user reviewed.
use super::*;
use gpui_kit::component::Disableable as _;

impl MainView {
    pub(super) fn idle_query(query: &str) -> bool {
        query
            .split_whitespace()
            .any(|term| term.eq_ignore_ascii_case("is:idle"))
    }

    fn close_idle_matches(
        &mut self,
        keys: &[u64],
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if !self.finder_open.is_open()
            || self.finder_scope != FinderScope::Tabs
            || keys.is_empty()
            || !self.can_edit_history()
            || self.close_requested.is_requested()
        {
            return;
        }
        // Don't act on stale rows. A background reply, review, new draft
        // or filter change can alter the exact set between render and click.
        let query = self.finder_input.read(cx).value();
        if !Self::idle_query(&query)
            || self
                .tab_results(&query, cx)
                .iter()
                .map(|row| row.key)
                .ne(keys.iter().copied())
        {
            cx.notify();
            return;
        }
        self.close_finder(window, cx);
        for &key in keys {
            self.close_tab(key, true, window, cx);
        }
    }

    pub(super) fn idle_footer(&self, keys: Vec<u64>, cx: &Context<'_, Self>) -> AnyElement {
        let count = keys.len();
        h_flex()
            .w_full()
            .flex_none()
            .gap(px(10.))
            .items_center()
            .p(px(10.))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .text_size(px(11.))
                    .text_color(cx.theme().muted_foreground)
                    .child(
                        "Keeps drafts, projects, pins, both panes and unfinished or unread chats.",
                    ),
            )
            .child(
                Button::new("close-idle-tabs")
                    .debug_selector(|| "close-idle-tabs".into())
                    .small()
                    .outline()
                    .flex_none()
                    .label(if count == 1 {
                        "Close 1 tab".to_owned()
                    } else {
                        format!("Close {count} tabs")
                    })
                    .disabled(count == 0 || !self.can_edit_history())
                    .tooltip("Close only the listed tabs. Saved chats stay in history.")
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.close_idle_matches(&keys, window, cx);
                    })),
            )
            .into_any_element()
    }
}
