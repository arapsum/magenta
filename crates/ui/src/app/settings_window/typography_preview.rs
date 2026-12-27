use gpui_kit::component::{
    ActiveTheme as _, StyledExt as _, h_flex, scroll::ScrollableElement as _, setting::SettingItem,
    v_flex,
};
use gpui_kit::{
    App, Div, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Styled as _,
    StyledText, div, px, relative,
};

pub(super) fn item(view: gpui_kit::Entity<super::SettingsWindow>) -> SettingItem {
    SettingItem::render(move |_, _, cx| {
        typography_samples(&view.read(cx).preview_settings(cx).typography, cx)
    })
    .keywords([
        "Typography",
        "UI font size",
        "Monospace font size",
        "Interface",
        "Code",
    ])
}

fn typography_samples(t: &magenta_core::TypographySettings, cx: &App) -> Div {
    let theme = cx.theme();
    let ui_sample = v_flex()
        .id("settings-ui-font-sample")
        .debug_selector(|| "settings-ui-font-sample".into())
        .gap(px(3.))
        .font_family(crate::settings::resolve_font(&t.ui_font, cx))
        .text_size(px(f32::from(t.ui_size)))
        .line_height(relative(1.35))
        .child(div().font_semibold().child("New chat"))
        .child(
            div()
                .text_color(theme.secondary_foreground)
                .child("Start with a question."),
        );

    h_flex()
        .w_full()
        .items_stretch()
        .flex_wrap()
        .gap(px(10.))
        .child(sample_card(
            "Interface",
            px(f32::from(t.ui_size)),
            ui_sample,
            cx,
        ))
        .child(sample_card(
            "Code",
            px(f32::from(t.monospace_size)),
            code_sample(t, cx),
            cx,
        ))
}

fn sample_card(label: &'static str, size: Pixels, sample: impl IntoElement, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .flex_grow_1()
        .flex_basis((size * 11.).max(px(168.)))
        .min_w_0()
        .rounded(px(10.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .p(px(12.))
        .gap(px(8.))
        .child(
            h_flex()
                .justify_between()
                .gap(px(4.))
                .text_size(px(11.))
                .line_height(px(15.))
                .text_color(theme.muted_foreground)
                .child(div().font_medium().child(label))
                .child(div().child(format!("{} px", f32::from(size)))),
        )
        .child(sample)
}

fn code_sample(t: &magenta_core::TypographySettings, cx: &App) -> impl IntoElement + use<> {
    const EXAMPLE: &str = "let port = 8080;\nserve(port);";
    let theme = cx.theme();
    let line_height = (px(f32::from(t.monospace_size)) * 1.4).round();
    let syntax = &theme.highlight_theme.style.syntax;
    let highlights = [
        ("let", "keyword"),
        ("8080", "number"),
        ("serve", "function"),
    ]
    .into_iter()
    .filter_map(|(token, kind)| {
        let start = EXAMPLE.find(token)?;
        Some((start..start + token.len(), syntax.style(kind)?))
    });
    div()
        .id("settings-monospace-font-sample")
        .debug_selector(|| "settings-monospace-font-sample".into())
        .min_w_0()
        .h(line_height * 2.)
        .overflow_x_scrollbar()
        .whitespace_nowrap()
        .font_family(crate::settings::resolve_font(&t.monospace_font, cx))
        .text_size(px(f32::from(t.monospace_size)))
        .line_height(line_height)
        .child(StyledText::new(EXAMPLE).with_highlights(highlights))
}
