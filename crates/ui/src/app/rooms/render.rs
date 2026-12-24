use super::*;

pub(super) fn button(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    primary: bool,
    cx: &Context<'_, RoomWindow>,
    action: impl Fn(&mut RoomWindow, &mut Window, &mut Context<'_, RoomWindow>) + 'static,
) -> AnyElement {
    let id = id.into();
    let debug = id.to_string();
    let button = Button::new(id.clone())
        .accessibility_id(id)
        .debug_selector(move || debug)
        .small()
        .label(label)
        .when(primary, Button::primary)
        .when(!primary, Button::outline)
        .on_click(cx.listener(move |room, _, window, cx| {
            if room.job.is_none() {
                action(room, window, cx);
            }
        }));
    crate::components::tabbable_button(button, true).into_any_element()
}

pub(super) fn heading(label: impl Into<SharedString>) -> AnyElement {
    div()
        .font_semibold()
        .text_size(px(17.))
        .child(label.into())
        .into_any_element()
}

pub(super) fn hint(label: impl Into<SharedString>, cx: &App) -> AnyElement {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(cx.theme().muted_foreground)
        .child(label.into())
        .into_any_element()
}

pub(super) fn section(cx: &App) -> gpui_kit::Div {
    v_flex()
        .w_full()
        .min_w_0()
        .gap(px(12.))
        .pt(px(16.))
        .border_t_1()
        .border_color(cx.theme().border)
}

pub(super) const fn role_label(role: RoomRole) -> &'static str {
    match role {
        RoomRole::Owner => "Owner",
        RoomRole::Viewer => "Viewer",
        RoomRole::Reviewer => "Reviewer",
        RoomRole::Contributor => "Contributor",
    }
}

impl Render for RoomWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let label = self.live.as_ref().map_or_else(
            || "Project room".to_owned(),
            |live| format!("Project room   /   {}", live.snapshot.project),
        );
        let title = h_flex()
            .items_center()
            .gap(px(8.))
            .pl(px(12.))
            .min_w_0()
            .child(
                Icon::new(Glyph::Layers)
                    .size(px(15.))
                    .text_color(cx.theme().magenta),
            )
            .child(div().truncate().font_medium().child(label));
        let content = self.live.as_ref().map_or_else(
            || self.lobby(cx),
            |live| live.workspace(window.viewport_size().width >= px(940.), cx),
        );
        let status = if self.job.is_some() {
            Some(("Working…".into(), cx.theme().muted_foreground))
        } else if let Some(error) = &self.error {
            Some((error.clone(), cx.theme().danger))
        } else {
            self.notice.clone().map(|text| (text, cx.theme().success))
        };
        v_flex()
            .id("project-room")
            .debug_selector(|| "project-room".into())
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_size(px(13.))
            .line_height(px(19.))
            .child(titlebar::render_minimize_close(title, |window, _| {
                window.remove_window();
            }))
            .child(content)
            .when_some(status, |column, (text, color)| {
                column.child(
                    div()
                        .id("room-status")
                        .role(Role::Status)
                        .debug_selector(|| "room-status".into())
                        .flex_none()
                        .w_full()
                        .px(px(18.))
                        .py(px(9.))
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .text_color(color)
                        .child(text),
                )
            })
    }
}

impl Live {
    fn workspace(&self, wide: bool, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let content = self.compose.as_ref().map_or_else(
            || match self.page {
                Page::Tasks => self.tasks(cx),
                Page::Messages => self.messages(cx),
                Page::Review => self.review_page(cx),
                Page::People => self.people(cx),
            },
            |compose| self.editor(compose, cx),
        );
        let panes = if wide {
            h_flex().items_stretch()
        } else {
            v_flex()
        };
        h_flex()
            .items_stretch()
            .w_full()
            .flex_1()
            .min_h_0()
            .border_t_1()
            .border_color(cx.theme().border)
            .child(self.sidebar(cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(
                        h_flex()
                            .w_full()
                            .gap(px(8.))
                            .p(px(14.))
                            .flex_wrap()
                            .child(button(
                                "room-tasks",
                                "Tasks",
                                self.page == Page::Tasks,
                                cx,
                                |room, _, cx| room.navigate(None, Page::Tasks, cx),
                            ))
                            .child(button(
                                "room-messages",
                                "Messages",
                                self.page == Page::Messages,
                                cx,
                                |room, _, cx| room.navigate(None, Page::Messages, cx),
                            ))
                            .child(button(
                                "room-review",
                                "Review",
                                self.page == Page::Review,
                                cx,
                                |room, _, cx| room.navigate(None, Page::Review, cx),
                            ))
                            .child(div().flex_1())
                            .when(
                                self.snapshot.member.role.may_contribute()
                                    && self.compose.is_none(),
                                |row| {
                                    row.child(button(
                                        "room-local",
                                        "Share task",
                                        false,
                                        cx,
                                        |room, _, cx| room.choose_local(cx),
                                    ))
                                },
                            ),
                    )
                    .child(
                        panes
                            .flex_1()
                            .w_full()
                            .min_h_0()
                            .min_w_0()
                            .child(
                                div()
                                    .id("room-content")
                                    .flex_1()
                                    .min_h_0()
                                    .min_w_0()
                                    .overflow_y_scroll()
                                    .child(
                                        v_flex().w_full().px(px(20.)).pb(px(20.)).child(content),
                                    ),
                            )
                            .when_some(self.follow_pane(cx), gpui_kit::ParentElement::child),
                    ),
            )
            .into_any_element()
    }

    fn sidebar(&self, cx: &Context<'_, RoomWindow>) -> AnyElement {
        let mine = &self.snapshot.member;
        let connection = if self.host.is_some() {
            "Hosting"
        } else {
            "Connected"
        };
        let label = format!("{}  ·  {}", mine.name, role_label(mine.role));
        v_flex()
            .flex_none()
            .h_full()
            .w(px(210.))
            .p(px(12.))
            .gap(px(10.))
            .border_r_1()
            .border_color(cx.theme().border)
            .bg(cx.theme().popover)
            .child(div().truncate().font_medium().child(label))
            .child(hint(
                format!("{connection} · {}", self.client.credentials().endpoint),
                cx,
            ))
            .child(button(
                "room-people",
                format!("People  ·  {}", self.snapshot.members.len()),
                self.page == Page::People,
                cx,
                |room, _, cx| room.navigate(None, Page::People, cx),
            ))
            .when(self.activity.share, |v| {
                v.child(
                    div()
                        .text_color(cx.theme().magenta)
                        .text_size(px(12.))
                        .child("Sharing activity"),
                )
            })
            .child(self.task_list(cx))
            .child(button(
                "room-leave",
                if self.host.is_some() {
                    "Stop hosting"
                } else {
                    "Disconnect"
                },
                false,
                cx,
                |room, _, cx| room.disconnect(cx),
            ))
            .into_any_element()
    }
}
impl RoomWindow {
    pub(super) fn navigate(
        &mut self,
        task_id: Option<String>,
        page: Page,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(live) = &mut self.live {
            if live.compose.is_some() {
                self.error = Some("Send or cancel your message before switching views.".into());
                cx.notify();
                return;
            }
            live.select(task_id.or_else(|| live.selected.clone()), page);
            self.error = None;
            self.notice = None;
            cx.notify();
        }
    }
}
