use super::*;

impl SidebarView {
    pub(super) fn render_periods(
        &self,
        mut content: gpui_kit::Div,
        view: Entity<Self>,
        cx: &App,
    ) -> gpui_kit::Div {
        let mut remaining = self.recency_limit;
        let mut more = 0;
        let recent: Vec<_> = self
            .conversations
            .iter()
            .filter(|item| !item.pinned && !self.belongs_to_registered_project(item))
            .collect();
        if !self.projects.is_empty() && recent.iter().any(|c| c.workspace_root.is_none()) {
            content = content.child(
                div()
                    .px(px(9.))
                    .mt(px(8.))
                    .text_size(px(15.))
                    .font_semibold()
                    .child("No project"),
            );
        }
        for period in ConversationPeriod::ALL {
            let group = recent
                .iter()
                .copied()
                .filter(|item| item.period == period)
                .collect::<Vec<_>>();
            if group.is_empty() {
                continue;
            }
            let collapsed = self.collapsed_periods.contains(&period);
            // Keep pending work and inline editing reachable even in a folded group.
            let keep = |item: &ConversationSummary| {
                item.activity.is_some()
                    || self
                        .rename
                        .as_ref()
                        .is_some_and(|rename| rename.id == item.id)
            };
            let mut rows = Vec::new();
            for &item in &group {
                if keep(item) {
                    rows.push(item);
                } else if !collapsed {
                    if remaining > 0 {
                        remaining -= 1;
                        rows.push(item);
                    } else {
                        more += 1;
                    }
                }
            }
            if !rows.is_empty() || collapsed {
                content = content.child(Self::period_button(
                    period,
                    collapsed,
                    group.len() - rows.len(),
                    view.clone(),
                    cx,
                ));
                for item in rows {
                    content = content.child(self.conversation_row(item, false, view.clone(), cx));
                }
            }
        }
        content.when(more > 0, |this| {
            this.child(
                Button::new("show-more-conversations")
                    .ghost()
                    .w_full()
                    .h(px(30.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .text_color(cx.theme().muted_foreground)
                    .label(format!("Show more ({more})"))
                    .on_click(move |_, _, cx| view.update(cx, Self::show_more)),
            )
        })
    }

    fn period_button(
        period: ConversationPeriod,
        collapsed: bool,
        hidden: usize,
        view: Entity<Self>,
        cx: &App,
    ) -> Button {
        let title = period.label();
        let action = if collapsed { "Expand" } else { "Collapse" };
        Button::new(("history-section", period as usize))
            .debug_selector(move || format!("history-section-{period:?}"))
            .ghost()
            .w_full()
            .h(SECTION_LABEL_HEIGHT)
            .px(px(8.))
            .rounded(ROW_RADIUS)
            .accessibility_label(format!("{action} {title}"))
            .text_color(cx.theme().muted_foreground)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(visual::CONTROL_GAP)
                    .text_size(px(12.))
                    .font_semibold()
                    .child(title)
                    .when(collapsed && hidden > 0, |row| {
                        row.child(div().text_size(px(11.)).child(hidden.to_string()))
                    })
                    .child(div().flex_1())
                    .child(crate::components::motion::Disclosure { open: !collapsed }),
            )
            .on_click(move |_, _, cx| {
                view.update(cx, |sidebar, cx| {
                    if !sidebar.collapsed_periods.remove(&period) {
                        sidebar.collapsed_periods.insert(period);
                    }
                    cx.notify();
                });
            })
    }
}
