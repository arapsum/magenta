use super::*;
use crate::components::visual::{SurfaceLevel, surface, tabbable_button};
use gpui_kit::assets::IconName as Glyph;

impl FileBookmarks {
    fn header(workbench: &AgentWorkbench, cx: &Context<'_, AgentWorkbench>) -> impl IntoElement {
        let project_name = workbench
            .project
            .as_ref()
            .map(|project| project.name.clone())
            .unwrap_or_default();
        h_flex()
            .h(px(44.))
            .flex_none()
            .gap(px(9.))
            .px(px(12.))
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(surface(SurfaceLevel::Raised, cx))
            .child(
                Icon::new(Glyph::BookMarked)
                    .small()
                    .text_color(cx.theme().magenta),
            )
            .child(div().font_medium().child("File bookmarks"))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_color(cx.theme().muted_foreground)
                    .child(project_name),
            )
            .child(
                Button::new("close-file-bookmarks")
                    .debug_selector(|| "close-file-bookmarks".into())
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .accessibility_label("Close file bookmarks")
                    .tooltip("Back to files")
                    .on_click(cx.listener(|workbench, _, window, cx| {
                        workbench.close_file_bookmarks(window, cx);
                    }))
                    .map(|button| tabbable_button(button, true)),
            )
    }

    pub(in crate::components::agent_workbench) fn render(
        &self,
        workbench: &AgentWorkbench,
        cx: &Context<'_, AgentWorkbench>,
    ) -> AnyElement {
        let content = v_flex()
            .w_full()
            .max_w(px(640.))
            .gap(px(16.))
            .p(px(16.))
            .flex_none()
            .when_some(self.target.as_ref(), |column, target| {
                column.child(self.edit_bookmark(target, cx))
            })
            .when_some(self.error.clone(), |column, error| {
                column.child(
                    div()
                        .id("file-bookmark-error")
                        .role(gpui_kit::Role::Alert)
                        .aria_label(error.clone())
                        .text_color(cx.theme().danger)
                        .child(error),
                )
            })
            .child(
                h_flex()
                    .justify_between()
                    .text_color(cx.theme().muted_foreground)
                    .text_size(px(12.))
                    .child(format!("Saved locations · {}", self.rows.len()))
                    .when(self.pending, |row| {
                        row.child(Icon::new(IconName::LoaderCircle).small())
                    }),
            )
            .when(self.rows.is_empty() && !self.pending, |column| {
                column.child(div().text_color(cx.theme().muted_foreground).child(
                    if self.target.is_some() {
                        "Name this line to find it here next time."
                    } else {
                        "Open a project file and choose a line to bookmark."
                    },
                ))
            })
            .child(
                v_flex().w_full().gap(px(4.)).children(
                    self.rows
                        .iter()
                        .enumerate()
                        .map(|(index, mark)| self.bookmark_row(index, mark, cx)),
                ),
            );
        v_flex()
            .id("file-bookmarks")
            .debug_selector(|| "file-bookmarks".into())
            .key_context("FileBookmarks")
            .track_focus(&workbench.panel_focus)
            .on_action(
                cx.listener(|workbench, _: &CloseFileBookmarks, window, cx| {
                    workbench.close_file_bookmarks(window, cx);
                }),
            )
            .size_full()
            .min_w_0()
            .text_size(px(13.))
            .bg(surface(SurfaceLevel::Recessed, cx))
            .child(Self::header(workbench, cx))
            .child(
                v_flex()
                    .id("file-bookmark-scroll")
                    .flex_1()
                    .min_h_0()
                    .items_center()
                    .overflow_y_scrollbar()
                    .child(content),
            )
            .into_any_element()
    }

    fn edit_bookmark(
        &self,
        target: &ProjectLandmark,
        cx: &Context<'_, AgentWorkbench>,
    ) -> impl IntoElement {
        let save = self.can_save(cx);
        let label = if self.existing().is_some() {
            "Update"
        } else {
            "Save"
        };
        let name = self.name.read(cx).value();
        v_flex()
            .w_full()
            .gap(px(9.))
            .p(px(12.))
            .bg(surface(SurfaceLevel::Raised, cx))
            .border_1()
            .border_color(cx.theme().border)
            .rounded(px(9.))
            .child(
                h_flex()
                    .gap(px(7.))
                    .child(
                        Icon::new(Glyph::BookmarkPlus)
                            .small()
                            .text_color(cx.theme().magenta),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(target.path.clone()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(12.))
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("Line {}", target.line.saturating_add(1))),
                    ),
            )
            .child(
                h_flex()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("file-bookmark-name")
                            .debug_selector(|| "file-bookmark-name".into())
                            .flex_1()
                            .min_w_0()
                            .child(Input::new(&self.name).w_full().aria_label("Bookmark name")),
                    )
                    .child(
                        Button::new("save-file-bookmark")
                            .debug_selector(|| "save-file-bookmark".into())
                            .primary()
                            .small()
                            .label(label)
                            .disabled(!save)
                            .on_click(cx.listener(|workbench, _, window, cx| {
                                workbench.save_bookmark(window, cx);
                            }))
                            .map(|button| tabbable_button(button, save)),
                    ),
            )
            .when(
                name.trim().chars().count() > MAX_LANDMARK_NAME_CHARS,
                |column| {
                    column.child(
                        div()
                            .text_size(px(12.))
                            .text_color(cx.theme().danger)
                            .child(format!("Use up to {MAX_LANDMARK_NAME_CHARS} characters.")),
                    )
                },
            )
    }

    fn bookmark_row(
        &self,
        index: usize,
        mark: &ProjectLandmark,
        cx: &Context<'_, AgentWorkbench>,
    ) -> impl IntoElement {
        let position = format!(
            "{}:{}:{}",
            mark.path,
            mark.line.saturating_add(1),
            mark.column.saturating_add(1)
        );
        let jump = mark.clone();
        let edit = mark.clone();
        let remove = Change::Remove {
            path: mark.path.clone(),
            line: mark.line,
        };
        let enabled = !self.pending;
        h_flex()
            .w_full()
            .min_w_0()
            .gap(px(4.))
            .rounded(px(7.))
            .hover(|row| row.bg(cx.theme().accent))
            .child(
                Button::new(("file-bookmark", index))
                    .debug_selector(move || format!("file-bookmark-{index}"))
                    .ghost()
                    .flex_1()
                    .min_w_0()
                    .px(px(9.))
                    .h(px(54.))
                    .disabled(!enabled)
                    .accessibility_label(format!("Open {} at {position}", mark.name))
                    .tooltip(position.clone())
                    .child(
                        h_flex()
                            .w_full()
                            .min_w_0()
                            .gap(px(10.))
                            .child(
                                Icon::new(Glyph::Bookmark)
                                    .small()
                                    .text_color(cx.theme().magenta),
                            )
                            .child(
                                v_flex()
                                    .min_w_0()
                                    .flex_1()
                                    .items_start()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .w_full()
                                            .truncate()
                                            .font_medium()
                                            .child(mark.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .w_full()
                                            .truncate()
                                            .text_size(px(12.))
                                            .text_color(cx.theme().muted_foreground)
                                            .child(position),
                                    ),
                            ),
                    )
                    .on_click(cx.listener(move |workbench, _, window, cx| {
                        workbench.jump_to_bookmark(&jump, window, cx);
                    }))
                    .map(|button| tabbable_button(button, enabled)),
            )
            .child(
                Button::new(("rename-file-bookmark", index))
                    .debug_selector(move || format!("rename-file-bookmark-{index}"))
                    .ghost()
                    .xsmall()
                    .disabled(!enabled)
                    .icon(Icon::new(Glyph::Pencil))
                    .tooltip("Rename bookmark")
                    .accessibility_label(format!("Rename {}", mark.name))
                    .on_click(cx.listener(move |workbench, _, window, cx| {
                        if let Some(panel) = &mut workbench.bookmarks {
                            panel.select(edit.clone(), window, cx);
                            cx.notify();
                        }
                    }))
                    .map(|button| tabbable_button(button, enabled)),
            )
            .child(
                Button::new(("remove-file-bookmark", index))
                    .debug_selector(move || format!("remove-file-bookmark-{index}"))
                    .ghost()
                    .xsmall()
                    .disabled(!enabled)
                    .icon(Icon::new(Glyph::Trash))
                    .tooltip("Remove bookmark")
                    .accessibility_label(format!("Remove {}", mark.name))
                    .on_click(cx.listener(move |workbench, _, window, cx| {
                        workbench.request_bookmarks(Some(remove.clone()), window, cx);
                    }))
                    .map(|button| tabbable_button(button, enabled)),
            )
    }
}
