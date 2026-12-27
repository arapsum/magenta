//! Appearance has a local preview. Rebase the changed fields on the latest
//! settings before saving, since onboarding and providers write independently.
use super::*;
use crate::components::{evidence::Connection, tabbable_button, visual};
use gpui_kit::base::ElementExt as _;
use gpui_kit::component::{Selectable as _, button::ButtonVariants as _};
use gpui_kit::{
    AnyElement, Pixels,
    component::{
        menu::{DropdownMenu as _, PopupMenuItem},
        scroll::ScrollableElement as _,
    },
};
use magenta_core::{AppearanceMode, FontChoice, TypographySettings};

pub(super) struct Draft {
    pub(super) original: AppSettings,
    pub(super) value: AppSettings,
}
impl Draft {
    pub(super) fn new(original: AppSettings) -> Self {
        Self {
            value: original.clone(),
            original,
        }
    }
    fn merge(&self, target: &mut AppSettings) {
        if self.original.appearance != self.value.appearance {
            target.appearance = self.value.appearance.clone();
        }
        if self.original.reduce_motion != self.value.reduce_motion {
            target.reduce_motion = self.value.reduce_motion;
        }
        macro_rules! merge_fields{($($field:ident),+)=>{$(if self.original.typography.$field!=self.value.typography.$field{
 target.typography.$field.clone_from(&self.value.typography.$field);
 })+}}
        merge_fields!(
            ui_font,
            ui_size,
            message_font,
            message_size,
            monospace_font,
            monospace_size,
            leading_percent,
            accent,
            math_font,
            inline_math_size,
            display_math_size
        );
    }
}
#[derive(Clone, Copy)]
enum Type {
    Interface,
    Messages,
    Code,
    Spacing,
}
impl Type {
    const fn label(self) -> &'static str {
        match self {
            Self::Interface => "Interface",
            Self::Messages => "Messages",
            Self::Code => "Code",
            Self::Spacing => "Line spacing",
        }
    }
    const fn fields(self, t: &mut TypographySettings) -> (&mut FontChoice, &mut u16) {
        match self {
            Self::Interface => (&mut t.ui_font, &mut t.ui_size),
            Self::Messages => (&mut t.message_font, &mut t.message_size),
            Self::Code => (&mut t.monospace_font, &mut t.monospace_size),
            Self::Spacing => (&mut t.message_font, &mut t.leading_percent),
        }
    }
}

impl SettingsWindow {
    pub(in crate::app) fn preview_settings(&self, cx: &App) -> AppSettings {
        let mut value = settings::current(cx);
        if let Some(draft) = &self.appearance_draft {
            draft.merge(&mut value);
        }
        value
    }
    fn commit_appearance(&mut self, cx: &mut Context<'_, Self>) {
        let Some(draft) = self.appearance_draft.take() else {
            return;
        };
        let saved = settings::update(|value| draft.merge(value), cx);
        self.persist(saved, cx);
        cx.emit(SettingsWindowEvent::TypographyChanged);
        cx.notify();
    }
    fn theme_controls(
        view: &Entity<Self>,
        edited: &AppSettings,
        cx: &App,
    ) -> (AnyElement, AnyElement) {
        let t = &edited.typography;
        let mut choices = h_flex()
            .p(px(4.))
            .gap(px(4.))
            .rounded(px(10.))
            .bg(cx.theme().tab_bar_segmented)
            .shadow(visual::inset(cx));
        for (mode, label) in [
            (AppearanceMode::System, "System"),
            (AppearanceMode::Light, "Light"),
            (AppearanceMode::Dark, "Dark"),
        ] {
            let entity = view.clone();
            let active = edited.appearance == mode;
            choices = choices.child(
                tabbable_button(
                    Button::new(label)
                        .ghost()
                        .flex_1()
                        .h(px(44.))
                        .label(label)
                        .toggled(active)
                        .when(active, |b| {
                            b.bg(cx.theme().sidebar_accent).icon(IconName::Check)
                        })
                        .on_click(move |_, _, cx| {
                            entity.update(cx, |s, cx| {
                                s.update_settings(|v| v.appearance = mode.clone(), cx);
                            });
                        }),
                    true,
                )
                .raised(active),
            );
        }
        let mut colors = h_flex()
            .gap(px(12.))
            .items_center()
            .flex_wrap()
            .child(div().flex_1().child("Accent"));
        for (i, name) in (0u8..6).zip(["Magenta", "Lilac", "Blue", "Mint", "Apricot", "Slate"]) {
            let entity = view.clone();
            colors = colors.child(tabbable_button(
                Button::new(("accent", usize::from(i)))
                    .ghost()
                    .size(px(30.))
                    .p_0()
                    .rounded_full()
                    .accessibility_label(name)
                    .toggled(t.accent == i)
                    .tooltip(name)
                    .bg(settings::accent(i, cx.theme().is_dark()))
                    .when(t.accent == i, |b| {
                        b.icon(IconName::Check)
                            .text_color(cx.theme().background)
                            .border_2()
                            .border_color(cx.theme().foreground)
                    })
                    .on_click(move |_, _, cx| {
                        entity.update(cx, |s, cx| {
                            s.update_settings(|v| v.typography.accent = i, cx);
                        });
                    }),
                true,
            ));
        }

        (choices.into_any_element(), colors.into_any_element())
    }

    fn studio_header(view: &Entity<Self>) -> AnyElement {
        let reset = view.clone();
        let head = h_flex()
            .items_center()
            .justify_between()
            .child(div().text_size(px(33.)).font_semibold().child("Appearance"))
            .child(tabbable_button(
                Button::new("reset-look")
                    .ghost()
                    .label("Reset to defaults")
                    .on_click(move |_, _, cx| {
                        reset.update(cx, |s, cx| {
                            s.update_settings(
                                |v| {
                                    v.appearance = AppearanceMode::default();
                                    v.reduce_motion = false;
                                    v.typography = TypographySettings::default();
                                },
                                cx,
                            );
                        });
                    }),
                true,
            ));

        head.into_any_element()
    }

    pub(in crate::app) fn studio(view: &Entity<Self>, width: Pixels, cx: &App) -> AnyElement {
        let state = view.read(cx);
        let edited = state.preview_settings(cx);
        let t = &edited.typography;
        let narrow = width < px(1010.);
        let head = Self::studio_header(view);
        let (choices, colors) = Self::theme_controls(view, &edited, cx);
        let reduce = view.clone();
        let link = Connection::default();
        let controls = v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(24.))
            .child(div().font_semibold().text_size(px(21.)).child("Theme"))
            .child(choices)
            .child(colors)
            .child(
                div()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .pt(px(30.))
                    .font_semibold()
                    .text_size(px(21.))
                    .child("Typography"),
            )
            .children(
                [Type::Interface, Type::Messages, Type::Code, Type::Spacing]
                    .map(|ty| Self::type_row(view, ty, t, width < px(568.), &link, cx)),
            )
            .child(tabbable_button(
                Button::new("studio-motion")
                    .ghost()
                    .selected(edited.reduce_motion)
                    .label(if edited.reduce_motion {
                        "Reduce motion · On"
                    } else {
                        "Reduce motion · Follow system"
                    })
                    .on_click(move |_, _, cx| {
                        reduce.update(cx, |s, cx| {
                            s.update_settings(|v| v.reduce_motion = !v.reduce_motion, cx);
                        });
                    }),
                true,
            ));
        let content = h_flex()
            .relative()
            .w_full()
            .items_start()
            .gap(px(if narrow { 32. } else { 64. }))
            .when(narrow, |v| v.flex_col().items_stretch())
            .child(controls)
            .child(Self::live_preview(
                &edited,
                &link,
                state.code_changed(t),
                cx,
            ))
            .when(!narrow, |v| v.child(link.paint(cx)));
        let retry = view.clone();
        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .text_size(px(16.))
            .child(
                v_flex()
                    .id("studio")
                    .min_h_0()
                    .flex_1()
                    .overflow_y_scrollbar()
                    .child(
                        v_flex()
                            .w_full()
                            .max_w(px(1280.))
                            .mx_auto()
                            .px(px(if narrow { 18. } else { 56. }))
                            .py(px(if narrow { 18. } else { 34. }))
                            .gap(px(42.))
                            .child(head)
                            .child(content),
                    ),
            )
            .when(state.unsaved, |v| {
                v.child(
                    h_flex()
                        .p(px(12.))
                        .gap(px(14.))
                        .child("Could not save settings. Your changes still apply here.")
                        .child(tabbable_button(
                            Button::new("studio-retry")
                                .label("Retry")
                                .on_click(move |_, _, cx| {
                                    retry.update(cx, |s, cx| s.persist(settings::current(cx), cx));
                                }),
                            true,
                        )),
                )
            })
            .child(Self::studio_footer(view, state, width, cx))
            .into_any_element()
    }

    fn font_list(
        view: &Entity<Self>,
        ty: Type,
        t: &TypographySettings,
        font: &FontChoice,
        cx: &App,
    ) -> AnyElement {
        let owner = view.clone();
        let label = ty.label();
        let family = if matches!(ty, Type::Messages) && *font == FontChoice::SystemUi {
            settings::preview_display_font(t, cx).to_string()
        } else {
            settings::resolve_font(font, cx).to_string()
        };
        let font_menu = Button::new(label)
            .ghost()
            .w_full()
            .justify_between()
            .min_w_0()
            .bg(cx.theme().button)
            .h(px(42.))
            .accessibility_label(format!("{label} font · {family}"))
            .child(div().min_w_0().truncate().child(family))
            .child(Icon::new(IconName::ChevronDown).small())
            .dropdown_menu(move |mut menu, window, cx| {
                menu = menu.scrollable(true);
                let default = if matches!(ty, Type::Code) {
                    FontChoice::SystemMonospace
                } else {
                    FontChoice::SystemUi
                };
                let fonts = std::iter::once(default).chain(
                    cx.text_system()
                        .all_font_names()
                        .into_iter()
                        .map(FontChoice::Family),
                );
                for choice in fonts {
                    menu = menu.item(PopupMenuItem::new(choice.label()).on_click(
                        window.listener_for(&owner, move |s, _, _, cx| {
                            s.update_settings(
                                |v| ty.fields(&mut v.typography).0.clone_from(&choice),
                                cx,
                            );
                        }),
                    ));
                }
                menu
            });

        font_menu.into_any_element()
    }

    fn code_changed(&self, t: &TypographySettings) -> bool {
        self.appearance_draft.as_ref().is_some_and(|draft| {
            let original = &draft.original.typography;
            original.monospace_font != t.monospace_font
                || original.monospace_size != t.monospace_size
        })
    }

    fn type_row(
        view: &Entity<Self>,
        ty: Type,
        t: &TypographySettings,
        stack: bool,
        link: &Connection,
        cx: &App,
    ) -> AnyElement {
        let mut copy = t.clone();
        let (font, size) = ty.fields(&mut copy);
        let spacing = matches!(ty, Type::Spacing);
        let value = *size;
        let label = ty.label();
        let step = |increase: bool| {
            let entity = view.clone();
            let id = format!("studio-{label}-{}", if increase { "up" } else { "down" });
            let (min, max, unit) = if spacing { (120, 200, 5) } else { (8, 72, 1) };
            let enabled = if increase { value < max } else { value > min };
            let b = Button::new(gpui_kit::SharedString::from(id.clone()))
                .debug_selector(move || id)
                .ghost()
                .disabled(!enabled)
                .accessibility_label(format!(
                    "{} {label}",
                    if increase { "Increase" } else { "Decrease" }
                ))
                .label(if increase { "+" } else { "−" })
                .on_click(move |_, _, cx| {
                    entity.update(cx, |s, cx| {
                        s.update_settings(
                            |v| {
                                let (_, n) = ty.fields(&mut v.typography);
                                *n = if increase {
                                    n.saturating_add(unit)
                                } else {
                                    n.saturating_sub(unit)
                                }
                                .clamp(min, max);
                            },
                            cx,
                        );
                    });
                });
            tabbable_button(b, enabled)
        };
        let font_menu = Self::font_list(view, ty, t, font, cx);
        let start = link.from.clone();
        let field = h_flex()
            .flex_1()
            .min_w_0()
            .gap(px(14.))
            .items_center()
            .when(!spacing, |v| {
                v.child(div().flex_1().min_w_0().child(font_menu))
            })
            .when(spacing, |v| {
                v.child(
                    div()
                        .flex_1()
                        .text_color(cx.theme().muted_foreground)
                        .child("Message line height"),
                )
            })
            .child(
                h_flex()
                    .items_center()
                    .w(px(146.))
                    .justify_between()
                    .h(px(42.))
                    .rounded(px(9.))
                    .when(
                        matches!(ty, Type::Code) && view.read(cx).code_changed(t),
                        |v| {
                            v.border_1()
                                .border_color(cx.theme().magenta.opacity(0.56))
                                .on_prepaint(move |mut b, _, _| {
                                    b.size.width -= px(16.);
                                    start.set(Some(b));
                                })
                        },
                    )
                    .bg(cx.theme().button)
                    .gap(px(8.))
                    .child(step(false))
                    .child(if spacing {
                        format!("{:.2}×", f32::from(value) / 100.)
                    } else {
                        format!("{value} px")
                    })
                    .child(step(true)),
            );
        h_flex()
            .w_full()
            .gap(px(10.))
            .items_center()
            .when(stack, |v| v.flex_col().items_stretch())
            .child(div().w(px(118.)).child(label))
            .child(field)
            .into_any_element()
    }

    fn live_preview(
        value: &AppSettings,
        link: &Connection,
        highlight: bool,
        cx: &App,
    ) -> AnyElement {
        let t = &value.typography;
        let dark = match value.appearance {
            AppearanceMode::Dark => true,
            AppearanceMode::Light => false,
            AppearanceMode::System => {
                gpui_kit::component::ThemeMode::from(cx.window_appearance()).is_dark()
            }
        };
        let color = |a, b| gpui_kit::Hsla::from(gpui_kit::rgb(if dark { a } else { b }));
        let accent = settings::accent(t.accent, dark);
        let size = px(f32::from(t.message_size));
        let mono = px(f32::from(t.monospace_size));
        let example = [
            "let mut names = vec![\"Ada\"];",
            "let first = &names[0];",
            "println!(\"{first}\");",
            "names.push(\"Lin\");",
        ];
        let reading = settings::preview_display_font(t, cx);
        let end = link.to.clone();
        let paint = |line: &str| {
            let mut spans = Vec::new();
            for (word, ink) in [
                ("let", color(0x00e2_b1ff, 0x0092_238f)),
                ("mut", color(0x00e2_b1ff, 0x0092_238f)),
                ("println!", accent),
                ("push", color(0x0097_cfff, 0x0007_58c6)),
                ("vec!", accent),
                ("\"Ada\"", color(0x0098_dbc2, 0x000b_5949)),
                ("\"Lin\"", color(0x0098_dbc2, 0x000b_5949)),
            ] {
                if let Some(i) = line.find(word) {
                    spans.push((
                        i..i + word.len(),
                        gpui_kit::HighlightStyle {
                            color: Some(ink),
                            ..Default::default()
                        },
                    ));
                }
            }
            spans.sort_by_key(|s| s.0.start);
            gpui_kit::StyledText::new(line.to_owned()).with_highlights(spans)
        };
        visual::decision(cx).flex_1().min_w_0().bg(color(0x0023_2630,0x00ff_ffff)).text_color(color(0x00f3_f3f5,0x001b_2030))
 .font_family(settings::resolve_font(&t.ui_font,cx)).text_size(px(f32::from(t.ui_size)))
 .child(div().p(px(28.)).font_semibold().border_b_1().border_color(cx.theme().border).child("Live preview"))
 .child(v_flex().p(px(28.)).gap(px(26.))
 .child(h_flex().items_center().gap(px(14.)).child(div().text_color(accent).child(visual::brand_mark(24.))).child("Magenta"))
 .child(div().font_family(reading.clone()).font_semibold().text_size(size*1.38).child("Keeping a reference"))
 .child(div().font_family(reading).text_size(size).line_height(size*(f32::from(t.leading_percent)/100.)).child("Borrow the first name, print it, then add a new name. The reference ends after the last use of first."))
 .child(v_flex().bg(color(0x0012_1419,0x00f6_f8fb)).rounded(px(12.)).overflow_hidden()
 .child(h_flex().justify_between().p(px(16.)).child("Rust").child(div().text_color(accent).child(format!("{} px",t.monospace_size))))
 .child(v_flex().id("studio-code").py(px(16.)).min_w_0().overflow_x_scrollbar()
 .font_family(settings::resolve_font(&t.monospace_font,cx)).text_size(mono).line_height((mono*1.55).round())
 .children(example.into_iter().enumerate().map(|(i,line)|div().min_w_full().whitespace_nowrap().px(px(18.)).when(i==2&&highlight,|v|{let target=end.clone();v.bg(accent.opacity(0.16)).on_prepaint(move|b,_,_|target.set(Some(b)))}).child(paint(&format!("{}   {line}",i+1))))))))
 .into_any_element()
    }

    pub(super) fn studio_footer(
        view: &Entity<Self>,
        state: &Self,
        width: Pixels,
        cx: &App,
    ) -> AnyElement {
        let active = state.appearance_draft.is_some();
        let compact = width < px(670.);
        let revert = view.clone();
        let save = view.clone();
        let text = state.appearance_draft.as_ref().map_or_else(
            || {
                if state.save_task.is_some() {
                    "Saving…".into()
                } else {
                    "No pending edits".into()
                }
            },
            |d| {
                let from = d.original.typography.monospace_size;
                let to = d.value.typography.monospace_size;
                let mut other = d.value.clone();
                other.typography.monospace_size = from;
                if compact {
                    "Unsaved".into()
                } else if from == to || other != d.original {
                    "Unsaved changes".into()
                } else {
                    format!("Unsaved change       Code size     {from} px   →   {to} px")
                }
            },
        );
        h_flex()
            .flex_none()
            .items_center()
            .gap(px(16.))
            .px(px(if compact { 12. } else { 48. }))
            .py(px(18.))
            .bg(cx.theme().sidebar)
            .border_t_1()
            .border_color(cx.theme().border)
            .when(width >= px(1250.), |v| v.h(px(126.)))
            .child(div().flex_1().min_w_0().truncate().child(text))
            .child(tabbable_button(
                Button::new("studio-revert")
                    .debug_selector(|| "studio-revert".into())
                    .ghost()
                    .disabled(!active)
                    .label("Revert")
                    .on_click(move |_, _, cx| {
                        revert.update(cx, |s, cx| {
                            s.appearance_draft = None;
                            cx.notify();
                        });
                    }),
                active,
            ))
            .child(
                tabbable_button(
                    Button::new("studio-save")
                        .debug_selector(|| "studio-save".into())
                        .primary()
                        .disabled(!active)
                        .label(if compact { "Save" } else { "Save changes" })
                        .when(!compact, |v| v.w(px(216.)))
                        .h(px(46.))
                        .on_click(move |_, _, cx| save.update(cx, Self::commit_appearance)),
                    active,
                )
                .raised(active),
            )
            .into_any_element()
    }
}
