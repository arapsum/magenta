use super::*;
use crate::{backend, settings};
use magenta_core::{ChatBackend, ProviderId};

impl MainView {
    pub(super) fn configuration_providers(
        &self,
        compact: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let Some(view) = &self.settings_view else {
            return div().into_any_element();
        };
        let settings = view.read(cx);
        let current = settings::active_backend(cx);
        let selected = settings.selected_provider(cx);
        let saving = settings.provider_saving();
        let status = if saving {
            "Saving settings…".into()
        } else if selected == current {
            "Provider changes take effect when Magenta restarts.".to_owned()
        } else {
            format!("Restart Magenta to use {}.", backend::label(selected))
        };
        let mut content = v_flex()
            .w_full()
            .max_w(px(760.))
            .mx_auto()
            .gap(px(12.))
            .p(px(if compact { 14. } else { 28. }))
            .child(
                div()
                    .font_semibold()
                    .text_size(px(18.))
                    .child("Chat providers"),
            )
            .child(hint(
                format!(
                    "Active now · {}. {status} CLI agents use their own accounts.",
                    backend::label(current)
                ),
                cx,
            ))
            .when_some(settings.provider_error(), |v, error| {
                v.child(
                    div()
                        .id("config-provider-error")
                        .debug_selector(|| "config-provider-error".into())
                        .role(Role::Alert)
                        .aria_label(error.clone())
                        .text_color(cx.theme().danger)
                        .child(error),
                )
            });
        for choice in [
            ChatBackend::OpenAi,
            ChatBackend::Anthropic,
            ChatBackend::Ollama,
        ] {
            let label = backend::label(choice);
            let active = choice == selected;
            let can_select = !active && !saving;
            let id = format!("config-provider-{}", choice.as_str());
            let view = view.clone();
            let action = Button::new(id.clone())
                .debug_selector(move || id)
                .small()
                .outline()
                .disabled(!can_select)
                .label(if active { "Selected" } else { "Select" })
                .accessibility_label(format!(
                    "{} {label}",
                    if active { "Selected" } else { "Select" }
                ))
                .on_click(move |_, _, cx| view.update(cx, |s, cx| s.select_provider(choice, cx)));
            content = content.child(
                v_flex()
                    .gap(px(8.))
                    .border_1()
                    .rounded(px(9.))
                    .border_color(if active {
                        cx.theme().magenta.opacity(0.50)
                    } else {
                        cx.theme().border
                    })
                    .p(px(14.))
                    .child(
                        h_flex()
                            .gap(px(10.))
                            .items_center()
                            .child(
                                provider_icon(Some(&ProviderId::new(choice.as_str())))
                                    .size(px(18.)),
                            )
                            .child(div().flex_1().min_w_0().font_medium().child(label))
                            .child(tabbable_button(action, can_select)),
                    )
                    .child(hint(backend::description(choice), cx)),
            );
        }
        content = content.child(self.configuration_account(current, cx));
        div()
            .id("config-provider-list")
            .debug_selector(|| "config-provider-list".into())
            .size_full()
            .overflow_y_scroll()
            .child(content)
            .into_any_element()
    }

    fn configuration_account(&self, current: ChatBackend, cx: &Context<'_, Self>) -> AnyElement {
        let account = match &self.account_state {
            AccountState::Connected(_) => "Connected",
            AccountState::Restoring => "Checking connection…",
            AccountState::SignedOut => "Signed out",
            AccountState::WaitingForBrowser => "Waiting for browser…",
            AccountState::Disconnecting => "Disconnecting…",
            AccountState::Failed { error, .. } => error.message,
        };
        h_flex()
            .flex_wrap()
            .items_center()
            .gap(px(10.))
            .child(div().font_medium().child(backend::label(current)))
            .child(hint(account, cx))
            .child(div().flex_1())
            .when_some(self.account_state.action(), |row, action| {
                row.child(tabbable_button(
                    Button::new("config-account")
                        .small()
                        .outline()
                        .label(action.label())
                        .on_click(cx.listener(move |main, _, w, cx| {
                            main.run_account_action(action, w, cx);
                        })),
                    true,
                ))
            })
            .into_any_element()
    }
}
