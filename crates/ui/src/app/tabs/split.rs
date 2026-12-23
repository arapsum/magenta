//! A split references two existing tab entities. Only the focused tab owns
//! send, history and workspace subscriptions, even during deferred navigation.
use super::*;
use gpui_kit::component::{
    Disableable as _,
    resizable::{h_resizable, resizable_panel},
};
use gpui_kit::{App, Pixels};

const MIN_PANE: f32 = 420.;

pub(super) struct Split {
    other: u64,
    active_right: bool,
}

impl Split {
    pub(super) const fn activate(&mut self, key: u64, old: u64) {
        if key == self.other {
            self.other = old;
            self.active_right = !self.active_right;
        }
    }
}

impl MainView {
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
                let active_right = self
                    .tabs
                    .split
                    .as_ref()
                    .is_some_and(|split| split.active_right);
                self.tabs.split = Some(Split {
                    other,
                    active_right,
                });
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
            Split {
                other: peer.key(),
                active_right: false,
            }
        } else {
            let other = self.tab.key();
            self.new_tab(false, window, cx);
            Split {
                other,
                active_right: true,
            }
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

    pub(super) fn split_button(&self, cx: &Context<'_, Self>) -> Button {
        let on = self.tabs.split.is_some();
        let available = self.can_split_tabs(cx);
        let label = if on {
            "Exit split view"
        } else {
            "Split conversations"
        };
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
        width: Pixels,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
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
        let active_label = self.pane_heading(&self.tab, true, cx);
        let other_label = self.pane_heading(other, false, cx);
        if width < px(2.0f32.mul_add(MIN_PANE, 2.)) || self.tab.workbench_open {
            let labels = if split.active_right {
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
        let pane = |heading, body: AnyElement| {
            resizable_panel()
                .size(width * 0.5)
                .size_range(px(MIN_PANE)..Pixels::MAX)
                .child(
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
                        ),
                )
        };
        let focused = pane(active_label, active);
        let reading = pane(other_label, self.reading_pane(other, cx));
        let panels = h_resizable("conversation-split");
        if split.active_right {
            panels.child(reading).child(focused)
        } else {
            panels.child(focused).child(reading)
        }
        .into_any_element()
    }

    fn pane_heading(
        &self,
        tab: &ConversationTab,
        active: bool,
        cx: &Context<'_, Self>,
    ) -> AnyElement {
        let label = self.tab_label(tab, cx);
        let theme = cx.theme();
        let (id, hint) = if active {
            ("split-active", "Focused conversation")
        } else {
            ("split-other", "Switch to conversation (F6)")
        };
        let title = label.title;
        let key = tab.key();
        let project = tab.composer.read(cx).workspace_root().and_then(|root| {
            root.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        });
        h_flex()
            .id(("split-tab", key))
            .debug_selector(move || id.into())
            .role(Role::Tab)
            .aria_selected(active)
            .aria_label(format!("{hint}, {title}"))
            .h(px(35.))
            .min_w_0()
            .flex_1()
            .items_center()
            .gap(px(7.))
            .px(px(12.))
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
            .child(div().min_w_0().flex_1().truncate().child(title))
            .when_some(project, |row, name| {
                row.child(
                    div()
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
            }))
            .into_any_element()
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
