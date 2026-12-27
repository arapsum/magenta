use gpui_kit::TestAppContext;

use super::*;

#[gpui_kit::test]
fn unknown_theme_is_reported_without_changing_the_active_theme(cx: &TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        let outcome = init(cx);
        assert!(matches!(
            outcome,
            ThemeInitOutcome::Applied(BuiltInTheme::Dark)
        ));

        let before = Theme::global(cx).mode;
        let error = apply_named("Theme That Does Not Exist", cx).unwrap_err();

        assert!(matches!(error, MagentaError::ThemeNotFound { .. }));
        assert_eq!(Theme::global(cx).mode, before);
    });
}

#[gpui_kit::test]
fn bundled_themes_toggle_successfully(cx: &TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        assert!(matches!(
            init(cx),
            ThemeInitOutcome::Applied(BuiltInTheme::Dark)
        ));
        assert!(Theme::global(cx).is_dark());

        assert_eq!(toggle(cx).unwrap(), BuiltInTheme::Light);
        assert!(!Theme::global(cx).is_dark());
        assert_eq!(toggle(cx).unwrap(), BuiltInTheme::Dark);
        assert!(Theme::global(cx).is_dark());
    });
}

#[gpui_kit::test]
fn malformed_bundled_theme_falls_back_to_default_dark(cx: &TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);

        let outcome = init_from_str("{ definitely not valid json", cx);

        assert!(matches!(
            outcome,
            ThemeInitOutcome::Fallback {
                requested: BuiltInTheme::Dark,
                error: MagentaError::ThemeLoad { .. }
            }
        ));
        assert!(Theme::global(cx).is_dark());
    });
}

#[gpui_kit::test]
fn missing_magenta_dark_falls_back_without_panicking(cx: &TestAppContext) {
    cx.update(|cx| {
        gpui_kit::init(cx);

        let outcome = init_from_str(r#"{"name":"Empty","themes":[]}"#, cx);

        assert!(matches!(
            outcome,
            ThemeInitOutcome::Fallback {
                requested: BuiltInTheme::Dark,
                error: MagentaError::ThemeNotFound { .. }
            }
        ));
        assert!(Theme::global(cx).is_dark());
    });
}

fn luminance(color: gpui_kit::Hsla) -> f32 {
    let rgb = color.to_rgb();
    let linear = |value: f32| {
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126_f32.mul_add(
        linear(rgb.r),
        0.7152_f32.mul_add(linear(rgb.g), 0.0722 * linear(rgb.b)),
    )
}

fn contrast(a: gpui_kit::Hsla, b: gpui_kit::Hsla) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

#[gpui_kit::test]
fn bundled_surfaces_keep_reading_and_focus_contrast(cx: &TestAppContext) {
    use crate::components::visual::{SurfaceLevel, surface};

    cx.update(|cx| {
        gpui_kit::init(cx);
        init(cx);
        for mode in [BuiltInTheme::Dark, BuiltInTheme::Light] {
            apply(mode, cx).unwrap();
            let theme = Theme::global(cx);
            for level in [
                SurfaceLevel::Base,
                SurfaceLevel::Editor,
                SurfaceLevel::Recessed,
                SurfaceLevel::Navigation,
                SurfaceLevel::Raised,
                SurfaceLevel::Composer,
                SurfaceLevel::Floating,
            ] {
                let fill = surface(level, cx);
                for ink in [theme.foreground, theme.muted_foreground] {
                    assert!(contrast(ink, fill) >= 4.5, "{mode:?} {level:?} {ink:?}");
                }
                assert!(contrast(theme.ring, fill) >= 3., "{mode:?} {level:?}");
                for thumb in [theme.scrollbar_thumb, theme.scrollbar_thumb_hover] {
                    assert!(
                        contrast(fill.blend(thumb), fill) >= 3.,
                        "{mode:?} {level:?} scrollbar"
                    );
                }
                // GPUI Kit paints the outer focus ring at half opacity. A ghost
                // button has no solid border to supplement that band.
                let band = fill.blend(theme.ring.opacity(0.5));
                assert!(
                    contrast(band, fill) >= 3.,
                    "{mode:?} {level:?} outer focus ring"
                );
            }
            for fill in [theme.primary, theme.primary_hover, theme.primary_active] {
                assert!(
                    contrast(theme.primary_foreground, fill) >= 4.5,
                    "{mode:?} {fill:?}"
                );
            }
            assert!(contrast(theme.sidebar_accent_foreground, theme.sidebar_accent) >= 4.5);
            assert!(contrast(theme.tab_active_foreground, theme.tab_active) >= 4.5);
            assert!(contrast(theme.magenta, theme.sidebar_accent) >= 3.);
            assert_ne!(theme.background, theme.sidebar);
            assert_ne!(theme.title_bar, theme.tab_active);
            assert_ne!(theme.group_box, theme.secondary);
            if theme.is_dark() {
                let layers = [
                    theme.background,
                    theme.title_bar,
                    theme.sidebar,
                    theme.secondary,
                    theme.group_box,
                    theme.popover,
                    theme.tab_active,
                ];
                assert!(
                    layers
                        .windows(2)
                        .all(|pair| luminance(pair[0]) < luminance(pair[1]))
                );
            }
        }
    });
}
