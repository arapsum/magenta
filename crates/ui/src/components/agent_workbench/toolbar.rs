use super::*;

impl AgentWorkbench {
    fn render_context_status(tab: &WorkbenchTab, narrow: bool, cx: &App) -> Option<AnyElement> {
        if let Some(status) = tab.state.label() {
            return Some(
                div()
                    .flex_none()
                    .text_size(px(10.))
                    .font_medium()
                    .text_color(cx.theme().muted_foreground)
                    .child(status.to_owned())
                    .into_any_element(),
            );
        }
        if let Some(diff) = &tab.diff {
            if let Some(area) = diff.repository_area {
                let status = match area {
                    RepositoryDiffArea::Staged => "Staged change",
                    RepositoryDiffArea::Unstaged => "Working tree change",
                };
                return Some(
                    div()
                        .flex_none()
                        .text_size(px(10.))
                        .font_medium()
                        .text_color(cx.theme().primary)
                        .child(status)
                        .into_any_element(),
                );
            }
            let status = diff.status_label();
            let tooltip = status.clone();
            return Some(
                h_flex()
                    .id("workbench-change-status")
                    .role(gpui_kit::Role::Status)
                    .aria_label(status.clone())
                    .gap(px(4.))
                    .text_size(px(10.))
                    .font_medium()
                    .text_color(diff.status_color(cx))
                    .child(Icon::new(diff.status_icon()).xsmall())
                    .when(!narrow, |this| this.child(status))
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(tooltip.clone())
                            .build(window, cx)
                    })
                    .into_any_element(),
            );
        }
        None
    }

    fn render_view_mode_selector(view: Entity<Self>, mode: WorkbenchViewMode) -> AnyElement {
        let toggle_view = view;
        div()
            .flex_none()
            .debug_selector(|| "workbench-view-mode".into())
            .child(
                ToggleGroup::new("workbench-view-mode")
                    .segmented()
                    .with_size(gpui_kit::component::Size::XSmall)
                    .child(
                        Toggle::new("workbench-file-mode")
                            .label("File")
                            .checked(mode == WorkbenchViewMode::File)
                            .tooltip("Show file"),
                    )
                    .child(
                        Toggle::new("workbench-diff-mode")
                            .label("Diff")
                            .checked(mode == WorkbenchViewMode::Diff)
                            .tooltip("Show diff"),
                    )
                    .on_click(move |checks, window, cx| {
                        let next_checks = (
                            checks.first().copied().unwrap_or(false),
                            checks.get(1).copied().unwrap_or(false),
                        );
                        let next_mode = match next_checks {
                            (true, false) => WorkbenchViewMode::File,
                            (false, true) => WorkbenchViewMode::Diff,
                            (false, false) => mode,
                            (true, true) => match mode {
                                WorkbenchViewMode::File | WorkbenchViewMode::Preview => {
                                    WorkbenchViewMode::Diff
                                }
                                WorkbenchViewMode::Diff => WorkbenchViewMode::File,
                            },
                        };
                        toggle_view.update(cx, |workbench, cx| {
                            workbench.set_view_mode(next_mode, window, cx);
                        });
                    }),
            )
            .into_any_element()
    }

    fn render_hunk_controls(view: Entity<Self>, diff: &WorkbenchDiff, cx: &App) -> AnyElement {
        let total = diff.hunk_lines.len();
        let current = if total > 0 { diff.selected_hunk + 1 } else { 0 };
        let previous_disabled = total == 0 || diff.selected_hunk == 0;
        let next_disabled = total == 0 || diff.selected_hunk + 1 >= total;
        let previous_view = view.clone();
        h_flex()
            .items_center()
            .gap(px(1.))
            .child(
                Button::new("workbench-previous-hunk")
                    .ghost()
                    .xsmall()
                    .compact()
                    .icon(IconName::ChevronLeft)
                    .debug_selector(|| "workbench-previous-hunk".into())
                    .disabled(previous_disabled)
                    .accessibility_label("Previous hunk")
                    .tooltip("Previous hunk (Shift+F7)")
                    .on_click(move |_, window, cx| {
                        previous_view.update(cx, |workbench, cx| {
                            workbench.navigate_hunk(-1, window, cx);
                        });
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .min_w(px(38.))
                    .text_center()
                    .text_size(px(10.))
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{current} / {total}")),
            )
            .child({
                let next_view = view;
                Button::new("workbench-next-hunk")
                    .ghost()
                    .xsmall()
                    .compact()
                    .icon(IconName::ChevronRight)
                    .debug_selector(|| "workbench-next-hunk".into())
                    .disabled(next_disabled)
                    .accessibility_label("Next hunk")
                    .tooltip("Next hunk (F7)")
                    .on_click(move |_, window, cx| {
                        next_view.update(cx, |workbench, cx| {
                            workbench.navigate_hunk(1, window, cx);
                        });
                    })
            })
            .into_any_element()
    }

    pub(super) fn render_context_bar(
        &self,
        view: Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let Some(path) = self.active_path.as_deref() else {
            return div().h(px(34.)).flex_none().into_any_element();
        };
        let Some(index) = self.tab_index(path) else {
            return div().h(px(34.)).flex_none().into_any_element();
        };
        let tab = &self.tabs[index];
        let narrow = window.viewport_size().width < COMPACT_WIDTH
            || !matches!(self.editor_width, header::PaneWidth::Wide);
        let has_diff = tab.diff.as_ref().is_some_and(WorkbenchDiff::has_content);
        let mode = tab.mode;
        let mut bar = h_flex()
            .h(px(34.))
            .flex_none()
            .min_w_0()
            .gap(px(if narrow { 3. } else { 7. }))
            .px(px(if narrow { 6. } else { 10. }))
            .border_b_1()
            .border_color(cx.theme().border.opacity(0.65))
            .bg(crate::components::visual::surface(
                crate::components::visual::SurfaceLevel::Raised,
                cx,
            ))
            .child(self.breadcrumbs(&view, path, has_diff, cx));
        if let Some(status) = Self::render_context_status(tab, narrow, cx) {
            bar = bar.child(status);
        }
        bar = bar.children(tab.preview_button(&view));
        if mode == WorkbenchViewMode::File && tab.state == TabLoadState::Ready {
            let attach_view = view.clone();
            let editor = tab.editor.clone();
            let label = excerpts::attach_label(editor.read(cx));
            let tooltip = format!("{label} to the chat draft · {path}");
            let compact = self.editor_width == header::PaneWidth::Tiny && has_diff;
            let path = path.to_owned();
            bar = bar
                .child(
                    Button::new("copy-file-location")
                        .debug_selector(|| "copy-file-location".into())
                        .ghost()
                        .xsmall()
                        .compact()
                        .icon(IconName::Copy)
                        .accessibility_label("Copy file location")
                        .tooltip("Copy relative path, line and column for Quick Open")
                        .on_click(move |_, _, cx| {
                            let position = editor.read(cx).cursor_position();
                            let location = format!(
                                "{}:{}:{}",
                                path,
                                position.line + 1,
                                position.character + 1
                            );
                            cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(location));
                        }),
                )
                .child(
                    Button::new("attach-workbench-excerpt")
                        .debug_selector(|| "attach-workbench-excerpt".into())
                        .ghost()
                        .xsmall()
                        .compact()
                        .icon(IconName::Plus)
                        .accessibility_label(tooltip.clone())
                        .when(!compact, |button| {
                            let marker = label.clone();
                            button.child(
                                div()
                                    .debug_selector(move || format!("workbench-{marker}"))
                                    .text_size(px(12.))
                                    .child(label),
                            )
                        })
                        .tooltip(tooltip)
                        .on_click(move |_, _, cx| {
                            attach_view.update(cx, |workbench, cx| workbench.attach_excerpt(cx));
                        }),
                );
        }
        if has_diff {
            bar = bar.child(Self::render_view_mode_selector(view.clone(), mode));
            if mode == WorkbenchViewMode::Diff
                && let Some(diff) = tab.diff.as_ref()
            {
                bar = bar
                    .child(self.discuss_change_button(&view, tab, diff))
                    .child(Self::render_hunk_controls(view.clone(), diff, cx));
            }
        }
        bar.when(mode == WorkbenchViewMode::File, |bar| {
            bar.child(self.file_actions(view))
        })
        .into_any_element()
    }
}
