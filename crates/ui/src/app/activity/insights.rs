use super::{
    render::{button, hint},
    *,
};
use chrono::{DateTime, Days, Local, NaiveDate};
use magenta_core::{MessageStatus, Timestamp, activity::ReplyActivity};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Default)]
struct Counts {
    replies: u32,
    failed: u32,
    reported: u32,
    input: u128,
    output: u128,
}

fn grouped(value: u128) -> String {
    let mut digits = value.to_string();
    let mut end = digits.len();
    while end > 3 {
        end -= 3;
        digits.insert(end, ',');
    }
    digits
}

impl Counts {
    fn record(&mut self, event: &ReplyActivity) {
        self.replies += 1;
        self.failed += u32::from(event.status == MessageStatus::Failed);
        if let Some(usage) = event.usage {
            self.reported += 1;
            self.input += u128::from(usage.input_tokens);
            self.output += u128::from(usage.output_tokens);
        }
    }
    fn tokens(&self, count: u128) -> String {
        if self.reported == 0 {
            "—".to_owned()
        } else {
            grouped(count)
        }
    }
}

pub(super) struct Report {
    partial: bool,
    total: Counts,
    dates: Vec<(NaiveDate, Counts)>,
    models: Vec<(String, Counts)>,
    projects: Vec<(Option<PathBuf>, Counts)>,
}

fn ranked<T: Ord>(groups: BTreeMap<T, Counts>) -> Vec<(T, Counts)> {
    let mut rows = groups.into_iter().collect::<Vec<_>>();
    rows.sort_by_key(|(_, stats)| std::cmp::Reverse(stats.replies));
    rows
}

impl Report {
    fn from_page(page: ActivityPage<ReplyActivity>, first: NaiveDate, days: u32) -> Self {
        let mut total = Counts::default();
        let mut dates: BTreeMap<_, _> = (0..days)
            .filter_map(|offset| first.checked_add_days(Days::new(u64::from(offset))))
            .map(|day| (day, Counts::default()))
            .collect();
        let mut models = BTreeMap::new();
        let mut projects = BTreeMap::new();
        for event in page.entries {
            let Some(date) = DateTime::from_timestamp_millis(event.created_at.0)
                .map(|d| d.with_timezone(&Local).date_naive())
            else {
                continue;
            };
            let Some(day) = dates.get_mut(&date) else {
                continue;
            };
            total.record(&event);
            day.record(&event);
            models
                .entry(format!("{} · {}", event.provider.0, event.model.0))
                .or_insert_with(Counts::default)
                .record(&event);
            projects
                .entry(event.workspace_root.clone())
                .or_insert_with(Counts::default)
                .record(&event);
        }
        Self {
            partial: page.has_more,
            total,
            dates: dates.into_iter().collect(),
            models: ranked(models),
            projects: ranked(projects),
        }
    }

    fn chart(&self, cx: &App) -> impl IntoElement {
        let max = self
            .dates
            .iter()
            .map(|(_, counts)| counts.replies)
            .max()
            .unwrap_or(0)
            .max(1);
        let theme = cx.theme();
        let dense = self.dates.len() > 7;
        h_flex()
            .flex_none()
            .w_full()
            .gap(px(if dense { 3. } else { 8. }))
            .items_end()
            .pt(px(10.))
            .children(
                self.dates
                    .iter()
                    .enumerate()
                    .map(|(index, (date, counts))| {
                        let value = counts.replies;
                        let height = u16::try_from(value * 80 / max).unwrap_or(80);
                        let label = format!(
                            "{} · {value} replies · {} failed",
                            date.format("%a, %b %-d"),
                            counts.failed
                        );
                        v_flex()
                            .id(("activity-day", index))
                            .flex_1()
                            .min_w_0()
                            .items_center()
                            .justify_end()
                            .gap(px(4.))
                            .aria_label(label.clone())
                            .tooltip(move |window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(label.clone())
                                    .build(window, cx)
                            })
                            .when(!dense, |bar| bar.child(hint(value.to_string(), cx)))
                            .child(
                                div()
                                    .h(px(f32::from(height).max(if value > 0 { 3. } else { 1. })))
                                    .w_full()
                                    .max_w(px(54.))
                                    .rounded(px(3.))
                                    .bg(if value == 0 {
                                        theme.border
                                    } else {
                                        theme.magenta.opacity(0.78)
                                    }),
                            )
                            .when(!dense, |bar| {
                                bar.child(hint(date.format("%a").to_string(), cx))
                            })
                    }),
            )
    }

    fn date_range(&self) -> String {
        self.dates
            .first()
            .zip(self.dates.last())
            .map(|((from, _), (to, _))| {
                format!("{} – {}", from.format("%b %-d"), to.format("%b %-d"))
            })
            .unwrap_or_default()
    }

    fn overview(&self, compact: bool, cx: &App) -> gpui_kit::Div {
        let total = &self.total;
        let metrics = [
            ("Replies", grouped(total.replies.into())),
            ("Failed", grouped(total.failed.into())),
            ("Input tokens", total.tokens(total.input)),
            ("Output tokens", total.tokens(total.output)),
        ];
        let summary = h_flex()
            .w_full()
            .flex_wrap()
            .gap(px(18.))
            .children(metrics.into_iter().map(|(key, value)| {
                v_flex()
                    .flex_1()
                    .min_w(px(if compact { 102. } else { 116. }))
                    .gap(px(3.))
                    .child(hint(key, cx))
                    .child(
                        div()
                            .id(key)
                            .text_size(px(21.))
                            .font_semibold()
                            .truncate()
                            .child(value.clone())
                            .tooltip(move |window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(value.clone())
                                    .build(window, cx)
                            }),
                    )
            }));
        let coverage = format!(
            "Usage reported for {} of {} replies. Counts cover the final request of each reply.",
            grouped(total.reported.into()),
            grouped(total.replies.into())
        );
        let chart = v_flex()
            .border_1()
            .border_color(cx.theme().border)
            .rounded(px(9.))
            .p(px(14.))
            .gap(px(8.))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(div().font_medium().child("Daily replies"))
                    .child(hint(self.date_range(), cx)),
            )
            .child(self.chart(cx));
        v_flex()
            .w_full()
            .gap(px(14.))
            .p(px(18.))
            .child(summary)
            .child(hint(coverage, cx))
            .when(self.partial, |body| {
                body.child(hint(
                    "Showing the latest 20,000 replies in this period.",
                    cx,
                ))
            })
            .child(chart)
    }

    fn view(&self, compact: bool, cx: &App) -> gpui_kit::Div {
        let theme = cx.theme();
        let mut body = self.overview(compact, cx);
        if self.total.replies == 0 {
            return body.child(hint(
                "No saved replies in this period. Try a longer range.",
                cx,
            ));
        }
        for (title, rows) in [
            (
                "By model",
                self.models
                    .iter()
                    .map(|(key, n)| (key.clone(), key.clone(), n))
                    .collect::<Vec<_>>(),
            ),
            (
                "By project",
                self.projects
                    .iter()
                    .map(|(root, n)| {
                        let name = root
                            .as_deref()
                            .and_then(std::path::Path::file_name)
                            .map(|s| s.to_string_lossy().into_owned());
                        let path = root
                            .as_ref()
                            .map_or_else(|| "No project".to_owned(), |s| s.display().to_string());
                        (name.unwrap_or_else(|| path.clone()), path, n)
                    })
                    .collect(),
            ),
        ] {
            body =
                body.child(
                    v_flex()
                        .w_full()
                        .gap(px(4.))
                        .child(
                            h_flex()
                                .gap(px(8.))
                                .pb(px(4.))
                                .items_center()
                                .child(div().flex_1().font_medium().child(title))
                                .child(hint("Replies", cx).w(px(60.)).text_right())
                                .child(hint("Tokens", cx).w(px(92.)).text_right()),
                        )
                        .children(rows.iter().take(20).enumerate().map(
                            |(i, (key, path, stats))| {
                                let tooltip = format!(
                                    "{path} · {} of {} with usage",
                                    stats.reported, stats.replies
                                );
                                h_flex()
                                    .id((title, i))
                                    .gap(px(8.))
                                    .py(px(5.))
                                    .border_t_1()
                                    .border_color(theme.border)
                                    .tooltip(move |window, cx| {
                                        gpui_kit::component::tooltip::Tooltip::new(tooltip.clone())
                                            .build(window, cx)
                                    })
                                    .child(div().flex_1().min_w_0().truncate().child(key.clone()))
                                    .child(
                                        div()
                                            .w(px(60.))
                                            .text_right()
                                            .child(grouped(stats.replies.into())),
                                    )
                                    .child(
                                        div()
                                            .w(px(92.))
                                            .text_right()
                                            .truncate()
                                            .child(stats.tokens(stats.input + stats.output)),
                                    )
                            },
                        ))
                        .when(rows.len() > 20, |panel| {
                            panel.child(hint(format!("Top 20 of {}", rows.len()), cx))
                        }),
                );
        }
        body
    }
}

impl ActivityPanel {
    pub(super) fn load_report(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.report = None;
        self.error = None;
        self.scroll.set_offset(gpui_kit::Point::default());
        let days = self.days;
        let history = self.history.clone();
        let today = Local::now().date_naive();
        let first = today
            .checked_sub_days(Days::new(u64::from(days.saturating_sub(1))))
            .unwrap_or(today);
        let since = Timestamp(
            first
                .and_hms_opt(0, 0, 0)
                .and_then(|time| time.and_local_timezone(Local).earliest())
                .map_or_else(
                    || {
                        first
                            .and_time(chrono::NaiveTime::MIN)
                            .and_utc()
                            .timestamp_millis()
                            - 86_400_000
                    },
                    |t| t.timestamp_millis(),
                ),
        );
        self.task = Some(cx.spawn_in(window, async move |panel, window| {
            let result = window
                .background_executor()
                .spawn(async move {
                    let page = history.reply_activity(since).await?;
                    Ok::<_, magenta_core::StorageError>(Report::from_page(page, first, days))
                })
                .await;
            _ = panel.update_in(window, |panel, _, cx| {
                panel.task = None;
                match result {
                    Ok(report) => panel.report = Some(report),
                    Err(_) => {
                        panel.error =
                            Some("Couldn’t read activity. Select a date range to retry.".into());
                    }
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    pub(super) fn insights(&self, compact: bool, cx: &Context<'_, Self>) -> AnyElement {
        v_flex()
            .min_h_0()
            .flex_1()
            .child(
                h_flex()
                    .px(px(18.))
                    .pt(px(12.))
                    .flex_none()
                    .items_center()
                    .gap(px(4.))
                    .child(div().flex_1().font_medium().child("Saved activity"))
                    .children(
                        [
                            (7, "activity-week", "7 days"),
                            (30, "activity-month", "30 days"),
                        ]
                        .into_iter()
                        .map(|(days, id, label)| {
                            tabbable_button(
                                button(id, label)
                                    .ghost()
                                    .selected(self.days == days)
                                    .on_click(cx.listener(move |panel, _, window, cx| {
                                        panel.days = days;
                                        panel.load_report(window, cx);
                                    })),
                                true,
                            )
                        }),
                    ),
            )
            .child(
                div()
                    .id("activity-report")
                    .debug_selector(|| "activity-report".into())
                    .min_h_0()
                    .flex_1()
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .vertical_scrollbar(&self.scroll)
                    .when(self.task.is_some(), |body| {
                        body.child(hint("Loading activity…", cx).p(px(18.)))
                    })
                    .when_some(self.report.as_ref(), |body, report| {
                        body.child(report.view(compact, cx))
                    }),
            )
            .child(
                hint(
                    "Includes archived chats. Excludes temporary chats and copies in branches.",
                    cx,
                )
                .border_t_1()
                .border_color(cx.theme().border)
                .px(px(18.))
                .py(px(10.))
                .flex_none(),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use magenta_core::{ModelId, ProviderId, TokenUsage};

    #[test]
    fn missing_usage_does_not_zero_the_report_or_cross_local_days() {
        let now = Local::now();
        let time = Timestamp(now.timestamp_millis());
        let sample = ReplyActivity {
            created_at: time,
            provider: ProviderId::new("provider"),
            model: ModelId::new("model"),
            workspace_root: None,
            status: MessageStatus::Failed,
            usage: None,
        };
        let mut second = sample.clone();
        second.status = MessageStatus::Complete;
        second.usage = Some(TokenUsage {
            input_tokens: 77,
            output_tokens: 0,
        });
        second.workspace_root = Some("/example".into());
        let mut earlier = sample.clone();
        earlier.created_at = Timestamp(0);
        let page = ActivityPage {
            entries: vec![sample, second, earlier],
            has_more: true,
        };
        let report = Report::from_page(page, now.date_naive(), 1);
        assert_eq!(report.total.replies, 2);
        assert_eq!(report.total.failed, 1);
        assert_eq!(report.total.reported, 1);
        assert_eq!(report.models[0].1.input, 77);
        assert_eq!(report.projects.len(), 2);
        assert_eq!(report.projects[0].1.tokens(0), "—");
        assert_eq!(report.projects[1].1.tokens(0), "0");
        assert_eq!(report.dates[0].1.replies, 2);
        assert!(report.partial);
        assert_eq!(grouped(123_456_789), "123,456,789");
        assert_eq!(grouped(999), "999");
    }
}
