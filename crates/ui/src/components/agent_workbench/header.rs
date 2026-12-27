use super::*;
use crate::app::FinderAction;
use crate::components::visual::tabbable_button;
use gpui_kit::assets::IconName as Glyph;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Layout {
    Compact,
    Split,
    Expanded,
}

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum PaneWidth {
    Tiny,
    Narrow,
    Regular,
    Wide,
}

impl From<gpui_kit::Pixels> for PaneWidth {
    fn from(width: gpui_kit::Pixels) -> Self {
        if width < px(380.) {
            Self::Tiny
        } else if width < px(540.) {
            Self::Narrow
        } else if width < px(660.) {
            Self::Regular
        } else {
            Self::Wide
        }
    }
}

impl AgentWorkbench {
    pub(crate) fn expanded_view(&self) -> bool {
        self.layout == Layout::Expanded
    }

    pub(crate) fn split_available(&self) -> bool {
        self.layout != Layout::Compact
    }

    pub(crate) fn set_split_available(&mut self, available: bool, cx: &mut Context<'_, Self>) {
        if available != self.split_available() {
            self.layout = if available {
                Layout::Split
            } else {
                Layout::Compact
            };
            cx.notify();
        }
    }

    pub(crate) fn restore_split(&mut self) {
        if self.expanded_view() {
            self.layout = Layout::Split;
        }
    }

    pub(super) const fn header_button_size(&self) -> gpui_kit::component::Size {
        match self.panel_width {
            PaneWidth::Tiny | PaneWidth::Narrow => gpui_kit::component::Size::XSmall,
            PaneWidth::Regular | PaneWidth::Wide => gpui_kit::component::Size::Small,
        }
    }

    fn layout_toggle(&self, cx: &Context<'_, Self>) -> impl IntoElement {
        let (icon, label) = if self.expanded_view() {
            (Glyph::Shrink, "Restore chat and code")
        } else {
            (Glyph::Expand, "Expand code view")
        };
        let button = Button::new("workbench-expand")
            .debug_selector(|| "workbench-expand".into())
            .ghost()
            .with_size(self.header_button_size())
            .icon(Icon::new(icon))
            .accessibility_label(label)
            .tooltip(label)
            .on_click(cx.listener(|workbench, _, window, cx| {
                workbench.layout = match workbench.layout {
                    Layout::Compact => return,
                    Layout::Expanded => Layout::Split,
                    Layout::Split => Layout::Expanded,
                };
                workbench.focus_active_file(window, cx);
                cx.emit(AgentWorkbenchEvent::LayoutChanged);
                cx.notify();
            }));
        tabbable_button(button, true)
    }

    fn project_identity(
        &self,
        name: String,
        narrow: bool,
        cx: &Context<'_, Self>,
    ) -> impl IntoElement {
        let root = self.project.as_ref().map_or_else(
            || name.clone(),
            |project| project.root.display().to_string(),
        );
        h_flex()
            .flex_1()
            .min_w_0()
            .gap(px(7.))
            .overflow_hidden()
            .when(!narrow, |row| {
                row.child(
                    Icon::new(IconName::Folder)
                        .size(px(16.))
                        .flex_none()
                        .text_color(cx.theme().magenta),
                )
            })
            .child(
                div()
                    .id("workbench-name")
                    .min_w_0()
                    .truncate()
                    .text_size(px(13.))
                    .font_semibold()
                    .child(name)
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(root.clone()).build(window, cx)
                    }),
            )
            .when_some(
                self.repository_status.as_ref().filter(|_| !narrow),
                |row, status| {
                    let name = changes::branch_label(status);
                    let button = Button::new("workbench-branch")
                        .debug_selector(|| "workbench-branch".into())
                        .ghost()
                        .xsmall()
                        .compact()
                        .min_w_0()
                        .max_w(px(
                            if matches!(self.panel_width, PaneWidth::Wide | PaneWidth::Regular) {
                                202.
                            } else {
                                100.
                            },
                        ))
                        .text_color(cx.theme().muted_foreground)
                        .accessibility_label(format!("Open changes on {name}"))
                        .tooltip(format!("{name} · Open changes"))
                        .child(
                            h_flex()
                                .min_w_0()
                                .gap(px(5.))
                                .child(Icon::new(Glyph::GitBranch).size(px(13.)).flex_none())
                                .child(div().truncate().text_size(px(12.)).child(name.to_owned())),
                        )
                        .on_click(cx.listener(|workbench, _, window, cx| {
                            workbench.show_section(WorkbenchSection::Changes, window, cx);
                        }));
                    row.child(div().flex_none().h(px(14.)).w_px().bg(cx.theme().border))
                        .child(tabbable_button(button, true))
                },
            )
    }

    fn explorer_toggle(&self, show_explorer: bool, cx: &Context<'_, Self>) -> impl IntoElement {
        let explorer_label = if show_explorer {
            "Hide file explorer"
        } else {
            "Show file explorer"
        };
        Button::new("toggle-workbench-explorer")
            .debug_selector(|| "toggle-workbench-explorer".into())
            .ghost()
            .with_size(self.header_button_size())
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

    pub(super) fn render_header(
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
            .gap(px(if narrow { 2. } else { 5. }))
            .px(px(if narrow { 5. } else { 10. }))
            .border_b_1()
            .border_color(cx.theme().border)
            .bg(crate::components::visual::surface(
                crate::components::visual::SurfaceLevel::Raised,
                cx,
            ))
            .child(self.explorer_toggle(show_explorer, cx))
            .child(self.project_identity(project_name, narrow, cx))
            .when(self.has_locations(), |bar| {
                bar.child(self.navigation_buttons(cx))
            })
            .when(self.project.is_some(), |bar| {
                bar.child(self.project_actions(cx))
            })
            .when(
                (explorer_only || (!narrow && !self.tabs.is_empty())) && self.project.is_some(),
                |bar| {
                    bar.child(
                        self.quick_open_button("workbench-header-quick-open")
                            .ghost()
                            .with_size(self.header_button_size())
                            .icon(Icon::new(gpui_kit::assets::IconName::Files))
                            .tooltip_with_action("Quick Open", &FinderAction::Files, None)
                            .map(|button| tabbable_button(button, true)),
                    )
                },
            )
            .when_some(
                self.last_closed_file()
                    .filter(|_| explorer_only || !self.tabs.is_empty()),
                |bar, path| {
                    bar.child(
                        Button::new("reopen-file")
                            .debug_selector(|| "reopen-file".into())
                            .ghost()
                            .with_size(self.header_button_size())
                            .compact()
                            .accessibility_label("Reopen file")
                            .when(narrow || self.panel_width != PaneWidth::Wide, |button| {
                                button.icon(Icon::new(gpui_kit::assets::IconName::RotateCcw))
                            })
                            .when(!narrow && self.panel_width == PaneWidth::Wide, |button| {
                                button.label("Reopen file")
                            })
                            .tooltip(format!("Reopen {path}"))
                            .on_click(cx.listener(|workbench, _, window, cx| {
                                workbench.reopen_file(window, cx);
                            }))
                            .map(|button| tabbable_button(button, true)),
                    )
                },
            )
            .when(self.split_available(), |bar| {
                bar.child(div().mx(px(3.)).w_px().h(px(16.)).bg(cx.theme().border))
                    .child(self.layout_toggle(cx))
            })
            .child(
                Button::new("close-workbench")
                    .debug_selector(|| "close-workbench".into())
                    .ghost()
                    .with_size(self.header_button_size())
                    .icon(IconName::Close)
                    .accessibility_label("Close code view")
                    .tooltip("Close code view")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(AgentWorkbenchEvent::Closed)))
                    .map(|button| tabbable_button(button, true)),
            )
            .into_any_element()
    }
}
