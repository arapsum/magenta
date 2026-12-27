use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Global, SharedString, px};
use magenta_core::{AppSettings, AppearanceMode, ChatBackend, FontChoice, MathFontStyle};

use crate::theme::{self, BuiltInTheme};

/// Process-wide settings that affect every Magenta window.
struct SettingsGlobal {
    values: AppSettings,
    desktop_motion: Option<bool>,
    display_font: SharedString,
}

impl Global for SettingsGlobal {}

struct ActiveBackend(ChatBackend);

impl Global for ActiveBackend {}

/// Set once when wiring the matching desktop ports. Changing a saved preference
/// must not retarget an existing tab, title request, retry or background stream.
pub fn set_active_backend(backend: ChatBackend, cx: &mut App) {
    cx.set_global(ActiveBackend(backend));
}

pub fn active_backend(cx: &App) -> ChatBackend {
    cx.try_global::<ActiveBackend>()
        .map_or_else(ChatBackend::default, |active| active.0)
}

pub fn provider_restart_pending(cx: &App) -> bool {
    cx.try_global::<SettingsGlobal>()
        .is_some_and(|settings| settings.values.chat_backend != active_backend(cx))
}

pub fn init(cx: &mut App) {
    cx.set_global(SettingsGlobal {
        values: AppSettings::default(),
        desktop_motion: None,
        display_font: preferred_installed_font(
            cx,
            &[
                "Geist",
                "Inter",
                "Adwaita Sans",
                "Noto Sans",
                "Liberation Sans",
                "DejaVu Sans",
            ],
            ".SystemUIFont",
        ),
    });
}

pub fn preview_display_font(
    typography: &magenta_core::TypographySettings,
    cx: &App,
) -> SharedString {
    if typography.message_font != FontChoice::SystemUi {
        return resolve_font(&typography.message_font, cx);
    }
    if typography.ui_font == FontChoice::SystemUi
        && let Some(settings) = cx.try_global::<SettingsGlobal>()
    {
        return settings.display_font.clone();
    }
    resolve_font(&typography.ui_font, cx)
}

pub fn display_font(cx: &App) -> SharedString {
    let Some(settings) = cx.try_global::<SettingsGlobal>() else {
        return Theme::global(cx).font_family.clone();
    };
    if matches!(settings.values.typography.ui_font, FontChoice::SystemUi) {
        settings.display_font.clone()
    } else {
        Theme::global(cx).font_family.clone()
    }
}

pub fn setup_acknowledged(cx: &App) -> bool {
    cx.global::<SettingsGlobal>()
        .values
        .onboarding
        .is_setup_acknowledged()
}

/// Acknowledging setup must not reapply the saved theme over a live theme switch.
pub fn set_setup_acknowledged(acknowledged: bool, cx: &mut App) {
    cx.global_mut::<SettingsGlobal>()
        .values
        .onboarding
        .set_setup_acknowledged(acknowledged);
}

/// Record a provider preference without reapplying the saved appearance or
/// changing the destination of any live conversation.
pub fn set_preferred_backend(backend: ChatBackend, cx: &mut App) {
    cx.global_mut::<SettingsGlobal>().values.chat_backend = backend;
    cx.refresh_windows();
}

pub fn current(cx: &App) -> AppSettings {
    cx.global::<SettingsGlobal>().values.clone()
}

pub fn generation(cx: &App) -> magenta_core::GenerationSettings {
    cx.global::<SettingsGlobal>()
        .values
        .generation_for(active_backend(cx))
}

pub fn replace(settings: AppSettings, cx: &mut App) {
    apply_appearance(&settings, cx);
    cx.global_mut::<SettingsGlobal>().values = settings;
    sync_motion_preference(cx);
    cx.refresh_windows();
}

pub fn sync_motion_preference(cx: &mut App) {
    let Some(settings) = cx.try_global::<SettingsGlobal>() else {
        return;
    };
    let reduced = cx.reduce_motion();
    if settings.values.reduce_motion {
        if settings.desktop_motion.is_none() || !reduced {
            // GPUI follows supported system preferences on its own. Retain the
            // last desktop state before temporarily taking over the flag.
            cx.global_mut::<SettingsGlobal>().desktop_motion = Some(reduced);
            cx.set_reduce_motion(true);
        }
    } else if let Some(desktop_motion) = settings.desktop_motion {
        cx.global_mut::<SettingsGlobal>().desktop_motion = None;
        if reduced {
            cx.set_reduce_motion(desktop_motion);
        }
        gpui_kit::base::apply_system_reduce_motion(cx);
    }
}

pub fn update(mutator: impl FnOnce(&mut AppSettings), cx: &mut App) -> AppSettings {
    let mut settings = current(cx);
    mutator(&mut settings);
    replace(settings.clone(), cx);
    settings
}

pub fn math_style(cx: &App) -> MathFontStyle {
    current(cx).typography.math_font
}

pub fn inline_math_size(cx: &App) -> u16 {
    current(cx).typography.inline_math_size
}

pub fn display_math_size(cx: &App) -> u16 {
    current(cx).typography.display_math_size
}

fn apply_appearance(settings: &AppSettings, cx: &mut App) {
    let theme = match settings.appearance {
        AppearanceMode::System => BuiltInTheme::from(cx.window_appearance()),
        AppearanceMode::Light => BuiltInTheme::Light,
        AppearanceMode::Dark => BuiltInTheme::Dark,
    };
    if let Err(error) = theme::apply(theme, cx) {
        tracing::warn!(?error, "could not apply configured appearance");
    }

    let ui_font = resolve_font(&settings.typography.ui_font, cx);
    let monospace_font = resolve_font(&settings.typography.monospace_font, cx);
    let color = accent(settings.typography.accent, Theme::global(cx).is_dark());
    let active = Theme::global_mut(cx);
    if settings.typography.accent != 0 {
        active.magenta = color;
        active.primary = color;
        active.button_primary = color;
        // The toolkit composites the outer ring at half opacity. The
        // tested high-contrast ring must remain independent of the swatch.
    }
    active.font_family = ui_font;
    active.font_size = px(f32::from(settings.typography.ui_size));
    active.mono_font_family = monospace_font;
    active.mono_font_size = px(f32::from(settings.typography.monospace_size));
    Theme::sync_base(cx);
}

pub fn resolve_font(choice: &FontChoice, cx: &App) -> SharedString {
    match choice {
        FontChoice::SystemUi => preferred_installed_font(
            cx,
            &[
                "Inter",
                "Manrope",
                "Avenir Next",
                "Segoe UI Variable",
                "Segoe UI",
                "Adwaita Sans",
                "Noto Sans",
            ],
            ".SystemUIFont",
        ),
        FontChoice::SystemMonospace => preferred_installed_font(
            cx,
            &[
                "JetBrains Mono",
                "Google Sans Code",
                "SF Mono",
                "Cascadia Mono",
                "IBM Plex Mono",
                "Menlo",
                "Consolas",
                "Noto Sans Mono",
                "DejaVu Sans Mono",
            ],
            ".SystemUIFont",
        ),
        FontChoice::Family(name) => name.clone().into(),
    }
}

fn preferred_installed_font(cx: &App, candidates: &[&str], fallback: &str) -> SharedString {
    let installed = cx.text_system().all_font_names();
    candidates
        .iter()
        .find(|candidate| {
            installed
                .iter()
                .any(|font| font.eq_ignore_ascii_case(candidate))
        })
        .map_or_else(|| fallback.into(), |font| (*font).into())
}

impl From<gpui_kit::WindowAppearance> for BuiltInTheme {
    fn from(appearance: gpui_kit::WindowAppearance) -> Self {
        if ThemeMode::from(appearance).is_dark() {
            Self::Dark
        } else {
            Self::Light
        }
    }
}

pub fn accent(index: u8, dark: bool) -> gpui_kit::Hsla {
    let pair = [
        (0x00ff_78b7, 0x00bf_116a),
        (0x00c8_a0ff, 0x0071_38ad),
        (0x0092_baff, 0x0027_5ea6),
        (0x0078_dbca, 0x0008_695f),
        (0x00ff_b589, 0x0094_460f),
        (0x00bf_c6d7, 0x0051_5d72),
    ];
    let (night, day) = pair.get(usize::from(index)).copied().unwrap_or(pair[0]);
    gpui_kit::rgb(if dark { night } else { day }).into()
}
pub fn reading_metrics(cx: &App) -> (gpui_kit::Pixels, f32) {
    let Some(global) = cx.try_global::<SettingsGlobal>() else {
        return (Theme::global(cx).font_size + px(2.), 1.5);
    };
    let t = &global.values.typography;
    (
        px(f32::from(t.message_size)),
        f32::from(t.leading_percent) / 100.,
    )
}
pub fn reading_font(cx: &App) -> SharedString {
    let Some(global) = cx.try_global::<SettingsGlobal>() else {
        return display_font(cx);
    };
    let choice = &global.values.typography.message_font;
    if let FontChoice::Family(name) = choice {
        name.clone().into()
    } else {
        display_font(cx)
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::TestAppContext;

    use super::*;

    #[gpui_kit::test]
    fn app_reduced_motion_takes_effect_and_restores_the_desktop_preference(cx: &TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
            for desktop_reduces in [false, true] {
                cx.set_reduce_motion(desktop_reduces);
                update(|settings| settings.reduce_motion = false, cx);
                assert_eq!(cx.reduce_motion(), desktop_reduces);

                update(|settings| settings.reduce_motion = true, cx);
                assert!(cx.reduce_motion());
                update(|settings| settings.reduce_motion = false, cx);
                assert_eq!(cx.reduce_motion(), desktop_reduces);
            }
        });
    }

    #[gpui_kit::test]
    fn app_override_survives_a_desktop_update_and_remembers_the_new_value(cx: &TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            init(cx);
            cx.set_reduce_motion(true);
            update(|settings| settings.reduce_motion = true, cx);
            cx.set_reduce_motion(false);
            sync_motion_preference(cx);
            assert!(cx.reduce_motion());

            update(|settings| settings.reduce_motion = false, cx);
            assert!(!cx.reduce_motion());
        });
    }
}
