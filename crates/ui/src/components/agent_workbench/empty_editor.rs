use gpui_kit::component::kbd::Kbd;

use super::file_icons::file_icon;
use super::*;
use crate::app::FinderAction;
use crate::components::visual::{SurfaceLevel, surface, tabbable_button};

impl AgentWorkbench {
    pub(super) fn render_empty_editor(
        &self,
        view: &Entity<Self>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let has_project = self.project.is_some();
        v_flex()
            .id("workbench-empty-editor")
            .debug_selector(|| "workbench-empty-editor".into())
            .size_full()
            .min_h_0()
            .min_w_0()
            .overflow_y_scrollbar()
            .child(
                v_flex()
                    .flex_none()
                    .min_h(relative(1.))
                    .w_full()
                    .justify_center()
                    .items_center()
                    .px(px(14.))
                    .py(px(22.))
                    .child(
                        v_flex()
                            .w_full()
                            .max_w(px(300.))
                            .gap(px(17.))
                            .child(Self::empty_editor_heading(has_project, cx))
                            .when(has_project, |column| {
                                column.child(self.empty_editor_quick_open(window, cx))
                            })
                            .when(!self.closed_files.is_empty(), |column| {
                                column.child(self.render_recently_closed(view, cx))
                            }),
                    ),
            )
            .into_any_element()
    }

    fn empty_editor_heading(has_project: bool, cx: &App) -> gpui_kit::Div {
        v_flex()
            .gap(px(6.))
            .items_center()
            .text_center()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(46.))
                    .mb(px(4.))
                    .rounded(px(13.))
                    .border_1()
                    .border_color(cx.theme().magenta.opacity(0.18))
                    .bg(cx.theme().accent)
                    .text_color(cx.theme().magenta)
                    .child(
                        Icon::empty()
                            .path("icons/agent-file-search.svg")
                            .size(px(22.)),
                    ),
            )
            .child(
                div()
                    .text_size(px(20.))
                    .line_height(px(25.))
                    .font_semibold()
                    .child("No files open"),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(17.))
                    .text_color(cx.theme().muted_foreground)
                    .child(if has_project {
                        "Search by filename or relative path."
                    } else {
                        "Attach a project to browse its files."
                    }),
            )
    }

    fn empty_editor_quick_open(&self, window: &Window, cx: &App) -> impl IntoElement {
        let shortcut = Kbd::global_binding_for_action(&FinderAction::Files, window).map(|key| {
            let ink = cx.theme().primary_foreground;
            key.outline()
                .rounded(px(4.))
                .border_color(ink.opacity(0.30))
                .bg(ink.opacity(0.13))
                .text_color(ink)
                .text_size(px(10.))
        });
        tabbable_button(
            self.quick_open_button("workbench-quick-open")
                .primary()
                .w_full()
                .h(px(38.))
                .px(px(10.))
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .gap(px(7.))
                        .child(Icon::new(IconName::Search).size(px(14.)).flex_none())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_ellipsis()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_size(px(12.))
                                .font_semibold()
                                .child("Quick Open"),
                        )
                        .when_some(shortcut, gpui_kit::ParentElement::child),
                ),
            true,
        )
    }

    pub(super) fn quick_open_button(&self, id: &'static str) -> Button {
        let panel_focus = self.panel_focus.clone();
        Button::new(id)
            .debug_selector(move || id.to_owned())
            .accessibility_label("Quick Open")
            .on_click(move |_, window, cx| {
                // A compact workbench can cover the focused composer.
                panel_focus.dispatch_action(&FinderAction::Files, window, cx);
            })
    }

    fn render_recently_closed(&self, view: &Entity<Self>, cx: &App) -> AnyElement {
        v_flex()
            .id("workbench-recently-closed")
            .role(gpui_kit::Role::Group)
            .aria_label("Recently closed")
            .min_w_0()
            .gap(px(6.))
            .child(
                div()
                    .px(px(2.))
                    .text_size(px(11.))
                    .font_medium()
                    .text_color(cx.theme().muted_foreground)
                    .child("Recently closed"),
            )
            .child(
                v_flex()
                    .gap(px(2.))
                    .p(px(4.))
                    .rounded(px(9.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(surface(SurfaceLevel::Raised, cx))
                    .children(
                        self.closed_files
                            .iter()
                            .rev()
                            .take(3)
                            .enumerate()
                            .map(|(index, (path, _))| Self::recent_file_row(index, path, view, cx)),
                    ),
            )
            .into_any_element()
    }

    fn recent_file_row(
        index: usize,
        path: &str,
        view: &Entity<Self>,
        cx: &App,
    ) -> impl IntoElement {
        let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
        let display_parent = (!parent.is_empty()).then_some(parent);
        let reopen_path = path.to_owned();
        let view = view.clone();
        tabbable_button(
            Button::new(format!("recently-closed-{path}"))
                .debug_selector(move || format!("recently-closed-file-{index}"))
                .ghost()
                .w_full()
                .h(px(39.))
                .px(px(8.))
                .rounded(px(6.))
                .accessibility_label(format!("Reopen {path}"))
                .tooltip(path.to_owned())
                .child(
                    h_flex()
                        .w_full()
                        .min_w_0()
                        .gap(px(8.))
                        .child(file_icon(path, cx))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .text_left()
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_medium()
                                        .overflow_hidden()
                                        .text_ellipsis()
                                        .whitespace_nowrap()
                                        .child(name.to_owned()),
                                )
                                .when_some(display_parent, |label, parent| {
                                    label.child(
                                        div()
                                            .text_size(px(10.))
                                            .overflow_hidden()
                                            .text_ellipsis()
                                            .whitespace_nowrap()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(parent.to_owned()),
                                    )
                                }),
                        )
                        .child(
                            Icon::new(IconName::ChevronRight)
                                .xsmall()
                                .flex_none()
                                .text_color(cx.theme().muted_foreground),
                        ),
                )
                .on_click(move |_, window, cx| {
                    view.update(cx, |workbench, cx| {
                        workbench.reopen_closed_file(reopen_path.clone(), window, cx);
                    });
                }),
            true,
        )
    }
}
