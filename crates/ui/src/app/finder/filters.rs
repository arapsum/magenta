use super::*;
use chrono::{Days, Local, NaiveDate};
use gpui_kit::assets::IconName as Glyph;
use magenta_core::{HistoryFilter, MessageRole, Timestamp};

const DATE_HINT: &str = "Use since:YYYY-MM-DD or before:YYYY-MM-DD with a valid local date.";

fn midnight(day: NaiveDate) -> Result<Timestamp, &'static str> {
    day.and_hms_opt(0, 0, 0)
        .and_then(|local| local.and_local_timezone(Local).earliest())
        .map(|time| Timestamp(time.timestamp_millis()))
        .ok_or(DATE_HINT)
}

pub(super) fn parse(input: &str) -> Result<(String, HistoryFilter), &'static str> {
    let mut filter = HistoryFilter::default();
    let mut words = Vec::new();
    for token in input.split_whitespace() {
        match token {
            "from:me" | "from:assistant" => {
                if filter.role.is_some() {
                    return Err("Choose one author, either from:me or from:assistant.");
                }
                filter.role = Some(if token == "from:me" {
                    MessageRole::User
                } else {
                    MessageRole::Assistant
                });
            }
            "has:code" => filter.has_code = true,
            "has:image" => filter.has_image = true,
            "is:archived" => filter.archived = true,
            _ if token.starts_with("since:") || token.starts_with("before:") => {
                let (key, value) = token.split_once(':').ok_or(DATE_HINT)?;
                let day = match (key, value) {
                    ("since", "week") => Local::now()
                        .date_naive()
                        .checked_sub_days(Days::new(6))
                        .ok_or(DATE_HINT)?,
                    _ => NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| DATE_HINT)?,
                };
                let bound = if key == "since" {
                    &mut filter.since
                } else {
                    &mut filter.before
                };
                if bound.replace(midnight(day)?).is_some() {
                    return Err("Use only one start date and one end date.");
                }
            }
            _ => words.push(token),
        }
    }
    if matches!((filter.since, filter.before), (Some(start), Some(end)) if start >= end) {
        return Err("The date after since: must be earlier than the date after before:.");
    }
    let phrase = if filter == HistoryFilter::default() {
        input.to_owned()
    } else {
        words.join(" ")
    };
    Ok((phrase, filter))
}

fn toggle(input: &str, token: &str) -> String {
    let mut active = false;
    let mut words = Vec::new();
    for word in input.split_whitespace() {
        if word == token {
            active = true;
        } else if !(token.starts_with("from:") && matches!(word, "from:me" | "from:assistant")
            || token == "since:week" && word.starts_with("since:"))
        {
            words.push(word);
        }
    }
    if !active {
        words.push(token);
    }
    let mut value = words.join(" ");
    if !value.is_empty() {
        value.push(' ');
    }
    value
}

impl MainView {
    pub(super) fn set_history_query(
        &mut self,
        query: String,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.finder_input.update(cx, |input, cx| {
            input.set_value(query, window, cx);
            input.focus_handle(cx).focus(window, cx);
        });
        self.finder_selected = 0;
        self.schedule_finder_search(window, cx);
    }

    pub(super) fn history_filters(
        &self,
        width: gpui_kit::Pixels,
        cx: &Context<'_, Self>,
    ) -> gpui_kit::Div {
        let query = self.finder_input.read(cx).value();
        let controls = [
            (
                "filter-me",
                "Me",
                Glyph::User,
                "from:me",
                "Your messages · from:me",
            ),
            (
                "filter-assistant",
                "Assistant",
                Glyph::Bot,
                "from:assistant",
                "Replies · from:assistant",
            ),
            (
                "filter-code",
                "Code",
                Glyph::Code,
                "has:code",
                "Fenced code blocks · has:code",
            ),
            (
                "filter-image",
                "Images",
                Glyph::Image,
                "has:image",
                "Attached images · has:image",
            ),
            (
                "filter-week",
                "7 days",
                Glyph::CalendarDays,
                "since:week",
                "Last 7 days · Or type since:YYYY-MM-DD before:YYYY-MM-DD",
            ),
            (
                "filter-archive",
                "Archived",
                Glyph::Archive,
                "is:archived",
                "Only archived chats · is:archived",
            ),
        ];
        h_flex()
            .flex_none()
            .w_full()
            .items_center()
            .px(px(11.))
            .py(px(7.))
            .gap(px(4.))
            .border_b_1()
            .border_color(cx.theme().border)
            .children(controls.into_iter().map(|(id, label, icon, token, tip)| {
                let active = query.split_whitespace().any(|word| word == token);
                let labeled = width >= px(534.) || (width >= px(334.) && token == "is:archived");
                let value = toggle(&query, token);
                Button::new(id)
                    .debug_selector(move || id.into())
                    .accessibility_label(tip)
                    .tooltip(tip)
                    .ghost()
                    .small()
                    .selected(active)
                    .h(px(26.))
                    .rounded(px(6.))
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .border_1()
                    .border_color(cx.theme().border)
                    .when(active, |this| {
                        this.bg(cx.theme().magenta.opacity(0.09))
                            .border_color(cx.theme().magenta.opacity(0.4))
                            .text_color(cx.theme().foreground)
                    })
                    .when(!labeled, |this| this.p_0().w(px(32.)))
                    .when(labeled, |this| this.px(px(8.)))
                    .child(
                        h_flex()
                            .items_center()
                            .gap(px(5.))
                            .child(
                                Icon::new(icon)
                                    .size(px(13.))
                                    .when(active, |this| this.text_color(cx.theme().magenta)),
                            )
                            .when(labeled, |this| this.child(label)),
                    )
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.set_history_query(value.clone(), window, cx);
                    }))
            }))
    }
}
