use super::*;
use gpui_kit::{
    ListSizingBehavior, ScrollStrategy, UniformListScrollHandle, component::checkbox::Checkbox,
    uniform_list,
};
use magenta_core::{MessageRole, TranscriptMessage};

#[derive(Clone, Copy, Debug, Eq, PartialEq, gpui_kit::Action)]
#[action(namespace = magenta, no_json)]
enum SelectMessage {
    Previous,
    Next,
    First,
    Last,
    Toggle,
}

pub(super) fn bind_keys(cx: &mut Context<'_, MainView>) {
    cx.bind_keys([
        KeyBinding::new("up", SelectMessage::Previous, Some("ExportMessages")),
        KeyBinding::new("down", SelectMessage::Next, Some("ExportMessages")),
        KeyBinding::new("home", SelectMessage::First, Some("ExportMessages")),
        KeyBinding::new("end", SelectMessage::Last, Some("ExportMessages")),
        KeyBinding::new("space", SelectMessage::Toggle, Some("ExportMessages")),
    ]);
}

pub(super) struct MessageSelection {
    pub(super) selected: BTreeSet<usize>,
    cursor: usize,
    focus: FocusHandle,
    scroll: UniformListScrollHandle,
}

impl MainView {
    pub(super) fn choose_export_messages(
        &mut self,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(dialog) = &mut self.export else {
            return;
        };
        if dialog.task.is_some() || dialog.message_count() == 0 {
            return;
        }
        let selected = dialog.selected.clone().unwrap_or_default();
        let cursor = selected.first().copied().unwrap_or_default();
        let focus = cx.focus_handle().tab_index(0).tab_stop(true);
        focus.focus(window, cx);
        let scroll = UniformListScrollHandle::new();
        scroll.scroll_to_item(cursor, ScrollStrategy::Nearest);
        dialog.screen = Screen::Selection(MessageSelection {
            selected,
            cursor,
            focus,
            scroll,
        });
        dialog.error = None;
        cx.notify();
    }

    pub(super) fn apply_export_selection(
        &mut self,
        all: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(dialog) = &mut self.export else {
            return;
        };
        let Screen::Selection(selection) = &mut dialog.screen else {
            return;
        };
        if all {
            dialog.selected = None;
        } else if !selection.selected.is_empty() {
            dialog.selected = Some(std::mem::take(&mut selection.selected));
        } else {
            return;
        }
        self.export_options(window, cx);
    }

    fn move_export_selection(
        &mut self,
        action: SelectMessage,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(dialog) = &mut self.export else {
            return;
        };
        let last = dialog.message_count().saturating_sub(1);
        let Screen::Selection(selection) = &mut dialog.screen else {
            return;
        };
        selection.cursor = match action {
            SelectMessage::Previous => selection.cursor.saturating_sub(1),
            SelectMessage::Next => (selection.cursor + 1).min(last),
            SelectMessage::First => 0,
            SelectMessage::Last => last,
            SelectMessage::Toggle => {
                let index = selection.cursor;
                selection.set(index, !selection.selected.contains(&index));
                index
            }
        };
        selection
            .scroll
            .scroll_to_item(selection.cursor, ScrollStrategy::Nearest);
        selection.focus.focus(window, cx);
        cx.notify();
    }
}

impl MessageSelection {
    fn set(&mut self, index: usize, checked: bool) {
        self.cursor = index;
        if checked {
            self.selected.insert(index);
        } else {
            self.selected.remove(&index);
        }
    }

    pub(super) fn render(
        &self,
        chat: &Arc<ConversationTranscript>,
        cx: &Context<'_, MainView>,
    ) -> AnyElement {
        let view = cx.entity();
        let count = chat.messages.len();
        let chat = Arc::clone(chat);
        let scroll = self.scroll.0.borrow().base_handle.clone();
        div()
            .id("export-messages")
            .debug_selector(|| "export-messages".into())
            .track_focus(&self.focus)
            .key_context("ExportMessages")
            .role(Role::Group)
            .aria_label("Saved messages, oldest first")
            .on_action(cx.listener(|main, action: &SelectMessage, window, cx| {
                main.move_export_selection(*action, window, cx);
            }))
            .mx(px(16.))
            .my(px(9.))
            .relative()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(9.))
            .border_1()
            .border_color(cx.theme().border)
            .child(
                uniform_list("export-message-list", count, move |range, window, cx| {
                    let Some(dialog) = &view.read(cx).export else {
                        return Vec::new();
                    };
                    let Screen::Selection(selection) = &dialog.screen else {
                        return Vec::new();
                    };
                    range
                        .map(|index| selection.row(index, &chat.messages[index], &view, window, cx))
                        .collect()
                })
                .track_scroll(&self.scroll)
                .with_sizing_behavior(ListSizingBehavior::Auto)
                .size_full(),
            )
            .vertical_scrollbar(&scroll)
            .into_any_element()
    }

    fn row(
        &self,
        index: usize,
        message: &TranscriptMessage,
        view: &Entity<MainView>,
        window: &Window,
        cx: &gpui_kit::App,
    ) -> AnyElement {
        let theme = cx.theme();
        let view = view.clone();
        let checked = self.selected.contains(&index);
        let focused = self.cursor == index && self.focus.is_focused(window);
        let speaker = match message.role {
            MessageRole::User => "You",
            MessageRole::Assistant => "Magenta",
        };
        let mut detail = format!("{speaker} · {}", index + 1);
        match message.status {
            MessageStatus::Stopped => detail.push_str(" · Stopped"),
            MessageStatus::Failed => detail.push_str(" · Failed"),
            MessageStatus::Complete | MessageStatus::Streaming => {}
        }
        let snippet = message_snippet(message);
        let hover = theme.foreground.opacity(0.05);
        div()
            .id(("export-message", index))
            .debug_selector(move || format!("export-message-{index}"))
            .h(px(56.))
            .w_full()
            .border_b_1()
            .border_color(theme.border.opacity(0.75))
            .when(checked, |row| row.bg(theme.magenta.opacity(0.075)))
            .child(
                Checkbox::new(("include-message", index))
                    .checked(checked)
                    .tab_stop(false)
                    .accessibility_label(format!("{detail}. {snippet}"))
                    .w_full()
                    .h_full()
                    .px(px(11.))
                    .py(px(9.))
                    .pr(px(16.))
                    .hover(move |row| row.bg(hover))
                    .border_1()
                    .border_color(if focused {
                        theme.ring
                    } else {
                        theme.border.opacity(0.)
                    })
                    .on_change(move |checked, _, cx| {
                        view.update(cx, |main, cx| {
                            if let Some(dialog) = &mut main.export
                                && let Screen::Selection(selection) = &mut dialog.screen
                            {
                                selection.set(index, *checked);
                                cx.notify();
                            }
                        });
                    })
                    .child(
                        v_flex()
                            .min_w_0()
                            .gap(px(2.))
                            .child(
                                div()
                                    .font_medium()
                                    .text_size(px(12.))
                                    .truncate()
                                    .child(detail),
                            )
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.muted_foreground)
                                    .truncate()
                                    .child(snippet),
                            ),
                    ),
            )
            .into_any_element()
    }
}

fn message_snippet(message: &TranscriptMessage) -> String {
    let mut chars = message.content.trim().chars();
    let mut snippet = chars
        .by_ref()
        .take(140)
        .map(|ch| if ch.is_whitespace() { ' ' } else { ch })
        .collect::<String>();
    if chars.next().is_some() {
        snippet.push('…');
    }
    if !snippet.is_empty() {
        return snippet;
    }
    match message.image_count {
        0 => "Empty message".to_owned(),
        1 => "1 image".to_owned(),
        n => format!("{n} images"),
    }
}
