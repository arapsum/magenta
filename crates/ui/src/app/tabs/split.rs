//! A split references two existing tab entities. Only the focused tab owns
//! send, history and workspace subscriptions, even during deferred navigation.
use super::*;
use crate::components::tabbable_button;
use gpui_kit::component::{
    Disableable as _,
    resizable::{ResizableState, h_resizable, resizable_panel, v_resizable},
};
use gpui_kit::{App, Pixels, Size, assets::IconName as Glyph};

const MIN_PANE_WIDTH: Pixels = px(420.);
const MIN_PANE_HEIGHT: Pixels = px(224.);
// The title bar and a background task bar can both be visible above the panes.
const WINDOW_CHROME_HEIGHT: Pixels = px(78.);

pub(super) struct Split {
    other: u64,
    active_second: bool,
    stacked: bool,
    zoomed: bool,
    columns: Entity<ResizableState>,
    rows: Entity<ResizableState>,
}

impl Split {
    fn new(other: u64, active_second: bool, cx: &mut Context<'_, MainView>) -> Self {
        Self {
            other,
            active_second,
            stacked: false,
            zoomed: false,
            columns: cx.new(|_| ResizableState::default()),
            rows: cx.new(|_| ResizableState::default()),
        }
    }

    pub(super) const fn activate(&mut self, key: u64, old: u64) {
        if key == self.other {
            self.other = old;
            self.active_second = !self.active_second;
        }
    }
}

impl MainView {
    pub(super) fn change_panes(&mut self, action: TabAction, cx: &mut Context<'_, Self>) {
        let Some(split) = &mut self.tabs.split else {
            return;
        };
        match action {
            TabAction::StackPanes => {
                split.stacked = !split.stacked;
                split.zoomed = false;
            }
            TabAction::SwapPanes => split.active_second = !split.active_second,
            TabAction::ZoomPane => split.zoomed = !split.zoomed,
            _ => return,
        }
        cx.notify();
    }

    pub(in crate::app) fn other_pane_key(&self) -> Option<u64> {
        self.tabs.split.as_ref().map(|split| split.other)
    }

    pub(in crate::app) fn can_split_tabs(&self, cx: &App) -> bool {
        !self.tabs.inactive.is_empty() || !self.tab.is_blank_chat(cx)
    }

    pub(in crate::app) fn open_split(
        &mut self,
        requested: Option<u64>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        // Check the key again after an outstanding save finishes. A stale
        // picker choice must never open an unrelated tab or create a new one.
        if let Some(other) = requested {
            if self.tabs.inactive.iter().any(|tab| tab.key() == other) {
                let split = self
                    .tabs
                    .split
                    .get_or_insert_with(|| Split::new(other, false, cx));
                split.other = other;
                split.zoomed = false;
                self.focus_conversation_input(window, cx);
                cx.notify();
            }
            return;
        }
        if !self.can_split_tabs(cx) {
            self.focus_conversation_input(window, cx);
            return;
        }
        let previous = self.tabs.previous;
        let peer = self
            .tabs
            .inactive
            .iter()
            .find(|tab| Some(tab.key()) == previous)
            .or_else(|| self.tabs.inactive.last());
        let split = if let Some(peer) = peer {
            Split::new(peer.key(), false, cx)
        } else {
            let other = self.tab.key();
            self.new_tab(false, window, cx);
            Split::new(other, true, cx)
        };
        self.tabs.split = Some(split);
        cx.notify();
    }

    pub(super) fn detach_split_for_close(
        &mut self,
        key: u64,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(other) = self.other_pane_key() else {
            return;
        };
        if key == self.tab.key() {
            self.tabs.split = None;
            self.select_tab(other, window, cx);
        } else if key == other {
            self.tabs.split = None;
        }
    }

    pub(in crate::app) const fn split_label(&self) -> &'static str {
        if self.tabs.split.is_some() {
            "Exit split view"
        } else {
            "Split conversations"
        }
    }

    pub(super) fn split_button(&self, cx: &Context<'_, Self>) -> Button {
        let on = self.tabs.split.is_some();
        let available = self.can_split_tabs(cx);
        let label = self.split_label();
        let key = if cfg!(target_os = "macos") {
            "⌥⌘S"
        } else {
            "Ctrl+Alt+S"
        };
        Button::new("toggle-split")
            .debug_selector(|| "toggle-split".into())
            .ghost()
            .small()
            .size(px(30.))
            .p_0()
            .disabled(!available)
            .selected(on)
            .toggled(on)
            .icon(Icon::new(gpui_kit::assets::IconName::Columns2))
            .accessibility_label(label)
            .tooltip(if available {
                format!("{label} ({key})")
            } else {
                "Start a draft or open a chat to split the view".to_owned()
            })
            .on_click(
                cx.listener(|main, _, window, cx| main.on_tab_action(TabAction::Split, window, cx)),
            )
    }

    pub(in crate::app) fn render_panes(
        &self,
        active: AnyElement,
        size: Size<Pixels>,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        if self.coding_agents.visible() || self.configuration.is_some() {
            return active;
        }
        let Some(split) = &self.tabs.split else {
            return active;
        };
        let Some(other) = self
            .tabs
            .inactive
            .iter()
            .find(|tab| tab.key() == split.other)
        else {
            return active;
        };
        let stacked =
            split.stacked || size.width < MIN_PANE_WIDTH * 2. + px(2.) || self.dock_visible(cx);
        let content_height = size.height - WINDOW_CHROME_HEIGHT;
        // A new chat also needs its greeting and attachment controls. In
        // a short stack keep both tab headers and give input the full pane.
        let minimum = if self.tab.id.is_none() || other.id.is_none() {
            px(310.)
        } else {
            MIN_PANE_HEIGHT
        };
        let headers_only = stacked && content_height < minimum * 2. + px(2.);
        let active_label = self.pane_heading(
            &self.tab,
            Some((split, stacked)),
            !headers_only || split.zoomed,
            cx,
        );
        if split.zoomed {
            return Self::pane_body(active_label, active).into_any_element();
        }

        let other_label = self.pane_heading(other, None, !headers_only, cx);
        if headers_only {
            let labels = if split.active_second {
                [other_label, active_label]
            } else {
                [active_label, other_label]
            };
            return v_flex()
                .size_full()
                .min_h_0()
                .min_w_0()
                .child(h_flex().w_full().flex_none().children(labels))
                .child(div().flex_1().min_h_0().child(active))
                .into_any_element();
        }
        let (panels, extent, minimum) = if stacked {
            (
                v_resizable("conversation-split-stacked").with_state(&split.rows),
                content_height,
                MIN_PANE_HEIGHT,
            )
        } else {
            (
                h_resizable("conversation-split").with_state(&split.columns),
                size.width,
                MIN_PANE_WIDTH,
            )
        };
        let pane = |heading, body| {
            resizable_panel()
                .size(extent * 0.5)
                .size_range(minimum..Pixels::MAX)
                .child(Self::pane_body(heading, body))
        };
        let focused = pane(active_label, active);
        let reading = pane(other_label, self.reading_pane(other, cx));
        if split.active_second {
            panels.child(reading).child(focused)
        } else {
            panels.child(focused).child(reading)
        }
        .into_any_element()
    }

    fn pane_body(heading: AnyElement, body: AnyElement) -> impl IntoElement {
        v_flex()
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(h_flex().w_full().flex_none().child(heading))
            .child(
                div()
                    .min_w_0()
                    .min_h_0()
                    .flex_1()
                    .overflow_hidden()
                    .child(body),
            )
    }

    fn pane_heading(
        &self,
        tab: &ConversationTab,
        controls: Option<(&Split, bool)>,
        show_project: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let active = controls.is_some();
        let label = self.tab_label(tab, cx);
        let theme = cx.theme();
        let (id, hint) = if active {
            ("split-active", "Focused conversation")
        } else {
            ("split-other", "Switch to conversation (F6)")
        };
        let title = label.title;
        let key = tab.key();
        let project = show_project
            .then(|| tab.composer.read(cx).workspace_root())
            .flatten()
            .and_then(|root| {
                root.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            });
        h_flex()
            .id(("split-tab", key))
            .debug_selector(move || id.into())
            .h(px(35.))
            .min_w_0()
            .flex_1()
            .items_center()
            .gap(px(4.))
            .px(px(8.))
            .border_b_1()
            .border_color(if active { theme.magenta } else { theme.border })
            .text_size(px(12.))
            .text_color(if active {
                theme.foreground
            } else {
                theme.muted_foreground
            })
            .when(active, |row| {
                row.bg(theme.magenta.opacity(0.055)).font_medium()
            })
            .when(!active, |row| {
                row.cursor_pointer()
                    .hover(|el| el.bg(theme.muted.opacity(0.55)))
            })
            .child(
                h_flex()
                    .id(("split-tab-focus", key))
                    .role(Role::Tab)
                    .aria_selected(active)
                    .aria_label(format!("{hint}, {title}"))
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .gap(px(7.))
                    .child(div().min_w_0().flex_1().truncate().child(title))
                    .when_some(project, |row, name| {
                        row.child(
                            div()
                                .min_w_0()
                                .max_w(px(122.))
                                .truncate()
                                .text_size(px(11.))
                                .child(name),
                        )
                    })
                    .when(!active, |row| {
                        row.child(div().flex_none().text_size(px(11.)).child("F6"))
                    })
                    .on_click(cx.listener(move |main, _, window, cx| {
                        if main.tab.key() == key {
                            main.focus_conversation_input(window, cx);
                        } else if main.other_pane_key() == Some(key) {
                            main.on_tab_action(TabAction::FocusOther, window, cx);
                        }
                    })),
            )
            .when_some(controls, |row, (split, stacked)| {
                row.children(Self::pane_layout_controls(split, stacked, cx))
            })
            .into_any_element()
    }

    fn pane_layout_controls(
        split: &Split,
        stacked: bool,
        cx: &Context<'_, Self>,
    ) -> impl Iterator<Item = crate::components::visual::TabbableButton> {
        let (arrangement, name) = if split.stacked {
            (Glyph::Columns2, "Use side-by-side panes when space allows")
        } else {
            (Glyph::Rows2, "Stack conversation panes")
        };
        let swap = if stacked {
            Glyph::ArrowDownUp
        } else {
            Glyph::ArrowLeftRight
        };
        let (zoom, zoom_label) = if split.zoomed {
            (Glyph::Minimize2, "Restore both panes")
        } else {
            (Glyph::Maximize2, "Zoom focused pane")
        };
        [
            (
                "stack-conversation-panes",
                arrangement,
                name,
                TabAction::StackPanes,
            ),
            (
                "swap-conversation-panes",
                swap,
                "Swap panes",
                TabAction::SwapPanes,
            ),
            (
                "zoom-conversation-pane",
                zoom,
                zoom_label,
                TabAction::ZoomPane,
            ),
        ]
        .into_iter()
        .map(move |(id, icon, label, action)| {
            tabbable_button(
                Button::new(id)
                    .debug_selector(move || id.into())
                    .ghost()
                    .xsmall()
                    .size(px(24.))
                    .p_0()
                    .icon(Icon::new(icon))
                    .accessibility_label(label)
                    .tooltip(label)
                    .on_click(cx.listener(move |main, _, window, cx| {
                        main.on_tab_action(action, window, cx);
                    })),
                true,
            )
        })
    }

    fn reading_status(&self, other: &ConversationTab, has_draft: bool, cx: &App) -> &'static str {
        other
            .id
            .and_then(|id| self.response_runs.indicator(id))
            .map_or_else(
                || {
                    if other.conversation.read(cx).is_viewing_older_messages() {
                        "Earlier messages"
                    } else if has_draft {
                        "Unsent draft"
                    } else {
                        "Reading"
                    }
                },
                super::super::runs::RunIndicator::label,
            )
    }

    fn reading_pane(&self, other: &ConversationTab, cx: &Context<'_, Self>) -> AnyElement {
        let composer = other.composer.read(cx);
        let has_draft = composer.has_draft(cx);
        let theme = cx.theme();
        let title = if has_draft {
            "Edit draft"
        } else {
            "Focus this chat"
        };
        let key = other.key();
        let focus = Button::new("focus-reading-pane")
            .debug_selector(|| "focus-reading-pane".into())
            .small()
            .outline()
            .label(title)
            .tooltip("Switch panes (F6)")
            .on_click(cx.listener(move |main, _, window, cx| {
                if main.other_pane_key() == Some(key) {
                    main.on_tab_action(TabAction::FocusOther, window, cx);
                }
            }));
        let status = self.reading_status(other, has_draft, cx);
        v_flex()
            .id("reading-pane")
            .debug_selector(|| "reading-pane".into())
            .size_full()
            .min_h_0()
            .min_w_0()
            .when(other.id.is_some(), |pane| {
                pane.child(div().flex_1().min_h_0().child(other.conversation.clone()))
            })
            .when(other.id.is_none(), |pane| {
                let draft = composer.prompt_text(cx);
                pane.child(
                    v_flex()
                        .flex_1()
                        .min_h_0()
                        .justify_center()
                        .px(px(24.))
                        .gap(px(12.))
                        .child(div().font_medium().text_size(px(19.)).child(if has_draft {
                            "Unsent draft"
                        } else {
                            "New chat"
                        }))
                        .child(
                            div()
                                .id("reading-pane-draft")
                                .max_h(px(210.))
                                .overflow_y_scrollbar()
                                .text_size(px(14.))
                                .line_height(px(22.))
                                .child(if draft.trim().is_empty() {
                                    if has_draft {
                                        composer.draft_title(cx)
                                    } else {
                                        "Switch to this pane to start writing.".to_owned()
                                    }
                                } else {
                                    draft
                                }),
                        ),
                )
            })
            .child(
                h_flex()
                    .flex_none()
                    .min_h(px(56.))
                    .w_full()
                    .gap(px(8.))
                    .items_center()
                    .px(px(14.))
                    .border_t_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(theme.muted_foreground)
                            .text_size(px(12.))
                            .truncate()
                            .child(if other.id.is_some() && has_draft {
                                format!("{status}  ·  {}", composer.draft_title(cx))
                            } else {
                                status.to_owned()
                            }),
                    )
                    .child(focus),
            )
            .into_any_element()
    }
}
