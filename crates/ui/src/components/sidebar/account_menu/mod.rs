use super::account_dropdown::AccountDropdown;
use super::*;
use crate::components::visual::FloatingSurface as _;
use crate::components::{provider_icon, visual};
use magenta_core::ProviderId;

impl SidebarView {
    pub(super) fn render_footer(&self, view: &Entity<Self>, cx: &App) -> AnyElement {
        let account = self.account.connected();
        let mut details = profile_details(account);
        if let AccountState::Failed { error, .. } = self.account {
            error.title.clone_into(&mut details.detail);
            error.message.clone_into(&mut details.tooltip);
        }
        let connected = account.is_some();
        let is_dark = cx.theme().is_dark();
        let menu_view = view.clone();
        let menu_details = details.clone();
        let ProfileDetails {
            name,
            detail,
            initial,
            tooltip,
            ..
        } = details;
        let trigger = Button::new("sidebar-account-menu-trigger")
            .ghost()
            .accessibility_id("sidebar-account-menu")
            .accessibility_label(format!("Account and settings, {name}, {detail}"))
            .tooltip(tooltip)
            .w_full()
            .h(px(54.))
            .items_center()
            .gap(px(8.))
            .p(px(8.))
            .rounded(visual::CONTROL_RADIUS)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(30.))
                    .flex_none()
                    .rounded_full()
                    .bg(cx.theme().accent)
                    .text_color(cx.theme().accent_foreground)
                    .border_1()
                    .border_color(cx.theme().magenta.opacity(0.25))
                    .text_size(px(12.))
                    .font_medium()
                    .child(initial),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(1.))
                    .child(
                        div()
                            .text_size(visual::LABEL_SIZE)
                            .line_height(px(18.))
                            .font_semibold()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(name),
                    )
                    .child(
                        div()
                            .text_size(visual::CAPTION_SIZE)
                            .line_height(px(16.))
                            .text_color(cx.theme().muted_foreground)
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(detail),
                    ),
            )
            .child(
                Icon::new(IconName::ChevronsUpDown)
                    .xsmall()
                    .text_color(cx.theme().muted_foreground),
            );

        v_flex()
            .w_full()
            .pt(px(6.))
            .border_t_1()
            .border_color(cx.theme().sidebar_border.opacity(0.78))
            .child(AccountDropdown::new(
                "sidebar-account-dropdown",
                trigger,
                move |popover, _window, cx| {
                    Self::render_account_menu(
                        &menu_view,
                        &menu_details,
                        connected,
                        is_dark,
                        &popover,
                        cx,
                    )
                },
            ))
            .into_any_element()
    }

    fn render_account_menu(
        view: &Entity<Self>,
        details: &ProfileDetails,
        connected: bool,
        is_dark: bool,
        popover: &Entity<PopoverState>,
        cx: &App,
    ) -> AnyElement {
        let mut surface = v_flex()
            .w(ACCOUNT_MENU_WIDTH)
            .popover_style(cx)
            .floating_menu(cx)
            .p(px(5.))
            .child(Self::account_menu_identity(details, cx))
            .child(Self::account_menu_separator(cx))
            .child(Self::account_menu_actions(view, popover, is_dark, cx));

        if connected && crate::settings::active_backend(cx) == magenta_core::ChatBackend::OpenAi {
            surface = surface
                .child(Self::account_menu_separator(cx))
                .child(Self::account_plan_button(view, popover, details, cx));
        }

        surface
            .child(Self::account_menu_separator(cx))
            .child(Self::account_session_button(view, popover, connected, cx))
            .map(|panel| crate::components::motion::menu("account-reveal", panel))
            .into_any_element()
    }

    fn account_menu_identity(details: &ProfileDetails, cx: &App) -> impl IntoElement {
        let detail = details.email.as_ref().unwrap_or(&details.detail).clone();

        h_flex()
            .w_full()
            .h(px(56.))
            .items_center()
            .gap(px(10.))
            .px(px(8.))
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(32.))
                    .flex_none()
                    .rounded(px(9.))
                    .bg(cx.theme().accent)
                    .border_1()
                    .border_color(cx.theme().primary.opacity(0.28))
                    .text_size(px(13.))
                    .font_medium()
                    .child(details.initial.clone()),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(visual::LABEL_SIZE)
                            .line_height(px(18.))
                            .font_semibold()
                            .child(details.name.clone()),
                    )
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(visual::CAPTION_SIZE)
                            .line_height(px(16.))
                            .text_color(cx.theme().muted_foreground)
                            .child(detail),
                    ),
            )
    }

    fn account_menu_actions(
        view: &Entity<Self>,
        popover: &Entity<PopoverState>,
        is_dark: bool,
        cx: &App,
    ) -> impl IntoElement {
        let settings_view = view.clone();
        let settings_popover = popover.clone();
        let settings = Self::account_menu_button(
            "account-settings",
            "Settings",
            IconName::Settings,
            None,
            false,
            cx,
        )
        .on_click(move |_, window, cx| {
            Self::emit_account_event(
                &settings_view,
                &settings_popover,
                SidebarEvent::OpenSettings,
                window,
                cx,
            );
        });

        let theme_view = view.clone();
        let theme_popover = popover.clone();
        let appearance = Self::account_menu_button(
            "account-appearance",
            "Appearance",
            if is_dark {
                IconName::Sun
            } else {
                IconName::Moon
            },
            Some(if is_dark { "Dark" } else { "Light" }.into()),
            false,
            cx,
        )
        .accessibility_label(if is_dark {
            "Appearance, Dark. Switch to Light"
        } else {
            "Appearance, Light. Switch to Dark"
        })
        .on_click(move |_, window, cx| {
            Self::emit_account_event(
                &theme_view,
                &theme_popover,
                SidebarEvent::ToggleTheme,
                window,
                cx,
            );
        });

        v_flex()
            .w_full()
            .py(px(4.))
            .child(settings)
            .child({
                let setup_view = view.clone();
                let setup_popover = popover.clone();
                Self::account_menu_button(
                    "account-setup-readiness",
                    "Setup & readiness",
                    IconName::CircleCheck,
                    None,
                    false,
                    cx,
                )
                .on_click(move |_, window, cx| {
                    Self::emit_account_event(
                        &setup_view,
                        &setup_popover,
                        SidebarEvent::OpenSetup,
                        window,
                        cx,
                    );
                })
            })
            .child(appearance)
            .child(Self::account_menu_button(
                "account-keyboard-shortcuts",
                "Keyboard shortcuts",
                IconName::SquareTerminal,
                Some("Soon".into()),
                true,
                cx,
            ))
            .child(Self::account_menu_button(
                "account-help-feedback",
                "Help & feedback",
                IconName::Info,
                Some("Soon".into()),
                true,
                cx,
            ))
    }

    fn account_plan_button(
        view: &Entity<Self>,
        popover: &Entity<PopoverState>,
        details: &ProfileDetails,
        cx: &App,
    ) -> impl IntoElement {
        let plan = details
            .plan
            .as_ref()
            .map_or_else(|| "Account plan".to_owned(), |plan| format!("{plan} plan"));
        let plan_view = view.clone();
        let plan_popover = popover.clone();

        v_flex().w_full().py(px(5.)).child(
            Button::new("account-plan")
                .ghost()
                .accessibility_id("manage-account-plan")
                .accessibility_label(format!("Manage {plan}"))
                .w_full()
                .h(px(54.))
                .px(px(9.))
                .rounded(px(8.))
                .bg(cx.theme().sidebar_accent.opacity(0.45))
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .gap(px(2.))
                                .child(div().text_size(px(12.)).font_medium().child(plan))
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(cx.theme().muted_foreground)
                                        .child("OpenAI account"),
                                ),
                        )
                        .child(
                            div()
                                .flex_none()
                                .text_size(px(11.))
                                .font_medium()
                                .child("Manage"),
                        ),
                )
                .on_click(move |_, window, cx| {
                    Self::emit_account_event(
                        &plan_view,
                        &plan_popover,
                        SidebarEvent::OpenSettings,
                        window,
                        cx,
                    );
                }),
        )
    }

    fn account_session_button(
        view: &Entity<Self>,
        popover: &Entity<PopoverState>,
        connected: bool,
        cx: &App,
    ) -> impl IntoElement {
        let action = view.read(cx).account.action();
        let final_label = action.map_or("Waiting…", crate::app::AccountAction::label);
        let final_icon = if connected {
            Icon::new(IconName::ArrowRight)
        } else {
            provider_icon(Some(&ProviderId::new("openai")))
        };
        let final_view = view.clone();
        let final_popover = popover.clone();
        let final_action = Self::account_menu_button(
            "account-session-action",
            final_label,
            final_icon,
            None,
            action.is_none(),
            cx,
        )
        .on_click(move |_, window, cx| {
            if let Some(action) = action {
                Self::emit_account_event(
                    &final_view,
                    &final_popover,
                    SidebarEvent::Account(action),
                    window,
                    cx,
                );
            }
        });

        v_flex().w_full().py(px(4.)).child(final_action)
    }

    fn account_menu_separator(cx: &App) -> impl IntoElement {
        div().w_full().h(px(1.)).bg(cx.theme().border.opacity(0.58))
    }

    fn account_menu_button(
        id: &'static str,
        label: &'static str,
        icon: impl Into<Icon>,
        trailing: Option<SharedString>,
        disabled: bool,
        cx: &App,
    ) -> Button {
        let icon = icon.into();
        Button::new(id)
            .ghost()
            .accessibility_id(id)
            .accessibility_label(label)
            .w_full()
            .h(px(34.))
            .px(px(8.))
            .rounded(px(8.))
            .disabled(disabled)
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .gap(px(8.))
                    .child(icon.xsmall())
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .text_size(px(12.))
                            .child(label),
                    )
                    .when_some(trailing, |this, trailing| {
                        this.child(
                            div()
                                .flex_none()
                                .text_size(px(10.))
                                .text_color(cx.theme().muted_foreground)
                                .child(trailing),
                        )
                    }),
            )
    }

    fn emit_account_event(
        view: &Entity<Self>,
        popover: &Entity<PopoverState>,
        event: SidebarEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        popover.update(cx, |state, cx| state.dismiss(window, cx));
        view.update(cx, |_, cx| {
            cx.emit(event);
            cx.notify();
        });
    }
}
