use gpui_kit::component::setting::{NumberFieldOptions, SettingField, SettingGroup, SettingItem};
use gpui_kit::{App, Entity, SharedString};
use magenta_core::{AppSettings, FontChoice};

use super::{SettingsWindow, theme_picker, typography_preview};

pub(super) fn theme_group(view: &Entity<SettingsWindow>) -> SettingGroup {
    let motion_view = view.clone();
    let state = view.clone();
    SettingGroup::new().title("Theme").items([
        theme_picker::item(view),
        SettingItem::new(
            "Reduce motion",
            SettingField::switch(
                move |cx: &App| state.read(cx).preview_settings(cx).reduce_motion,
                move |reduce, cx: &mut App| {
                    motion_view.update(cx, |view, cx| {
                        view.update_settings(|settings| settings.reduce_motion = reduce, cx);
                    });
                },
            )
            .default_value(false),
        )
        .description("Skip transitions. When off, follow the system setting."),
    ])
}

pub(super) fn typography_group(
    view: &Entity<SettingsWindow>,
    fonts: Vec<(SharedString, SharedString)>,
) -> SettingGroup {
    SettingGroup::new()
        .title("Typography")
        .item(typography_preview::item(view.clone()))
        .items(
            [
                ui_font_item(
                    view,
                    with_system_font(fonts.clone(), "system-ui", "System UI"),
                ),
                ui_size_item(view),
                monospace_font_item(
                    view,
                    with_system_font(fonts, "system-monospace", "System monospace"),
                ),
                monospace_size_item(view),
            ]
            .map(|item| item.keywords(["Typography"])),
        )
}

fn ui_font_item(
    view: &Entity<SettingsWindow>,
    options: Vec<(SharedString, SharedString)>,
) -> SettingItem {
    let view = view.clone();
    font_item(
        view.clone(),
        "UI font",
        "The font used throughout Magenta's interface.",
        options,
        |settings| settings.typography.ui_font.clone(),
        move |value, cx| {
            view.update(cx, |view, cx| {
                view.update_settings(
                    |settings| {
                        settings.typography.ui_font =
                            FontChoice::from_config_value(value.as_ref(), FontChoice::SystemUi);
                    },
                    cx,
                );
            });
        },
    )
}

fn ui_size_item(view: &Entity<SettingsWindow>) -> SettingItem {
    let view = view.clone();
    size_item(
        view.clone(),
        "UI font size",
        "The interface text size in pixels.",
        |settings| settings.typography.ui_size,
        move |value, cx| {
            view.update(cx, |view, cx| {
                view.update_settings(|settings| settings.typography.ui_size = value, cx);
            });
        },
    )
}

fn monospace_font_item(
    view: &Entity<SettingsWindow>,
    options: Vec<(SharedString, SharedString)>,
) -> SettingItem {
    let view = view.clone();
    font_item(
        view.clone(),
        "Monospace font",
        "Used by inline code, code blocks, and technical labels.",
        options,
        |settings| settings.typography.monospace_font.clone(),
        move |value, cx| {
            view.update(cx, |view, cx| {
                view.update_settings(
                    |settings| {
                        settings.typography.monospace_font = FontChoice::from_config_value(
                            value.as_ref(),
                            FontChoice::SystemMonospace,
                        );
                    },
                    cx,
                );
            });
        },
    )
}

fn monospace_size_item(view: &Entity<SettingsWindow>) -> SettingItem {
    let view = view.clone();
    size_item(
        view.clone(),
        "Monospace font size",
        "The code and technical-label size in pixels.",
        |settings| settings.typography.monospace_size,
        move |value, cx| {
            view.update(cx, |view, cx| {
                view.update_settings(|settings| settings.typography.monospace_size = value, cx);
            });
        },
    )
}

pub(super) fn mathematics_group(view: &Entity<SettingsWindow>) -> SettingGroup {
    SettingGroup::new().title("Mathematics").items([
        math_font_item(view),
        inline_math_size_item(view),
        display_math_size_item(view),
    ])
}

fn math_font_item(view: &Entity<SettingsWindow>) -> SettingItem {
    let view = view.clone();
    let state = view.clone();
    SettingItem::new(
        "Mathematical font",
        SettingField::dropdown(
            vec![
                ("default".into(), "KaTeX Default".into()),
                ("roman".into(), "KaTeX Roman".into()),
                ("sans-serif".into(), "KaTeX Sans-serif".into()),
                ("typewriter".into(), "KaTeX Typewriter".into()),
            ],
            move |cx: &App| {
                state
                    .read(cx)
                    .preview_settings(cx)
                    .typography
                    .math_font
                    .as_config_value()
                    .into()
            },
            move |value: SharedString, cx: &mut App| {
                view.update(cx, |view, cx| {
                    view.update_settings(
                        |settings| {
                            settings.typography.math_font =
                                magenta_core::MathFontStyle::from_config_value(value.as_ref());
                        },
                        cx,
                    );
                });
            },
        )
        .default_value("default"),
    )
    .description("Uses metric-compatible KaTeX font styles.")
}

fn inline_math_size_item(view: &Entity<SettingsWindow>) -> SettingItem {
    let view = view.clone();
    size_item(
        view.clone(),
        "Inline mathematics size",
        "The size used for formulas inside text.",
        |settings| settings.typography.inline_math_size,
        move |value, cx| {
            view.update(cx, |view, cx| {
                view.update_settings(|settings| settings.typography.inline_math_size = value, cx);
            });
        },
    )
}

fn display_math_size_item(view: &Entity<SettingsWindow>) -> SettingItem {
    let view = view.clone();
    size_item(
        view.clone(),
        "Display mathematics size",
        "The size used for standalone formulas.",
        |settings| settings.typography.display_math_size,
        move |value, cx| {
            view.update(cx, |view, cx| {
                view.update_settings(|settings| settings.typography.display_math_size = value, cx);
            });
        },
    )
}

pub(super) fn installed_font_options(cx: &App) -> Vec<(SharedString, SharedString)> {
    cx.text_system()
        .all_font_names()
        .into_iter()
        .map(|name| (name.clone().into(), name.into()))
        .collect()
}

fn with_system_font(
    mut options: Vec<(SharedString, SharedString)>,
    value: &'static str,
    label: &'static str,
) -> Vec<(SharedString, SharedString)> {
    options.insert(0, (value.into(), label.into()));
    options
}

fn font_item<Get, Set>(
    state: Entity<SettingsWindow>,
    title: &'static str,
    description: &'static str,
    options: Vec<(SharedString, SharedString)>,
    get: Get,
    set: Set,
) -> SettingItem
where
    Get: Fn(&AppSettings) -> FontChoice + 'static,
    Set: Fn(SharedString, &mut App) + 'static,
{
    SettingItem::new(
        title,
        SettingField::scrollable_dropdown(
            options,
            move |cx: &App| {
                get(&state.read(cx).preview_settings(cx))
                    .as_config_value()
                    .into()
            },
            set,
        ),
    )
    .description(description)
}

fn size_item<Get, Set>(
    state: Entity<SettingsWindow>,
    title: &'static str,
    description: &'static str,
    get: Get,
    set: Set,
) -> SettingItem
where
    Get: Fn(&AppSettings) -> u16 + 'static,
    Set: Fn(u16, &mut App) + 'static,
{
    SettingItem::new(
        title,
        SettingField::number_input(
            NumberFieldOptions {
                min: 8.,
                max: 72.,
                step: 1.,
            },
            move |cx: &App| f64::from(get(&state.read(cx).preview_settings(cx))),
            move |value: f64, cx: &mut App| set(pixel_size(value), cx),
        ),
    )
    .description(description)
}

fn pixel_size(value: f64) -> u16 {
    value
        .round()
        .clamp(8., 72.)
        .to_string()
        .parse()
        .unwrap_or(8)
}
