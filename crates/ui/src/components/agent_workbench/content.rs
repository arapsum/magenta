use super::*;
use crate::app::FinderAction;
use crate::components::visual::tabbable_button;

impl AgentWorkbench {
    fn render_active_content(tab: &WorkbenchTab, view: Entity<Self>, cx: &App) -> AnyElement {
        match &tab.state {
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
        if let Some(preview) = self.render_branch_preview(view.clone(), cx) {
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
        v_flex()
            .size_full()
            .min_w_0()
            .child(self.render_tab_bar(&view, cx))
            .child(self.render_context_bar(view.clone(), window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(Self::render_active_content(&self.tabs[index], view, cx)),
            )
            .into_any_element()
    }

    fn explorer_toggle(show_explorer: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let explorer_label = if show_explorer {
            "Hide file explorer"
        } else {
            "Show file explorer"
        };
        Button::new("toggle-workbench-explorer")
            .ghost()
            .xsmall()
            .icon(if show_explorer {
                IconName::PanelLeftClose
            } else {
                IconName::PanelLeftOpen
            })
            .accessibility_label(explorer_label)
            .tooltip(explorer_label)
            .on_click(cx.listener(|workbench, _, _, cx| {
                workbench.toggle_explorer(cx);
            }))
            .map(|button| tabbable_button(button, true))
    }

    fn render_header(
        &self,
        project_name: String,
        show_explorer: bool,
        narrow: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let explorer_only = narrow && show_explorer;
        h_flex()
            .flex_none()
            .h(px(44.))
            .items_center()
            .gap(px(6.))
            .px(px(10.))
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(crate::components::visual::surface(
                crate::components::visual::SurfaceLevel::Raised,
                cx,
            ))
            .child(Self::explorer_toggle(show_explorer, cx))
            .when(!narrow, |bar| {
                bar.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(24.))
                        .rounded(px(7.))
                        .bg(cx.theme().accent)
                        .text_color(cx.theme().magenta)
                        .child(Icon::empty().path("icons/code.svg").xsmall()),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .text_size(px(12.))
                    .font_medium()
                    .child(project_name),
            )
            .when(self.has_locations(), |bar| {
                bar.child(self.navigation_buttons(cx))
            })
            .when(self.project.is_some(), |bar| {
                bar.child(self.project_actions(cx))
            })
            .when(explorer_only && self.project.is_some(), |bar| {
                bar.child(
                    self.quick_open_button("workbench-header-quick-open")
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(gpui_kit::assets::IconName::Files))
                        .tooltip_with_action("Quick Open", &FinderAction::Files, None)
                        .map(|button| tabbable_button(button, true)),
                )
            })
            .when_some(
                self.last_closed_file()
                    .filter(|_| explorer_only || !self.tabs.is_empty()),
                |bar, path| {
                    bar.child(
                        Button::new("reopen-file")
                            .debug_selector(|| "reopen-file".into())
                            .ghost()
                            .xsmall()
                            .compact()
                            .accessibility_label("Reopen file")
                            .when(narrow, |button| {
                                button.icon(Icon::new(gpui_kit::assets::IconName::RotateCcw))
                            })
                            .when(!narrow, |button| button.label("Reopen file"))
                            .tooltip(format!("Reopen {path}"))
                            .on_click(cx.listener(|workbench, _, window, cx| {
                                workbench.reopen_file(window, cx);
                            }))
                            .map(|button| tabbable_button(button, true)),
                    )
                },
            )
            .child(
                Button::new("close-workbench")
                    .ghost()
                    .xsmall()
                    .icon(IconName::Close)
                    .accessibility_label("Close code view")
                    .tooltip("Close code view")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AgentWorkbenchEvent::Closed)))
                    .map(|button| tabbable_button(button, true)),
            )
            .into_any_element()
    }

    fn render_content_layout(
        tree: AnyElement,
        editor: AnyElement,
        narrow: bool,
        show_explorer: bool,
        cx: &App,
    ) -> AnyElement {
        if narrow && show_explorer {
            v_flex()
                .size_full()
                .p(px(4.))
                .bg(crate::components::visual::surface(
                    crate::components::visual::SurfaceLevel::Raised,
                    cx,
                ))
                .child(tree)
                .into_any_element()
        } else if show_explorer {
            h_resizable("agent-workbench")
                .child(
                    resizable_panel()
                        .size(px(240.))
                        .size_range(px(180.)..px(360.))
                        .child(
                            v_flex()
                                .size_full()
                                .p(px(4.))
                                .border_r_1()
                                .border_color(cx.theme().foreground.opacity(0.06))
                                .bg(crate::components::visual::surface(
                                    crate::components::visual::SurfaceLevel::Raised,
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
        let content = Self::render_content_layout(tree, editor, narrow, show_explorer, cx);
        v_flex()
            .id("agent-workbench")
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
            .on_action(cx.listener(|workbench, _: &SelectNextWorkbenchTab, _, cx| {
                workbench.cycle_tab(1, cx);
            }))
            .on_action(
                cx.listener(|workbench, _: &SelectPreviousWorkbenchTab, _, cx| {
                    workbench.cycle_tab(-1, cx);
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
                crate::components::visual::SurfaceLevel::Recessed,
                cx,
            ))
            .child(header)
            .child(content)
            .into_any_element()
    }
}
