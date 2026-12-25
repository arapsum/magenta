use super::*;
use crate::components::visual::FloatingSurface as _;
use gpui_kit::assets::IconName as LibraryIcon;
use gpui_kit::component::Disableable as _;

const SAMPLE_NAME: &str = "Explain a topic";
const SAMPLE_BODY: &str = "Explain {{topic}} to {{audience}}.\n\nUse one concrete example and end with a question about {{topic}}.";

impl Render for PromptLibrary {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let theme = cx.theme();
        let compact = window.viewport_size().width < px(480.);
        let dialog = v_flex()
            .id("prompt-library")
            .debug_selector(|| "prompt-library".into())
            .key_context("PromptLibrary")
            .track_focus(&self.focus)
            .role(if self.embedded {
                Role::Group
            } else {
                Role::Dialog
            })
            .aria_label("Prompt library")
            .on_action(cx.listener(|library, action: &PromptAction, window, cx| {
                library.on_action(*action, window, cx);
            }))
            .w_full()
            .max_w(px(if self.embedded { 860. } else { 580. }))
            .h_full()
            .when(!self.embedded, |v| v.max_h(px(502.)))
            .min_w_0()
            .min_h_0()
            .when(!self.embedded, |v| v.floating_panel(cx))
            .overflow_hidden()
            .text_size(px(13.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.header(compact, cx))
            .when_some(self.error.as_ref(), |dialog, error| {
                dialog.child(
                    div()
                        .id("library-error")
                        .debug_selector(|| "library-error".into())
                        .role(Role::Alert)
                        .px(px(18.))
                        .py(px(9.))
                        .text_color(theme.danger)
                        .bg(theme.danger.opacity(0.07))
                        .child(error.clone()),
                )
            })
            .when_some(
                self.notice
                    .as_ref()
                    .filter(|_| matches!(self.screen, Screen::Browse)),
                |dialog, notice| {
                    dialog.child(
                        div()
                            .id("library-notice")
                            .debug_selector(|| "library-notice".into())
                            .role(Role::Status)
                            .px(px(18.))
                            .py(px(6.))
                            .text_color(theme.muted_foreground)
                            .child(notice.clone()),
                    )
                },
            )
            .child(match &self.screen {
                Screen::Loading => centered("Opening prompt library…"),
                Screen::Failed => Self::failed(cx),
                Screen::Browse => self.browser(compact, cx),
                Screen::ReviewTask(preview, scope) => self.review_task_panel(preview, *scope, cx),
                Screen::ReviewImport(review) => self.import_panel(review, cx),
                Screen::Preview(preview) => self.preview_panel(preview, compact, cx),
                Screen::Edit(editor) => self.editor(editor, cx),
                Screen::Delete(preview) => self.confirm_delete(preview.index, cx),
            });
        if self.embedded {
            return div()
                .flex()
                .size_full()
                .min_h_0()
                .justify_center()
                .child(dialog)
                .into_any_element();
        }
        div()
            .id("prompt-library-overlay")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .p(px(12.))
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|library, _, _, cx| {
                    if library.task.is_none()
                        && matches!(library.screen, Screen::Browse | Screen::Failed)
                    {
                        cx.emit(LibraryEvent::Dismiss);
                    }
                }),
            )
            .child(dialog.focus_trap("prompt-library-focus", &self.focus))
            .into_any_element()
    }
}

fn centered(label: &'static str) -> AnyElement {
    div()
        .flex()
        .flex_1()
        .justify_center()
        .items_center()
        .child(label)
        .into_any_element()
}

pub(super) fn button(id: &'static str, label: &'static str) -> Button {
    Button::new(id)
        .label(label)
        .debug_selector(move || id.into())
        .accessibility_id(id)
        .accessibility_label(label)
}

fn icon_button(id: &'static str, label: &'static str, icon: Icon) -> Button {
    Button::new(id)
        .ghost()
        .small()
        .icon(icon)
        .tooltip(label)
        .debug_selector(move || id.into())
        .accessibility_id(id)
        .accessibility_label(label)
}

impl PromptLibrary {
    fn header(&self, compact: bool, cx: &Context<'_, Self>) -> AnyElement {
        let title = match &self.screen {
            Screen::ReviewImport(_) => "Review import",
            Screen::Edit(editor) if editor.replacing.is_some() => "Edit prompt",
            Screen::Edit(_) => "New prompt",
            Screen::Preview(preview) => &self.prompts[preview.index].name,
            Screen::Delete(_) => "Delete prompt?",
            Screen::ReviewTask(..) => "Review task",
            _ => "Prompt library",
        };
        let preview = matches!(self.screen, Screen::Preview(_));
        let can_close = self.task.is_none()
            && matches!(
                self.screen,
                Screen::Browse | Screen::Preview(_) | Screen::Failed
            );
        h_flex()
            .flex_none()
            .w_full()
            .min_w_0()
            .gap(px(6.))
            .px(px(if compact { 12. } else { 18. }))
            .h(px(58.))
            .panel_header(cx)
            .when(preview, |row| {
                row.child(
                    icon_button(
                        "library-back",
                        "Back to prompts",
                        Icon::new(IconName::ArrowLeft),
                    )
                    .on_click(cx.listener(|library, _, window, cx| library.back(window, cx))),
                )
            })
            .when(!preview, |row| {
                row.child(
                    Icon::new(IconName::BookOpen)
                        .small()
                        .text_color(cx.theme().magenta),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_ellipsis()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_size(px(16.))
                    .font_semibold()
                    .child(title.to_owned()),
            )
            .when(matches!(self.screen, Screen::Browse), |row| {
                row.child(
                    button("library-new", if compact { "New" } else { "New prompt" })
                        .small()
                        .primary()
                        .disabled(self.task.is_some())
                        .icon(IconName::Plus)
                        .on_click(cx.listener(|library, _, window, cx| {
                            library.edit(None, String::new(), String::new(), window, cx);
                        })),
                )
            })
            .when(preview, |row| row.child(Self::template_actions(cx)))
            .when(can_close, |row| {
                row.child(
                    icon_button(
                        "library-close",
                        "Close prompt library",
                        Icon::new(IconName::Close),
                    )
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(LibraryEvent::Dismiss))),
                )
            })
            .into_any_element()
    }

    fn template_actions(cx: &Context<'_, Self>) -> impl IntoElement {
        h_flex()
            .gap(px(4.))
            .child(
                icon_button(
                    "library-edit",
                    "Edit prompt",
                    Icon::new(LibraryIcon::Pencil),
                )
                .on_click(cx.listener(|library, _, window, cx| {
                    library.edit_selected(false, window, cx);
                })),
            )
            .child(
                icon_button(
                    "library-duplicate",
                    "Duplicate prompt",
                    Icon::new(LibraryIcon::CopyPlus),
                )
                .on_click(cx.listener(|library, _, window, cx| {
                    library.edit_selected(true, window, cx);
                })),
            )
            .child(
                icon_button(
                    "library-delete",
                    "Delete prompt",
                    Icon::new(LibraryIcon::Trash),
                )
                .on_click(cx.listener(|library, _, window, cx| library.ask_delete(window, cx))),
            )
    }

    fn search_row(&self, compact: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .flex_none()
            .w_full()
            .items_center()
            .gap(px(9.))
            .px(px(15.))
            .pt(px(14.))
            .pb(px(11.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .id("library-search")
                    .debug_selector(|| "library-search".into())
                    .key_context("PromptSearch")
                    .child(
                        Input::new(&self.search)
                            .cleanable(true)
                            .w_full()
                            .accessibility_id("library-query")
                            .aria_label("Search prompts")
                            .prefix(
                                Icon::new(IconName::Search)
                                    .xsmall()
                                    .text_color(theme.muted_foreground),
                            ),
                    ),
            )
            .child(self.portable_actions(compact, cx))
    }

    fn browser(&self, compact: bool, cx: &Context<'_, Self>) -> AnyElement {
        let theme = cx.theme();
        let has_draft = !self.source.draft.trim().is_empty();
        v_flex()
            .flex_1()
            .min_h_0()
            .child(self.search_row(compact, cx))
            .child(if self.prompts.is_empty() {
                Self::empty(cx)
            } else if self.results.is_empty() {
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .justify_center()
                    .child(crate::components::visual::empty_state(
                        LibraryIcon::Search,
                        "No matching prompts",
                        "Search by template name or a phrase from the prompt.",
                        cx,
                    ))
                    .into_any_element()
            } else {
                v_flex()
                    .id("library-results")
                    .debug_selector(|| "library-results".into())
                    .role(Role::ListBox)
                    .flex_1()
                    .min_h_0()
                    .mx(px(9.))
                    .pb(px(8.))
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .children(
                        self.results
                            .iter()
                            .enumerate()
                            .map(|(pos, &index)| self.result(pos, index, cx)),
                    )
                    .into_any_element()
            })
            .child(
                h_flex()
                    .flex_none()
                    .border_t_1()
                    .border_color(theme.border)
                    .h(px(48.))
                    .px(px(16.))
                    .justify_between()
                    .gap(px(6.))
                    .text_size(px(12.))
                    .text_color(theme.muted_foreground)
                    .child("Saved on this device")
                    .when(has_draft, |row| {
                        row.child(
                            button("library-draft", "Save current draft")
                                .ghost()
                                .small()
                                .disabled(self.task.is_some())
                                .icon(Icon::new(LibraryIcon::BookmarkPlus))
                                .on_click(cx.listener(|library, _, window, cx| {
                                    library.edit(
                                        None,
                                        String::new(),
                                        library.source.draft.clone(),
                                        window,
                                        cx,
                                    );
                                })),
                        )
                    })
                    .when(!has_draft && !self.results.is_empty(), |row| {
                        row.child("↑ ↓ Choose    ↵ Preview")
                    }),
            )
            .into_any_element()
    }

    fn result(&self, pos: usize, index: usize, cx: &Context<'_, Self>) -> AnyElement {
        let template = &self.prompts[index];
        let selected = self.selected == pos;
        let fields = self.field_counts[index];
        let requirement = match fields {
            0 => "Ready".to_owned(),
            1 => "1 field".to_owned(),
            n => format!("{n} fields"),
        };
        let theme = cx.theme();
        let hover = theme.foreground.opacity(0.05);
        let snippet: String = template
            .body
            .trim_start()
            .chars()
            .take(120)
            .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
            .collect();
        h_flex()
            .id(("prompt-result", index))
            .debug_selector(move || format!("library-row-{pos}"))
            .role(Role::ListBoxOption)
            .aria_label(format!("{}, {requirement}", template.name))
            .aria_selected(selected)
            .cursor_pointer()
            .gap(px(10.))
            .h(px(62.))
            .flex_none()
            .px(px(10.))
            .rounded(px(8.))
            .relative()
            .when(selected, |row| {
                row.bg(theme.sidebar_accent)
                    .child(crate::components::visual::selection_mark(cx))
            })
            .when(!selected, |row| row.hover(move |row| row.bg(hover)))
            .child(
                Icon::new(IconName::FileText)
                    .small()
                    .text_color(if selected {
                        theme.magenta
                    } else {
                        theme.muted_foreground
                    }),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(3.))
                    .child(
                        div()
                            .font_medium()
                            .text_ellipsis()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(template.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(theme.muted_foreground)
                            .text_ellipsis()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .child(snippet),
                    ),
            )
            .child(
                div()
                    .id(("prompt-fields", index))
                    .debug_selector(move || format!("library-fields-{pos}-{fields}"))
                    .flex_none()
                    .rounded(px(5.))
                    .px(px(6.))
                    .py(px(3.))
                    .text_size(px(11.))
                    .bg(if fields == 0 {
                        theme.green.opacity(0.12)
                    } else {
                        theme.blue.opacity(0.12)
                    })
                    .text_color(if fields == 0 { theme.green } else { theme.blue })
                    .child(requirement),
            )
            .child(
                Icon::new(IconName::ChevronRight)
                    .xsmall()
                    .text_color(theme.muted_foreground),
            )
            .on_click(cx.listener(move |library, _, window, cx| {
                library.selected = pos;
                library.preview(index, window, cx);
            }))
            .into_any_element()
    }

    fn empty(cx: &Context<'_, Self>) -> AnyElement {
        v_flex()
            .flex_1()
            .items_center()
            .justify_center()
            .gap(px(9.))
            .px(px(22.))
            .child(
                Icon::new(IconName::BookOpen)
                    .size(px(30.))
                    .text_color(cx.theme().magenta),
            )
            .child(
                div()
                    .text_size(px(16.))
                    .font_semibold()
                    .child("Keep your favorite prompts here"),
            )
            .child(
                div()
                    .text_center()
                    .text_color(cx.theme().muted_foreground)
                    .child("Save text you use often. Add {{variables}} to fill in each time."),
            )
            .child(
                div().pt(px(6.)).child(
                    button("library-sample", "Try an example")
                        .outline()
                        .on_click(cx.listener(|library, _, window, cx| {
                            library.edit(
                                None,
                                SAMPLE_NAME.to_owned(),
                                SAMPLE_BODY.to_owned(),
                                window,
                                cx,
                            );
                        })),
                ),
            )
            .into_any_element()
    }

    fn failed(cx: &Context<'_, Self>) -> AnyElement {
        v_flex()
            .flex_1()
            .gap(px(12.))
            .items_center()
            .justify_center()
            .child("Check access to prompts.json and try again.")
            .child(
                button("library-retry", "Retry")
                    .outline()
                    .on_click(cx.listener(|library, _, window, cx| library.load(window, cx))),
            )
            .into_any_element()
    }
}
