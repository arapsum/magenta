use super::{
    render::{button, hint},
    *,
};
use chrono::{DateTime, Local};
use magenta_core::AssistantTraceStatus;

fn label(status: AssistantTraceStatus) -> &'static str {
    match status {
        AssistantTraceStatus::Streaming => "Streaming",
        AssistantTraceStatus::Requested => "Requested",
        AssistantTraceStatus::Running => "Running",
        AssistantTraceStatus::AwaitingApproval => "Awaiting approval",
        AssistantTraceStatus::Completed => "Completed",
        AssistantTraceStatus::Rejected => "Rejected",
        AssistantTraceStatus::Failed => "Failed",
        AssistantTraceStatus::Stopped => "Stopped",
    }
}

impl ActivityPanel {
    pub(super) fn load_tools(
        &mut self,
        debounce: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.error = None;
        self.tools = None;
        let history = self.history.clone();
        let filter = ToolFilter {
            query: self.search.read(cx).value().trim().to_owned(),
            problems_only: self.problems,
        };
        self.task = Some(cx.spawn_in(window, async move |panel, window| {
            if debounce && !cfg!(test) {
                window
                    .background_executor()
                    .timer(Duration::from_millis(150))
                    .await;
            }
            let result = history.tool_activity(filter).await;
            _ = panel.update_in(window, |panel, _, cx| {
                panel.task = None;
                match result {
                    Ok(tools) => panel.tools = Some(tools),
                    Err(_) => {
                        panel.error = Some(
                            "Couldn’t read saved tool activity. Reopen Tools to try again.".into(),
                        )
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn tool_history(&self, cx: &Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let tools = self.tools.as_ref();
        let caption = tools.map_or_else(
            || {
                if self.task.is_some() {
                    "Looking up tool activity…"
                } else {
                    "Tool activity unavailable"
                }
                .to_string()
            },
            |tools| {
                if tools.has_more {
                    format!(
                        "Latest {} matches · Narrow your search to see older results",
                        tools.entries.len()
                    )
                } else {
                    format!("{} events · Includes archived chats", tools.entries.len())
                }
            },
        );
        v_flex()
            .flex_1()
            .min_h_0()
            .child(
                h_flex()
                    .flex_none()
                    .px(px(14.))
                    .py(px(12.))
                    .items_center()
                    .gap(px(8.))
                    .child(self.search_input("Find a tool, status or chat"))
                    .child(tabbable_button(
                        button("activity-problems", "Issues")
                            .outline()
                            .selected(self.problems)
                            .tooltip("Only failed, rejected or stopped tools")
                            .on_click(cx.listener(|panel, _, window, cx| {
                                panel.problems = !panel.problems;
                                panel.scroll.set_offset(gpui_kit::Point::default());
                                panel.load_tools(false, window, cx);
                            })),
                        true,
                    )),
            )
            .child(div().px(px(18.)).pb(px(8.)).child(hint(caption, cx)))
            .child(
                v_flex()
                    .id("activity-tool-list")
                    .min_h_0()
                    .flex_1()
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .vertical_scrollbar(&self.scroll)
                    .px(px(12.))
                    .pb(px(12.))
                    .when_some(tools, |list, page| {
                        list.when(page.entries.is_empty(), |list| {
                            list.child(div().p(px(20.)).child("No tool events match this view."))
                        })
                        .children(page.entries.iter().enumerate().map(|(index, item)| {
                            let time = DateTime::from_timestamp_millis(item.time.0)
                                .map(|d| {
                                    d.with_timezone(&Local).format("%b %-d · %H:%M").to_string()
                                })
                                .unwrap_or_default();
                            let tool = if item.tool.is_empty() {
                                &item.title
                            } else {
                                &item.tool
                            };
                            let status = label(item.status);
                            let description =
                                format!("{tool} · {status} · {}", item.conversation_title);
                            let item_id = item.message_id;
                            let title = if item.title.is_empty() || item.title == *tool {
                                item.conversation_title.clone()
                            } else {
                                format!("{} · {}", item.conversation_title, item.title)
                            };
                            let color = match item.status {
                                AssistantTraceStatus::Failed | AssistantTraceStatus::Rejected => {
                                    theme.danger
                                }
                                AssistantTraceStatus::Completed => theme.success,
                                _ => theme.muted_foreground,
                            };
                            let row = Button::new(("activity-tool", index))
                                .ghost()
                                .w_full()
                                .h(px(62.))
                                .overflow_hidden()
                                .px(px(8.))
                                .debug_selector(move || format!("activity-tool-{index}"))
                                .accessibility_label(description)
                                .child(
                                    v_flex()
                                        .min_w_0()
                                        .flex_1()
                                        .gap(px(4.))
                                        .items_start()
                                        .child(
                                            h_flex()
                                                .w_full()
                                                .min_w_0()
                                                .gap(px(8.))
                                                .items_center()
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .truncate()
                                                        .font_medium()
                                                        .child(tool.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .flex_none()
                                                        .text_size(px(12.))
                                                        .text_color(color)
                                                        .child(status),
                                                )
                                                .child(hint(time, cx).flex_none()),
                                        )
                                        .child(hint(title, cx).w_full().truncate()),
                                )
                                .on_click(cx.listener(move |panel, _, _, cx| {
                                    if let Some(event) = panel
                                        .tools
                                        .as_ref()
                                        .and_then(|tools| tools.entries.get(index))
                                        && event.message_id == item_id
                                    {
                                        cx.emit(Event::Open(event.clone()));
                                    }
                                }));
                            tabbable_button(row, true)
                        }))
                    }),
            )
            .into_any_element()
    }
}
