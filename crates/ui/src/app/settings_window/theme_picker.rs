use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, StyledExt as _, Theme, ThemeRegistry, box_shadow, h_flex,
    setting::SettingItem, v_flex,
};
use gpui_kit::{
    App, Div, Entity, FocusHandle, Hsla, InteractiveElement as _, ParentElement as _, Role,
    Stateful, StatefulInteractiveElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px, relative,
};
use magenta_core::AppearanceMode;

use super::SettingsWindow;
use crate::{components::visual, theme::BuiltInTheme};

const CHOICES: [AppearanceMode; 3] = [
    AppearanceMode::System,
    AppearanceMode::Light,
    AppearanceMode::Dark,
];

pub(super) fn item(view: &Entity<SettingsWindow>) -> SettingItem {
    let view = view.clone();
    let reset_view = view.clone();
    let check = view.clone();
    SettingItem::render(move |_, window, cx| theme_cards(&view, window, cx))
        .keywords([
            "Theme",
            "Color mode",
            "Appearance",
            "System",
            "System appearance",
            "Light",
            "Dark",
        ])
        .on_reset(
            move |cx| check.read(cx).preview_settings(cx).appearance != AppearanceMode::default(),
            move |_, cx| select(&reset_view, AppearanceMode::default(), cx),
        )
}

fn theme_cards(view: &Entity<SettingsWindow>, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let selection = view.read(cx).preview_settings(cx).appearance;
    let handles = window
        .use_keyed_state("appearance-mode-focus", cx, |_, cx| {
            CHOICES.each_ref().map(|_| cx.focus_handle())
        })
        .read(cx)
        .clone();
    let light = thumbnail_theme(BuiltInTheme::Light, cx);
    let dark = thumbnail_theme(BuiltInTheme::Dark, cx);
    let keyboard_view = view.clone();
    h_flex()
        .id("settings-color-mode")
        .role(Role::RadioGroup)
        .aria_label("Color mode")
        .w_full()
        .gap(px(10.))
        .children(
            CHOICES.iter().zip(&handles).map(|(mode, focus)| {
                theme_card(mode, focus, &selection, view, (&light, &dark), cx)
            }),
        )
        .on_key_down(move |event, window, cx| {
            if event.keystroke.modifiers.modified() {
                return;
            }
            let Some(index) = handles.iter().position(|focus| focus.is_focused(window)) else {
                return;
            };
            let next = match event.keystroke.key.as_str() {
                "left" | "up" => (index + CHOICES.len() - 1) % CHOICES.len(),
                "right" | "down" => (index + 1) % CHOICES.len(),
                "home" => 0,
                "end" => CHOICES.len() - 1,
                _ => return,
            };
            handles[next].focus(window, cx);
            select(&keyboard_view, CHOICES[next].clone(), cx);
            cx.stop_propagation();
        })
}

fn select(view: &Entity<SettingsWindow>, mode: AppearanceMode, cx: &mut App) {
    if mode != view.read(cx).preview_settings(cx).appearance {
        view.update(cx, |view, cx| {
            view.update_settings(|settings| settings.appearance = mode, cx);
        });
    }
}

fn theme_card(
    mode: &AppearanceMode,
    focus: &FocusHandle,
    selection: &AppearanceMode,
    view: &Entity<SettingsWindow>,
    (light, dark): (&Theme, &Theme),
    cx: &App,
) -> Stateful<Div> {
    let (id, label, description, colors, alternate) = match mode {
        AppearanceMode::System => (
            "settings-theme-system",
            "System",
            "Follow your device appearance",
            light,
            Some(dark),
        ),
        AppearanceMode::Light => ("settings-theme-light", "Light", "Always light", light, None),
        AppearanceMode::Dark => ("settings-theme-dark", "Dark", "Always dark", dark, None),
    };
    let selected = mode == selection;
    let mode = mode.clone();
    let view = view.clone();
    let focus = focus.clone().tab_stop(selected);
    let theme = cx.theme();
    let hover = theme.secondary_hover;
    let ring = theme.ring;
    let paper = theme.background;

    v_flex()
        .id(id)
        .debug_selector(move || id.into())
        .role(Role::RadioButton)
        .aria_label(label)
        .aria_description(description)
        .aria_toggled(selected.into())
        .track_focus(&focus)
        .flex_1()
        .min_w_0()
        .gap(px(7.))
        .p(px(6.))
        .rounded(px(10.))
        .border_1()
        .border_color(if selected {
            theme.magenta.opacity(0.55)
        } else {
            theme.border
        })
        .bg(if selected {
            theme.accent
        } else {
            theme.secondary
        })
        .when(selected, |card| {
            card.shadow(visual::elevation(visual::Elevation::Control, cx))
        })
        .when(!selected, |card| card.hover(move |style| style.bg(hover)))
        .focus_visible(move |style| {
            style.shadow(vec![
                box_shadow(0., 0., 0., 1., paper),
                box_shadow(0., 0., 0., 3., ring),
            ])
        })
        .cursor_pointer()
        .child(thumbnail(colors, alternate))
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .gap(px(4.))
                .px(px(3.))
                .pb(px(2.))
                .child(div().font_medium().text_size(px(13.)).child(label))
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(15.))
                        .rounded_full()
                        .border_1()
                        .border_color(if selected { theme.primary } else { theme.input })
                        .when(selected, |indicator| {
                            indicator.bg(theme.primary).child(
                                Icon::new(IconName::Check)
                                    .size(px(11.))
                                    .text_color(theme.primary_foreground),
                            )
                        }),
                ),
        )
        .on_click(move |_, window, cx| {
            focus.focus(window, cx);
            select(&view, mode.clone(), cx);
        })
}

fn thumbnail_theme(built_in: BuiltInTheme, cx: &App) -> Theme {
    let config = ThemeRegistry::global(cx)
        .themes()
        .get(built_in.name())
        .unwrap_or_else(|| match built_in {
            BuiltInTheme::Light => &cx.theme().light_theme,
            BuiltInTheme::Dark => &cx.theme().dark_theme,
        });
    let mut theme = Theme::default();
    theme.apply_config(config);
    theme
}

fn thumbnail(colors: &Theme, alternate: Option<&Theme>) -> Div {
    div()
        .relative()
        .w_full()
        .h(px(88.))
        .rounded(px(6.))
        .overflow_hidden()
        .border_1()
        .border_color(colors.border)
        .child(workspace_thumbnail(colors))
        .when_some(alternate, |thumbnail, colors| {
            // Paint the right half of a second copy at the same scale.
            thumbnail.child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .h_full()
                    .w(relative(0.5))
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .right_0()
                            .h_full()
                            .w(relative(2.))
                            .child(workspace_thumbnail(colors)),
                    ),
            )
        })
}

fn workspace_thumbnail(theme: &Theme) -> Div {
    let ink = theme.foreground;
    h_flex()
        .size_full()
        .items_stretch()
        .rounded(px(5.))
        .bg(theme.background)
        .child(
            v_flex()
                .h_full()
                .w(relative(0.27))
                .min_w_0()
                .rounded_l(px(5.))
                .border_r_1()
                .border_color(theme.border)
                .bg(theme.sidebar)
                .p(px(5.))
                .gap(px(6.))
                .child(div().size(px(7.)).rounded(px(2.)).bg(theme.magenta))
                .child(
                    div()
                        .w_full()
                        .rounded(px(2.))
                        .px(px(3.))
                        .py(px(3.))
                        .bg(theme.accent)
                        .child(bar(0.8, theme.magenta.opacity(0.56))),
                )
                .child(bar(0.72, ink.opacity(0.22)))
                .child(bar(0.61, ink.opacity(0.16))),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    h_flex()
                        .h(px(15.))
                        .items_center()
                        .border_b_1()
                        .border_color(theme.border)
                        .px(px(7.))
                        .child(bar(0.29, ink.opacity(0.37))),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .justify_between()
                        .p(px(7.))
                        .child(
                            h_flex()
                                .self_end()
                                .w(relative(0.64))
                                .h(px(13.))
                                .items_center()
                                .px(px(5.))
                                .rounded(px(4.))
                                .bg(theme.secondary)
                                .child(bar(0.81, ink.opacity(0.30))),
                        )
                        .child(
                            v_flex()
                                .gap(px(3.))
                                .child(bar(0.83, ink.opacity(0.32)))
                                .child(bar(0.59, ink.opacity(0.20))),
                        )
                        .child(
                            h_flex()
                                .h(px(15.))
                                .items_center()
                                .justify_between()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.group_box)
                                .px(px(3.))
                                .child(bar(0.42, ink.opacity(0.16)))
                                .child(div().size(px(7.)).rounded(px(2.)).bg(theme.magenta)),
                        ),
                ),
        )
}

fn bar(width: f32, color: Hsla) -> Div {
    div().w(relative(width)).h(px(2.)).rounded_full().bg(color)
}
