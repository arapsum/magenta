use chrono::Timelike as _;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    AnyElement, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled, div, prelude::FluentBuilder as _, px,
};
use magenta_core::ConversationMode;

use crate::app::{
    MainView,
    setup::{ProjectPicker, SetupItem, SetupItemState, SetupPrimaryAction, SetupReadiness},
};
use crate::components::prompt_input::PromptComposer;

mod starters;

fn chat_start(
    mode: &ConversationMode,
    composer: &Entity<PromptComposer>,
    cx: &Context<'_, MainView>,
) -> AnyElement {
    v_flex()
        .id("new-chat-start-content")
        .debug_selector(|| "new-chat-start-content".into())
        .w_full()
        .max_w(px(836.))
        .items_center()
        .child(
            div()
                .text_color(cx.theme().magenta)
                .child(super::visual::brand_mark(61.)),
        )
        .child(
            div()
                .mt(px(26.))
                .mb(px(36.))
                .text_center()
                .text_size(px(41.))
                .font_bold()
                .line_height(px(52.))
                .font_family(crate::settings::display_font(cx))
                .child("What are you working on?"),
        )
        .child(composer.clone())
        .child(
            div()
                .mt(px(26.))
                .child(starters::render(mode, composer, cx)),
        )
        .into_any_element()
}

fn render_landing_content(
    mode: &ConversationMode,
    composer: &Entity<PromptComposer>,
    name: Option<&str>,
    setup: Option<(SetupReadiness, bool)>,
    compact_setup: bool,
    cx: &Context<'_, MainView>,
) -> AnyElement {
    let has_setup = setup.is_some();

    if !has_setup && *mode == ConversationMode::Chat && !compact_setup {
        return chat_start(mode, composer, cx);
    }
    v_flex()
        .id("new-chat-start-content")
        .debug_selector(|| "new-chat-start-content".into())
        .w_full()
        .max_w(px(660.))
        .gap(px(match (has_setup, compact_setup) {
            (true, true) => 10.,
            (true, false) | (false, true) => 16.,
            (false, false) => 26.,
        }))
        .child(
            v_flex()
                .w_full()
                .items_center()
                .text_center()
                .gap(px(8.))
                .when(!has_setup, |header| header.pb(px(7.)))
                .child(
                    div()
                        .text_size(px(if compact_setup { 29. } else { 36. }))
                        .line_height(px(if has_setup && compact_setup { 36. } else { 44. }))
                        .font_family(crate::settings::display_font(cx))
                        .text_color(cx.theme().foreground)
                        .child(if has_setup {
                            "Welcome to Magenta".to_owned()
                        } else {
                            greeting(chrono::Local::now().hour(), name)
                        }),
                )
                .when(!has_setup, |this| {
                    this.child(
                        div()
                            .text_size(px(13.))
                            .line_height(px(20.))
                            .text_color(cx.theme().muted_foreground)
                            .child(landing_hint(mode, cx)),
                    )
                }),
        )
        .when_some(setup, |this, (setup, expanded)| {
            this.child(render_setup_panel(&setup, expanded, cx))
        })
        .child(div().w_full().child(composer.clone()))
        .when(!has_setup, |this| {
            this.child(starters::render(mode, composer, cx))
        })
        .into_any_element()
}

fn greeting(hour: u32, name: Option<&str>) -> String {
    let salutation = match hour {
        4..=11 => "Good morning",
        12..=16 => "Good afternoon",
        _ => "Good evening",
    };
    let first = name
        .filter(|value| !value.contains('@'))
        .and_then(|value| value.split_whitespace().next())
        .filter(|value| value.chars().count() <= 18);
    first.map_or_else(
        || salutation.to_owned(),
        |name| format!("{salutation}, {name}"),
    )
}

fn landing_hint(mode: &ConversationMode, cx: &gpui_kit::App) -> &'static str {
    use magenta_core::ChatBackend;
    match crate::settings::active_backend(cx) {
        ChatBackend::Ollama => {
            "Ask a question using a local text model. Images and project tools are unavailable."
        }
        ChatBackend::Anthropic => {
            "Ask Claude a question or share an image with a compatible model. Project tools are unavailable."
        }
        ChatBackend::Disabled => {
            "Check the provider in Settings and restart Magenta to send messages."
        }
        ChatBackend::OpenAi if *mode == ConversationMode::Agent => {
            "Explore your project and review proposed changes before applying them."
        }
        ChatBackend::OpenAi => "Only what you share in this chat is in context.",
    }
}

fn render_setup_panel(
    setup: &SetupReadiness,
    expanded: bool,
    cx: &Context<'_, MainView>,
) -> AnyElement {
    let dismiss_view = cx.entity();
    v_flex()
        .id("setup-readiness-panel")
        .role(gpui_kit::Role::Group)
        .aria_label("Chat setup")
        .debug_selector(|| "setup-readiness-panel".into())
        .w_full()
        .gap(px(8.))
        .p(px(12.))
        .rounded(cx.theme().radius_lg)
        .border_1()
        .border_color(cx.theme().border)
        .bg(super::visual::surface(
            super::visual::SurfaceLevel::Raised,
            cx,
        ))
        .child(
            h_flex()
                .w_full()
                .items_center()
                .justify_between()
                .px(px(10.))
                .pt(px(4.))
                .child(div().font_semibold().text_size(px(15.)).child("Chat setup"))
                .when(setup.chat_ready, |row| {
                    row.child(
                        h_flex()
                            .items_center()
                            .gap(px(5.))
                            .rounded(px(6.))
                            .px(px(7.))
                            .py(px(3.))
                            .text_size(px(12.))
                            .text_color(cx.theme().success)
                            .bg(cx.theme().green.opacity(0.10))
                            .child(Icon::new(IconName::CircleCheck).xsmall())
                            .child("Ready"),
                    )
                }),
        )
        .child(
            v_flex()
                .w_full()
                .child(render_setup_item("setup-account", &setup.account, None, cx))
                .child(render_setup_item("setup-models", &setup.models, None, cx)),
        )
        .when_some(setup.error, |this, error| {
            let guidance: gpui_kit::SharedString =
                format!("{} Reference: {}", error.message, error.code).into();
            this.child(
                h_flex()
                    .id("setup-save-error")
                    .role(gpui_kit::Role::Alert)
                    .aria_label(guidance.clone())
                    .items_start()
                    .gap(px(7.))
                    .text_size(px(11.))
                    .text_color(cx.theme().danger)
                    .child(Icon::new(IconName::CircleX).xsmall())
                    .child(guidance),
            )
        })
        .child(render_setup_actions(
            setup.saving,
            primary_setup_action(setup, cx),
            dismiss_view,
        ))
        .child(render_project_checks(setup, expanded, cx))
        .into_any_element()
}

fn render_project_checks(
    setup: &SetupReadiness,
    expanded: bool,
    cx: &Context<'_, MainView>,
) -> impl IntoElement {
    let workspace_view = cx.entity();
    v_flex()
        .w_full()
        .border_t_1()
        .border_color(cx.theme().border)
        .pt(px(7.))
        .child(
            Button::new("setup-tools")
                .debug_selector(|| "setup-tools".into())
                .ghost()
                .compact()
                .accessibility_label(if expanded {
                    "Project tools, hide optional checks"
                } else {
                    "Project tools, show optional checks"
                })
                .h(px(32.))
                .px(px(10.))
                .w_full()
                .child(
                    h_flex()
                        .w_full()
                        .items_center()
                        .gap(px(8.))
                        .child(Icon::new(IconName::FolderOpen).xsmall())
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_medium()
                                .child("Project tools"),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(cx.theme().muted_foreground)
                                .child("Optional"),
                        )
                        .child(div().flex_1())
                        .child(
                            Icon::new(if expanded {
                                IconName::ChevronDown
                            } else {
                                IconName::ChevronRight
                            })
                            .xsmall(),
                        ),
                )
                .on_click(cx.listener(move |main, _, _, cx| {
                    main.setup_checks_expanded = !expanded;
                    cx.notify();
                })),
        )
        .child(render_setup_item(
            "setup-workspace",
            &setup.workspace,
            (setup.project_picker != ProjectPicker::Unsupported).then(|| {
                Button::new("setup-choose-workspace")
                    .disabled(setup.project_picker != ProjectPicker::Available)
                    .ghost()
                    .small()
                    .label("Choose…")
                    .accessibility_label("Choose a project folder")
                    .tooltip("Choose a project folder")
                    .on_click(move |_, window, cx| {
                        workspace_view.update(cx, |main, cx| {
                            main.choose_project(window, cx);
                        });
                    })
                    .into_any_element()
            }),
            cx,
        ))
        .when(expanded, |this| {
            this.child(render_setup_item(
                "setup-file-tools",
                &setup.file_tools,
                None,
                cx,
            ))
            .child(render_setup_item(
                "setup-commands",
                &setup.commands,
                None,
                cx,
            ))
            .child(render_setup_item(
                "setup-bubblewrap",
                &setup.bubblewrap,
                None,
                cx,
            ))
        })
}

fn render_setup_actions(saving: bool, primary: AnyElement, view: Entity<MainView>) -> AnyElement {
    h_flex()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(
            Button::new("setup-not-now")
                .ghost()
                .small()
                .label("Not now")
                .disabled(saving)
                .on_click(move |_, window, cx| {
                    view.update(cx, |main, cx| {
                        main.acknowledge_setup(true, window, cx);
                    });
                }),
        )
        .child(
            div()
                .debug_selector(|| "setup-primary-action".into())
                .child(primary),
        )
        .into_any_element()
}

fn primary_setup_action(setup: &SetupReadiness, cx: &Context<'_, MainView>) -> AnyElement {
    let view = cx.entity();
    let saving = setup.saving;
    let (label, disabled) = match setup.primary_action {
        SetupPrimaryAction::CheckingAccount => ("Checking…", true),
        SetupPrimaryAction::Account(action) => (action.label(), false),
        SetupPrimaryAction::LoadingModels => ("Loading models…", true),
        SetupPrimaryAction::ReloadModels => ("Retry models", false),
        SetupPrimaryAction::Finish => ("Start chatting", false),
    };
    let action = setup.primary_action;

    Button::new("setup-primary-action")
        .primary()
        .small()
        .label(if saving { "Saving…" } else { label })
        .disabled(disabled || saving)
        .on_click(move |_, window, cx| {
            view.update(cx, |main, cx| match action {
                SetupPrimaryAction::Account(action) => main.run_account_action(action, window, cx),
                SetupPrimaryAction::ReloadModels => main.load_models(window, cx),
                SetupPrimaryAction::Finish => main.acknowledge_setup(true, window, cx),
                SetupPrimaryAction::CheckingAccount | SetupPrimaryAction::LoadingModels => {}
            });
        })
        .into_any_element()
}

fn render_setup_item(
    id: &'static str,
    item: &SetupItem,
    action: Option<AnyElement>,
    cx: &Context<'_, MainView>,
) -> AnyElement {
    // Keep long account names, model IDs and paths on one line. Explanations
    // need to wrap, especially next to the folder picker in compact windows.
    let truncate_value = item.state == SetupItemState::Ready
        && (matches!(id, "setup-models" | "setup-workspace")
            || (id == "setup-account"
                && crate::settings::active_backend(cx) == magenta_core::ChatBackend::OpenAi));
    let (icon, color) = match item.state {
        SetupItemState::Loading => (IconName::LoaderCircle, cx.theme().muted_foreground),
        SetupItemState::Ready => (IconName::CircleCheck, cx.theme().success),
        SetupItemState::Attention => (IconName::TriangleAlert, cx.theme().warning),
        SetupItemState::Unavailable => (IconName::Info, cx.theme().muted_foreground),
    };

    h_flex()
        .id(id)
        .role(gpui_kit::Role::Group)
        .aria_label(item.accessible_label())
        .debug_selector(move || id.into())
        .w_full()
        .min_h(px(38.))
        .items_center()
        .gap(px(9.))
        .px(px(12.))
        .py(px(6.))
        .child(Icon::new(icon).xsmall().text_color(color))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(px(1.))
                .child(div().text_size(px(13.)).font_medium().child(item.title))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(cx.theme().muted_foreground)
                        .when(truncate_value, Styled::truncate)
                        .child(item.detail.clone()),
                ),
        )
        .when_some(action, gpui_kit::ParentElement::child)
        .into_any_element()
}

fn render_landing_shell(
    content: AnyElement,
    setup: bool,
    compact: bool,
    recent: Option<AnyElement>,
    cx: &Context<'_, MainView>,
) -> AnyElement {
    v_flex()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .bg(crate::components::visual::canvas(cx))
        .text_color(cx.theme().foreground)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_y_scrollbar()
                .child(
                    v_flex()
                        .w_full()
                        .min_h_full()
                        .items_center()
                        .when(!compact || setup, gpui_kit::Styled::justify_center)
                        .px(px(32.))
                        .pt(px(if setup { 12. } else { 24. }))
                        .pb(px(if setup {
                            16.
                        } else if recent.is_some() {
                            32.
                        } else {
                            38.
                        }))
                        .child(
                            v_flex()
                                .w_full()
                                .flex_grow(1.)
                                .items_center()
                                .when(!compact || setup, gpui_kit::Styled::justify_center)
                                .child(content),
                        )
                        .children(recent),
                ),
        )
        .into_any_element()
}

#[must_use]
pub fn render(
    composer: &Entity<PromptComposer>,
    name: Option<&str>,
    setup: Option<(SetupReadiness, bool)>,
    compact_setup: bool,
    recent: Option<AnyElement>,
    cx: &Context<'_, MainView>,
) -> AnyElement {
    let mode = composer.read(cx).mode();
    let has_setup = setup.is_some();
    let content = render_landing_content(&mode, composer, name, setup, compact_setup, cx);

    render_landing_shell(content, has_setup, compact_setup, recent, cx)
}

#[cfg(test)]
mod tests {
    use super::greeting;

    #[test]
    fn greeting_uses_a_short_name_and_keeps_addresses_out_of_the_heading() {
        assert_eq!(greeting(10, Some("  Alex Morgan  ")), "Good morning, Alex");
        assert_eq!(greeting(13, None), "Good afternoon");
        assert_eq!(greeting(18, Some("alex@example.com")), "Good evening");
        assert_eq!(greeting(23, Some("   ")), "Good evening");
        assert_eq!(
            greeting(0, Some("averylongaccountdisplayname")),
            "Good evening"
        );
    }
}
