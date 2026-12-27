use super::*;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};

#[derive(Clone, Copy)]
pub(super) struct File<'a> {
    pub path: &'a str,
    pub raw: &'a str,
    pub diff: &'a Projection,
    pub hunk: usize,
    pub paths: &'a [String],
}
impl MainView {
    pub(super) fn patch_page(
        &self,
        run: &ResponseRun,
        file: File<'_>,
        link: &Connection,
        width: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let id = run.assistant_id();
        v_flex()
            .size_full()
            .min_h_0()
            .bg(cx.theme().background)
            .child(self.patch_toolbar(id, file, width, cx))
            .child(self.patch_rows(id, file, link, cx))
            .child(self.test_output(run, file, cx))
            .into_any_element()
    }
    fn patch_rows(&self, id: MessageId, file: File<'_>, link: &Connection, cx: &App) -> AnyElement {
        let File {
            raw, diff, hunk, ..
        } = file;
        let selected = diff.anchor(hunk);
        let size = cx.theme().mono_font_size;
        let clip = link.clip.clone();
        let line_height = size * 1.57;
        let rows = diff.lines.iter().enumerate().map(|(i, l)| {
            let text = &raw[l.text.clone()];
            let theme = cx.theme();
            let change = if l.old.is_none() {
                Some((theme.success, "+", tone(cx, 0x0016_352e, 0x00dc_f5e9)))
            } else if l.new.is_none() {
                Some((theme.danger, "-", tone(cx, 0x0038_242c, 0x00ff_e6eb)))
            } else {
                None
            };
            let from = link.from.clone();
            let gutter = |n: Option<usize>| {
                div()
                    .w(px(34.))
                    .text_right()
                    .flex_none()
                    .child(n.map(|v| v.to_string()).unwrap_or_default())
            };
            h_flex()
                .flex_none()
                .w_full()
                .min_h(line_height)
                .items_start()
                .border_l_4()
                .border_color(theme.transparent)
                .when_some(change, |v, (ink, _, bg)| v.bg(bg).border_color(ink))
                .child(
                    h_flex()
                        .pr(px(11.))
                        .h(line_height)
                        .items_start()
                        .border_r_1()
                        .border_color(theme.border)
                        .text_size(size - px(2.5))
                        .text_color(change.map_or(theme.muted_foreground, |c| c.0))
                        .child(gutter(l.old))
                        .child(gutter(l.new)),
                )
                .child(
                    div()
                        .w(px(30.))
                        .flex_none()
                        .text_center()
                        .text_color(change.map_or(theme.foreground, |c| c.0))
                        .child(change.map_or("", |c| c.1)),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_initial()
                        .mr(px(30.))
                        .whitespace_normal()
                        .when(selected == Some(i), |v| {
                            v.on_prepaint(move |bounds, _, _| from.set(Some(bounds)))
                        })
                        .child(tokens(text, diff.previous_text(i, raw), cx)),
                )
        });
        let ring = cx.theme().ring;
        let scroll = diff.scroll.clone();
        let focused = self
            .dock
            .review
            .diff_focus
            .as_ref()
            .filter(|_| self.dock.review.focused == Some(id));
        v_flex()
            .id(("review-lines", id.0))
            .debug_selector(|| "review-lines".into())
            .flex_1()
            .w_full()
            .min_h_0()
            .overflow_scroll()
            .track_scroll(&diff.scroll)
            .border_1()
            .border_color(cx.theme().transparent)
            .focusable()
            .tab_stop(true)
            .when_some(focused, gpui_kit::InteractiveElement::track_focus)
            .aria_label("Proposed changes")
            .focus_visible(move |s| s.border_color(ring))
            .on_key_down(move |event, _, cx| visual::page_scroll(event, &scroll, cx))
            .on_prepaint(move |bounds, _, _| clip.set(Some(bounds)))
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(size)
            .line_height(line_height)
            .py(px(16.))
            .children(rows)
            .into_any_element()
    }

    fn patch_picker(id: MessageId, paths: &[String], cx: &Context<'_, Self>) -> AnyElement {
        let caption = if paths.len() == 1 {
            "1 file changed".to_owned()
        } else {
            format!("{} files changed", paths.len())
        };
        let files = paths.to_vec();
        let view = cx.entity();
        let picker = Button::new("review-files")
            .ghost()
            .label(caption)
            .icon(Icon::new(Glyph::List))
            .dropdown_menu(move |mut menu, window, _| {
                for file in &files {
                    let file = file.clone();
                    menu = menu.item(PopupMenuItem::new(file.clone()).on_click(
                        window.listener_for(&view, move |m, _, w, cx| {
                            if m.tab
                                .id
                                .and_then(|t| m.response_runs.run_for_conversation(t))
                                .is_none_or(|r| r.assistant_id() != id)
                            {
                                return;
                            }
                            if let Some(bench) = &m.tab.workbench
                                && bench.update(cx, |b, cx| b.choose_proposal(id, &file, cx))
                            {
                                cx.notify();
                            } else {
                                m.preview_workspace_change(id, file.clone(), w, cx);
                            }
                        }),
                    ));
                }
                menu
            });
        picker.into_any_element()
    }

    fn review_branch(&self, cx: &App) -> Option<AnyElement> {
        let branch = self.tab.workbench.as_ref()?.read(cx).project_git()?.1?;
        Some(
            div()
                .min_w_0()
                .max_w(px(178.))
                .truncate()
                .text_size(px(14.))
                .text_color(cx.theme().muted_foreground)
                .child(branch)
                .into_any_element(),
        )
    }

    fn patch_toolbar(
        &self,
        id: MessageId,
        file: File<'_>,
        width: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let File {
            path, diff, paths, ..
        } = file;
        let picker = Self::patch_picker(id, paths, cx);
        let focused = self.focused_review(cx);
        h_flex()
            .h(px(56.))
            .w_full()
            .flex_none()
            .gap(px(14.))
            .items_center()
            .px(px(16.))
            .bg(cx.theme().secondary)
            .when(focused, |r| {
                r.child(tabbable_button(
                    Button::new("review-return")
                        .debug_selector(|| "review-return".into())
                        .ghost()
                        .icon(Icon::new(Glyph::ArrowLeft))
                        .label("Back to chat")
                        .on_click(cx.listener(move |m, _, w, cx| m.focus_change(id, false, w, cx))),
                    true,
                ))
            })
            .when(paths.len() > 1, |v| v.child(picker))
            .child(
                h_flex()
                    .min_w_0()
                    .h_full()
                    .px(px(22.))
                    .gap(px(14.))
                    .items_center()
                    .border_t_2()
                    .border_color(cx.theme().magenta)
                    .font_family(cx.theme().mono_font_family.clone())
                    .font_semibold()
                    .text_size(px(16.))
                    .bg(cx.theme().background)
                    .child(Icon::new(Glyph::Braces).text_color(cx.theme().yellow))
                    .child(div().min_w_0().truncate().child(path.to_owned()))
                    .child(
                        div()
                            .text_color(cx.theme().success)
                            .child(format!("+{}", diff.additions)),
                    )
                    .child(
                        div()
                            .text_color(cx.theme().danger)
                            .child(format!("-{}", diff.deletions)),
                    ),
            )
            .child(div().flex_1())
            .when(!focused && width >= px(700.) && paths.len() == 1, |v| {
                v.children(self.review_branch(cx))
            })
            .when(width >= px(930.), |v| {
                v.child(Icon::new(Glyph::Lock).text_color(cx.theme().muted_foreground))
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(cx.theme().muted_foreground)
                            .child("Read-only"),
                    )
            })
            .child(tabbable_button(
                Button::new("review-raw")
                    .ghost()
                    .label("Open patch")
                    .icon(Icon::new(Glyph::ArrowUpRight))
                    .tooltip("Open the original patch in the workbench")
                    .on_click(cx.listener(move |m, _, _, cx| {
                        m.dock.review.raw = Some(id);
                        cx.notify();
                    })),
                true,
            ))
            .when(!focused, |v| {
                v.child(tabbable_button(
                    Button::new("workbench-expand")
                        .debug_selector(|| "workbench-expand".into())
                        .ghost()
                        .icon(Icon::new(Glyph::Maximize2))
                        .accessibility_label("Expand code view")
                        .tooltip("Expand code view")
                        .on_click(cx.listener(move |m, _, w, cx| {
                            m.focus_change(id, true, w, cx);
                        })),
                    true,
                ))
            })
            .into_any_element()
    }
    fn test_output(&self, run: &ResponseRun, file: File<'_>, cx: &Context<'_, Self>) -> AnyElement {
        let id = run.assistant_id();
        let show_all = self.dock.review.tests == Some(id);
        let visible = self.focused_review(cx) || show_all;
        let data = self.dock.review.results.as_ref().filter(|result| {
            result.message == id
                && file.paths.len() == 1
                && file.path == result.path
                && file.raw == result.patch
                && !result.tests.is_empty()
        });
        let Some(data) = data else {
            return div()
                .flex_none()
                .w_full()
                .p(px(18.))
                .border_t_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().sidebar)
                .text_color(cx.theme().muted_foreground)
                .child("No test results reported for this proposal.")
                .into_any_element();
        };
        let passed = data.tests.iter().filter(|e| e.passed).count();
        let failed = data.tests.len() - passed;
        let title = if failed == 0 {
            format!("{passed} tests passed")
        } else {
            format!("{passed} passed · {failed} failed")
        };
        v_flex()
            .flex_none()
            .bg(cx.theme().sidebar)
            .h(px(if show_all {
                240.
            } else if visible {
                203.
            } else {
                52.
            }))
            .border_t_1()
            .border_color(cx.theme().border)
            .px(px(16.))
            .pb(px(14.))
            .child(
                h_flex()
                    .flex_none()
                    .h(px(49.))
                    .px(px(12.))
                    .items_center()
                    .gap(px(16.))
                    .child(
                        Icon::new(if failed == 0 {
                            IconName::CircleCheck
                        } else {
                            IconName::CircleX
                        })
                        .text_color(if failed == 0 {
                            cx.theme().success
                        } else {
                            cx.theme().danger
                        }),
                    )
                    .child(
                        div()
                            .text_color(if failed == 0 {
                                cx.theme().success
                            } else {
                                cx.theme().danger
                            })
                            .font_semibold()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(14.))
                            .text_color(cx.theme().muted_foreground)
                            .child("Related tests"),
                    )
                    .child(div().flex_1())
                    .when(!visible || data.tests.len() > 3 || show_all, |v| {
                        v.child(tabbable_button(
                            Button::new("review-all-tests")
                                .ghost()
                                .label(if show_all {
                                    "Collapse tests"
                                } else {
                                    "View all tests"
                                })
                                .icon(IconName::ChevronRight)
                                .on_click(cx.listener(move |m, _, _, cx| {
                                    m.dock.review.tests = (!show_all).then_some(id);
                                    cx.notify();
                                })),
                            true,
                        ))
                    }),
            )
            .when(visible, |v| v.child(Self::test_list(data, show_all, cx)))
            .into_any_element()
    }

    fn test_list(data: &Results, show_all: bool, cx: &App) -> AnyElement {
        v_flex()
            .id("proposal-test-log")
            .min_h_0()
            .flex_1()
            .overflow_y_scroll()
            .bg(cx.theme().tab_bar_segmented)
            .rounded(px(10.))
            .shadow(visual::inset(cx))
            .px(px(12.))
            .children(
                data.tests
                    .iter()
                    .take(if show_all { usize::MAX } else { 3 })
                    .map(|r| {
                        h_flex()
                            .w_full()
                            .gap(px(14.))
                            .h(px(42.))
                            .flex_none()
                            .border_b_1()
                            .border_color(cx.theme().border)
                            .items_center()
                            .text_size(px(15.))
                            .child(
                                Icon::new(if r.passed {
                                    IconName::Check
                                } else {
                                    IconName::CircleX
                                })
                                .text_color(if r.passed {
                                    cx.theme().success
                                } else {
                                    cx.theme().danger
                                }),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .child(r.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .font_family(cx.theme().mono_font_family.clone())
                                    .text_color(cx.theme().muted_foreground)
                                    .child(r.input.clone()),
                            )
                            .child(Icon::new(IconName::ArrowRight))
                            .child(div().flex_1().min_w_0().truncate().child(r.output.clone()))
                    }),
            )
            .into_any_element()
    }
}

// Only a trusted runner may supply results for an exact proposal.
// Assistant text, command output and earlier partial edits are not evidence.
pub(in crate::app) struct Results {
    pub message: MessageId,
    pub path: String,
    pub patch: String,
    pub tests: Vec<Test>,
}
pub(in crate::app) struct Test {
    pub name: String,
    pub input: String,
    pub output: String,
    pub passed: bool,
}

fn tone(cx: &App, dark: u32, light: u32) -> gpui_kit::Hsla {
    gpui_kit::rgb(if cx.theme().is_dark() { dark } else { light }).into()
}

fn tokens(s: &str, previous: Option<&str>, cx: &App) -> StyledText {
    let mut spans = Vec::new();

    let mut chars = s.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        let ink = if ch == '"' {
            for (j, c) in chars.by_ref() {
                if c == '"' && s.as_bytes()[j - 1] != b'\\' {
                    break;
                }
            }
            cx.theme().green
        } else if ch.is_alphabetic() || ch == '_' {
            while chars
                .next_if(|(_, c)| c.is_alphanumeric() || *c == '_')
                .is_some()
            {}
            let end = chars.peek().map_or(s.len(), |c| c.0);
            let word = &s[start..end];
            if matches!(
                word,
                "let"
                    | "fn"
                    | "else"
                    | "if"
                    | "for"
                    | "in"
                    | "continue"
                    | "pub"
                    | "mut"
                    | "return"
                    | "match"
                    | "const"
                    | "async"
            ) {
                tone(cx, 0x00e2_b1ff, 0x0092_238f)
            } else if ch.is_uppercase() {
                cx.theme().cyan
            } else if s[end..].starts_with(['(', '!']) {
                tone(cx, 0x0097_cfff, 0x0007_58c6)
            } else {
                continue;
            }
        } else {
            continue;
        };
        let i = chars.peek().map_or(s.len(), |c| c.0);
        let new_literal = ch == '"' && previous.is_some_and(|old| !old.contains(&s[start..i]));
        spans.push((
            start..i,
            HighlightStyle {
                color: Some(if new_literal && !cx.theme().is_dark() {
                    gpui_kit::rgb(0x0000_3d31).into()
                } else {
                    ink
                }),
                background_color: new_literal.then(|| cx.theme().success.opacity(0.22)),
                ..Default::default()
            },
        ));
    }
    StyledText::new(s.to_owned()).with_highlights(spans)
}
