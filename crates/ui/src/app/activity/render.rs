use super::*;

pub(super) fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .label(label)
        .small()
        .debug_selector(move || id.into())
        .accessibility_id(id)
}

pub(super) fn hint(label: impl Into<SharedString>, cx: &App) -> gpui_kit::Div {
    div()
        .text_size(px(12.))
        .line_height(px(18.))
        .text_color(cx.theme().muted_foreground)
        .child(label.into())
}

impl Render for ActivityPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let theme = cx.theme();
        let compact = window.viewport_size().width < px(560.);
        div()
            .id("activity-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(12.))
            .occlude()
            .bg(theme.background.opacity(0.72))
            .child(
                v_flex()
                    .id("activity-panel")
                    .debug_selector(|| "activity-panel".into())
                    .track_focus(&self.focus)
                    .key_context("HistoryActivity")
                    .focus_trap("history-activity-focus", &self.focus)
                    .role(Role::Dialog)
                    .aria_label("Activity history")
                    .on_action(cx.listener(
                        |panel, action: &PanelAction, window, cx| match action {
                            PanelAction::Back => panel.back(window, cx),
                            PanelAction::OpenFirst => panel.open_first(window, cx),
                        },
                    ))
                    .w_full()
                    .h_full()
                    .max_w(px(716.))
                    .max_h(px(632.))
                    .bg(theme.popover)
                    .rounded(px(14.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme.border)
                    .shadow(crate::components::visual::floating_shadow(cx))
                    .child(self.header(compact, cx))
                    .when_some(self.error.as_ref(), |panel, error| {
                        panel.child(
                            div()
                                .id("activity-error")
                                .role(Role::Alert)
                                .flex_none()
                                .px(px(18.))
                                .py(px(8.))
                                .text_color(theme.danger)
                                .child(error.clone()),
                        )
                    })
                    .child(if let Some(preview) = &self.preview {
                        self.preview_view(preview, cx)
                    } else {
                        match self.scope {
                            Scope::Insights => self.insights(compact, cx),
                            Scope::Tools => self.tool_history(cx),
                            Scope::Chats => self.show_chats(cx),
                            Scope::Session => self.show_session(cx),
                        }
                    }),
            )
    }
}

impl ActivityPanel {
    fn header(&self, compact: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .flex_none()
            .items_center()
            .justify_between()
            .px(px(14.))
            .py(px(10.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                h_flex().min_w_0().gap(px(4.)).items_center().children(
                    [
                        (
                            Scope::Insights,
                            "activity-insights",
                            "Insights",
                            Glyph::ChartColumn,
                        ),
                        (Scope::Tools, "activity-tools", "Tools", Glyph::Wrench),
                        (
                            Scope::Chats,
                            "activity-chats",
                            "Chats",
                            Glyph::MessageSquareQuote,
                        ),
                        (
                            Scope::Session,
                            "activity-session",
                            "Session",
                            Glyph::FileText,
                        ),
                    ]
                    .into_iter()
                    .map(|(scope, id, label, icon)| {
                        let selected = scope == self.scope;
                        tabbable_button(
                            button(id, label)
                                .ghost()
                                .icon(Icon::new(icon))
                                .selected(selected)
                                .when(selected, |b| {
                                    b.bg(theme.magenta.opacity(0.13)).text_color(theme.magenta)
                                })
                                .when(compact && !selected, |_| {
                                    Button::new(id)
                                        .ghost()
                                        .small()
                                        .icon(Icon::new(icon))
                                        .accessibility_label(label)
                                        .tooltip(label)
                                        .debug_selector(move || id.into())
                                })
                                .on_click(cx.listener(move |panel, _, window, cx| {
                                    if !selected || panel.preview.is_some() || panel.error.is_some()
                                    {
                                        panel.switch(scope, window, cx);
                                    }
                                })),
                            true,
                        )
                    }),
                ),
            )
            .child(tabbable_button(
                Button::new("activity-close")
                    .small()
                    .ghost()
                    .debug_selector(|| "activity-close".into())
                    .accessibility_label("Close activity history")
                    .tooltip("Close activity history")
                    .icon(IconName::Close)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(Event::Close))),
                true,
            ))
    }

    pub(super) fn search_input(&self, placeholder: &'static str) -> gpui_kit::Div {
        div().flex_1().min_w_0().child(
            Input::new(&self.search)
                .w_full()
                .cleanable(true)
                .prefix(IconName::Search)
                .accessibility_id("activity-search")
                .aria_label(placeholder),
        )
    }
}
