use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Sizable as _,
    button::Button,
    h_flex,
    setting::{SettingGroup, SettingItem},
    v_flex,
};
use gpui_kit::{
    Entity, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use magenta_core::ChatBackend;

use super::{SettingsWindow, SettingsWindowEvent, SetupReadiness};
use crate::components::tabbable_button;
use crate::{backend, settings};

pub(super) fn choices(
    view: &Entity<SettingsWindow>,
    detail: String,
    selected: ChatBackend,
    saving: bool,
) -> SettingGroup {
    let mut group = SettingGroup::new()
        .title("Chat provider")
        .item(SettingItem::render(move |_, _, cx| {
            div()
                .id("provider-status")
                .debug_selector(|| "provider-status".into())
                .role(gpui_kit::Role::Status)
                .aria_label(detail.clone())
                .text_size(px(12.))
                .line_height(px(17.))
                .text_color(cx.theme().muted_foreground)
                .child(detail.clone())
                .into_any_element()
        }));
    for choice in [
        ChatBackend::OpenAi,
        ChatBackend::Anthropic,
        ChatBackend::Ollama,
    ] {
        let view = view.clone();
        group = group.item(SettingItem::render(move |options, _, cx| {
            let view = view.clone();
            let id = choice.as_str();
            let action = if choice == selected {
                "Selected"
            } else {
                "Select"
            };
            h_flex()
                .id(id)
                .role(gpui_kit::Role::Group)
                .aria_label(format!(
                    "{}. {}",
                    backend::label(choice),
                    backend::description(choice)
                ))
                .w_full()
                .justify_between()
                .gap(px(8.))
                .items_center()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap(px(4.))
                        .child(div().child(backend::label(choice)))
                        .child(
                            div()
                                .text_size(px(12.))
                                .line_height(px(17.))
                                .text_color(cx.theme().muted_foreground)
                                .child(backend::description(choice)),
                        ),
                )
                .child(tabbable_button(
                    Button::new(format!("settings-provider-{id}"))
                        .debug_selector(move || format!("settings-provider-{id}"))
                        .outline()
                        .with_size(options.size())
                        .disabled(choice == selected || saving)
                        .accessibility_label(format!("{action} {}", backend::label(choice)))
                        .label(action)
                        .on_click(move |_, _, cx| {
                            view.update(cx, |settings, cx| {
                                settings.select_provider(choice, cx);
                            });
                        }),
                    choice != selected && !saving,
                ))
                .into_any_element()
        }));
    }
    group
}

pub(super) fn preview_status(
    view: &Entity<SettingsWindow>,
    setup: &SetupReadiness,
) -> SettingGroup {
    let view = view.clone();
    let detail = setup.models.detail.clone();
    SettingGroup::new()
        .title("Available models")
        .item(SettingItem::render(move |options, _, cx| {
            let view = view.clone();
            h_flex()
                .w_full()
                .gap(px(8.))
                .items_center()
                .child(
                    div()
                        .id("available-provider-models")
                        .role(gpui_kit::Role::Status)
                        .aria_label(detail.clone())
                        .flex_1()
                        .min_w_0()
                        .text_color(cx.theme().muted_foreground)
                        .child(detail.clone()),
                )
                .child(tabbable_button(
                    Button::new("settings-reload-provider")
                        .outline()
                        .with_size(options.size())
                        .label("Reload models")
                        .on_click(move |_, _, cx| {
                            view.update(cx, |_, cx| cx.emit(SettingsWindowEvent::ReloadModels));
                        }),
                    true,
                ))
                .into_any_element()
        }))
}

impl SettingsWindow {
    pub(in crate::app) fn provider_status(&self, cx: &gpui_kit::App) -> String {
        let active = settings::active_backend(cx);
        let selected = self.selected_provider(cx);
        let saving = self.provider_saving();
        if saving {
            format!("Active now · {}. Saving settings…", backend::label(active))
        } else if active == selected {
            format!(
                "Active now · {}. A change takes effect after you restart Magenta.",
                backend::label(active)
            )
        } else {
            format!(
                "Active now · {}. Saved for restart · {}.",
                backend::label(active),
                backend::label(selected)
            )
        }
    }

    pub(in crate::app) fn provider_error(&self) -> Option<String> {
        self.rejected_provider.map(|provider| {
            format!(
                "Couldn’t save {}. Select it again in Providers to retry. ({})",
                backend::label(provider),
                super::SETTINGS_ERROR.code
            )
        })
    }

    pub(in crate::app) fn select_provider(
        &mut self,
        choice: ChatBackend,
        cx: &mut gpui_kit::Context<'_, Self>,
    ) {
        if self.provider_saving() || choice == self.selected_provider(cx) {
            return;
        }
        self.pending_provider = Some(choice);
        self.persist(settings::current(cx), cx);
        cx.notify();
    }

    pub(in crate::app) fn selected_provider(&self, cx: &gpui_kit::App) -> ChatBackend {
        self.pending_provider
            .unwrap_or_else(|| settings::current(cx).chat_backend)
    }

    pub(in crate::app) const fn provider_saving(&self) -> bool {
        self.save_task.is_some() || self.setup.saving
    }
}
