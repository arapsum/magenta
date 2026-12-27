use super::*;
use gpui_kit::base::ElementExt as _;

impl AgentWorkbench {
    fn render_active_content(tab: &WorkbenchTab, view: Entity<Self>, cx: &App) -> AnyElement {
        match tab.display_state() {
            TabLoadState::Loading => Self::render_loading_lines(cx, 9),
            TabLoadState::Failed(error) => {
                let retry_view = view.clone();
                let close_view = view;
                let close_path = tab.path.clone();
                v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .px(px(24.))
                    .child(
                        h_flex()
                            .items_start()
                            .gap(px(7.))
                            .id("workbench-file-error")
                            .role(gpui_kit::Role::Alert)
                            .aria_label(format!("{}: {}", error.title(), error.message()))
                            .child(Icon::new(IconName::CircleX).small())
                            .child(
                                v_flex()
                                    .gap(px(2.))
                                    .child(
                                        div().text_size(px(13.)).font_medium().child(error.title()),
                                    )
                                    .child(
                                        div()
                                            .max_w(px(480.))
                                            .text_size(px(12.))
                                            .text_color(cx.theme().muted_foreground)
                                            .child(error.message()),
                                    ),
                            ),
                    )
                    .child(
                        Button::new("retry-workbench-file")
                            .ghost()
                            .small()
                            .label("Retry")
                            .on_click(move |_, window, cx| {
                                retry_view.update(cx, |workbench, cx| {
                                    workbench.retry_active_tab(window, cx);
                                });
                            }),
                    )
                    .child(
                        Button::new("close-failed-workbench-file")
                            .ghost()
                            .small()
                            .label("Close tab")
                            .on_click(move |_, window, cx| {
                                close_view.update(cx, |workbench, cx| {
                                    let active =
                                        workbench.active_path.as_ref() == Some(&close_path);
                                    workbench.close_tab(&close_path, cx);
                                    if active {
                                        workbench.focus_active_file(window, cx);
                                    }
                                });
                            }),
                    )
                    .into_any_element()
            }
            TabLoadState::Ready => {
                if tab.mode == WorkbenchViewMode::Preview
                    && let Some(preview) = &tab.preview
                {
                    return preview.render(cx);
                }
                let editor = if tab.mode == WorkbenchViewMode::Diff {
                    tab.diff
                        .as_ref()
                        .and_then(|diff| diff.editor.as_ref())
                        .unwrap_or(&tab.editor)
                } else {
                    &tab.editor
                };
                let label = if tab.mode == WorkbenchViewMode::Diff {
                    "Read-only unified diff"
                } else {
                    "Read-only file"
                };
                Self::render_text_editor(editor, label, cx)
            }
        }
    }

    pub(super) fn render_text_editor(
        editor: &Entity<EditorState>,
        label: &'static str,
        cx: &App,
    ) -> AnyElement {
        Editor::new(editor)
            .readonly(true)
            .bordered(false)
            .h(relative(1.))
            .font_family(cx.theme().mono_font_family.clone())
            .text_size(cx.theme().mono_font_size)
            .aria_label(label)
            .into_any_element()
    }

    pub(super) fn render_loading_lines(cx: &App, count: usize) -> AnyElement {
        let widths = [0.42, 0.68, 0.55, 0.76, 0.33, 0.61, 0.49, 0.72, 0.39];
        v_flex()
            .size_full()
            .gap(px(10.))
            .p(px(14.))
            .children((0..count).map(|index| {
                div()
                    .h(px(7.))
                    .w(relative(widths[index % widths.len()]))
                    .rounded(px(3.))
                    .bg(cx.theme().muted.opacity(0.55))
            }))
            .into_any_element()
    }

    fn render_editor_pane(&self, view: Entity<Self>, window: &Window, cx: &App) -> AnyElement {
        if let Some(preview) = self.render_branch_preview(&view, cx) {
            return preview;
        }
        let Some(index) = self
            .active_path
            .as_deref()
            .and_then(|path| self.tab_index(path))
        else {
            if self.section == WorkbenchSection::Changes && self.changes_view == ChangesView::Branch
            {
                return v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .p(px(14.))
                    .text_center()
                    .text_color(cx.theme().muted_foreground)
                    .child(Icon::new(gpui_kit::assets::IconName::GitBranch).small())
                    .child(
                        div()
                            .text_size(px(12.))
                            .child("Choose a changed file to review its committed diff."),
                    )
                    .into_any_element();
            }
            return self.render_empty_editor(&view, window, cx);
        };
        let editor_width = self.editor_width;
        let tab_width = self.tab_width;
        let count = self.tabs.len();
        let measured = view.clone();
        v_flex()
            .id("workbench-editor")
            .debug_selector(|| "workbench-editor".into())
            .on_prepaint(move |bounds, window, cx| {
                let next = header::PaneWidth::from(bounds.size.width);
                let cap = tree::file_tab_width(bounds.size.width, count);
                if next != editor_width || cap != tab_width {
                    window.request_animation_frame();
                    measured.update(cx, |workbench, cx| {
                        workbench.editor_width = next;
                        workbench.tab_width = cap;
                        workbench.reveal_active_tab();
                        cx.notify();
                    });
                }
            })
            .size_full()
            .min_w_0()
            .child(self.render_tab_bar(&view, cx))
            .child(self.render_context_bar(view.clone(), window, cx))
            .when_some(
                self.render_worktree_review(&self.tabs[index], &view, cx),
                gpui_kit::ParentElement::child,
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(Self::render_active_content(
                        &self.tabs[index],
                        view.clone(),
                        cx,
                    )),
            )
            .when(
                self.tabs[index].mode == WorkbenchViewMode::File
                    && self.tabs[index].state == TabLoadState::Ready,
                |pane| pane.child(self.editor_footer(&self.tabs[index], view, cx)),
            )
            .into_any_element()
    }

    fn render_content_layout(
        &self,
        tree: AnyElement,
        editor: AnyElement,
        narrow: bool,
        show_explorer: bool,
        cx: &App,
    ) -> AnyElement {
        if narrow && show_explorer {
            v_flex()
                .size_full()
                .bg(crate::components::visual::surface(
                    crate::components::visual::SurfaceLevel::Navigation,
                    cx,
                ))
                .child(tree)
                .into_any_element()
        } else if show_explorer {
            h_resizable("agent-workbench")
                .with_state(&self.explorer_split)
                .child(
                    resizable_panel()
                        .size(px(258.))
                        .size_range(px(180.)..px(360.))
                        .child(
                            v_flex()
                                .size_full()
                                .border_r_1()
                                .border_color(cx.theme().sidebar_border)
                                .bg(crate::components::visual::surface(
                                    crate::components::visual::SurfaceLevel::Navigation,
                                    cx,
                                ))
                                .child(tree),
                        ),
                )
                .child(
                    resizable_panel()
                        .size_range(px(200.)..gpui_kit::Pixels::MAX)
                        .child(editor),
                )
                .into_any_element()
        } else {
            editor
        }
    }
}

impl Render for AgentWorkbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if let Some(panel) = &self.bookmarks {
            return panel.render(self, cx);
        }
        self.watch_selection(cx);
        let view = cx.entity();
        let project_name = self
            .project
            .as_ref()
            .map_or_else(|| "Code".to_owned(), |project| project.name.clone());
        let narrow = window.viewport_size().width < COMPACT_WIDTH;
        let show_explorer = self.explorer_open;
        let tree = self.render_explorer(view.clone(), window, cx);
        let editor = self.render_editor_pane(view, window, cx);
        let header = self.render_header(project_name, show_explorer, narrow, cx);
        let content = self.render_content_layout(tree, editor, narrow, show_explorer, cx);
        let width = self.panel_width;
        let layout_view = cx.entity();
        v_flex()
            .id("agent-workbench")
            .on_prepaint(move |bounds, _, cx| {
                let next = header::PaneWidth::from(bounds.size.width);
                if next != width {
                    layout_view.update(cx, |workbench, cx| {
                        workbench.panel_width = next;
                        cx.notify();
                    });
                }
            })
            .debug_selector(|| "agent-workbench".into())
            .key_context("AgentWorkbench")
            .track_focus(&self.panel_focus)
            .on_action(cx.listener(|workbench, action: &VisitFile, window, cx| {
                workbench.visit_file(*action, window, cx);
            }))
            .on_action(
                cx.listener(|workbench, _: &ConfirmWorkbenchFile, window, cx| {
                    workbench.confirm_file(window, cx);
                }),
            )
            .on_action(
                cx.listener(|workbench, _: &SelectNextWorkbenchTab, window, cx| {
                    workbench.cycle_tab(1, window, cx);
                }),
            )
            .on_action(
                cx.listener(|workbench, _: &SelectPreviousWorkbenchTab, window, cx| {
                    workbench.cycle_tab(-1, window, cx);
                }),
            )
            .on_action(
                cx.listener(|workbench, _: &CloseActiveWorkbenchTab, window, cx| {
                    if !workbench.close_branch_preview(window, cx) {
                        workbench.close_active_tab(cx);
                        workbench.focus_active_file(window, cx);
                    }
                }),
            )
            .on_action(
                cx.listener(|workbench, _: &ToggleWorkbenchViewMode, window, cx| {
                    workbench.toggle_view_mode(window, cx);
                }),
            )
            .on_action(cx.listener(|workbench, _: &NextWorkbenchHunk, window, cx| {
                workbench.navigate_hunk(1, window, cx);
            }))
            .on_action(
                cx.listener(|workbench, _: &PreviousWorkbenchHunk, window, cx| {
                    workbench.navigate_hunk(-1, window, cx);
                }),
            )
            .size_full()
            .min_w_0()
            .bg(crate::components::visual::surface(
                crate::components::visual::SurfaceLevel::Editor,
                cx,
            ))
            .child(header)
            .child(content)
            .into_any_element()
    }
}
