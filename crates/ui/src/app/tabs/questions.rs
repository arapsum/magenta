use super::*;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::{Anchor, App};
use magenta_core::{Message, MessageId};

impl MainView {
    pub(super) fn has_question_list(&self, cx: &App) -> bool {
        self.tab.id.is_some()
            && !self.tab.workbench_open
            && self
                .tab
                .conversation
                .read(cx)
                .page_questions()
                .nth(1)
                .is_some()
    }

    pub(super) fn question_trigger(view: Entity<Self>) -> impl IntoElement {
        Button::new("titlebar-questions")
            .debug_selector(|| "titlebar-questions".into())
            .ghost()
            .small()
            .size(px(30.))
            .p_0()
            .rounded(px(6.))
            .icon(Icon::new(gpui_kit::assets::IconName::MessageSquare))
            .accessibility_label("Questions on this page")
            .tooltip("Jump to a question on this page")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |menu, window, cx| {
                Self::question_menu(&view, menu, window, cx)
            })
    }

    pub(super) fn question_menu(
        view: &Entity<Self>,
        menu: PopupMenu,
        window: &Window,
        cx: &App,
    ) -> PopupMenu {
        let main = view.read(cx);
        let key = main.tab.key();
        let mut menu = menu
            .scrollable(true)
            .max_w(px(384.))
            .label("Questions on this page");
        for (index, (question, selected)) in
            main.tab.conversation.read(cx).page_questions().enumerate()
        {
            let id = question.id;
            let title = format!("{}    {}", index + 1, preview(question));
            menu = menu.item(PopupMenuItem::new(title).checked(selected).on_click(
                window.listener_for(view, move |_, _, window, cx| {
                    cx.defer_in(window, move |main, window, cx| {
                        main.select_question(key, id, window, cx);
                    });
                }),
            ));
        }
        menu
    }

    fn select_question(
        &mut self,
        key: u64,
        id: MessageId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.tab.key() != key
            || self.tab.workbench_open
            || self.page_task.is_some()
            || !self.can_edit_history()
            || !self.can_open_dialog(cx)
            || !self
                .tab
                .conversation
                .read(cx)
                .page_questions()
                .any(|(message, _)| message.id == id)
        {
            return;
        }
        self.close_thread_find(false, window, cx);
        self.tab
            .conversation
            .update(cx, |view, cx| view.highlight_question(id, cx));
        self.focus_conversation_input(window, cx);
    }
}

fn preview(question: &Message) -> String {
    let mut title = question
        .command_id
        .as_ref()
        .map_or_else(String::new, |command| format!("/{}", command.as_str()));
    let mut remaining = 42_usize.saturating_sub(title.chars().count());
    for word in question.content.split_whitespace() {
        if !title.is_empty() {
            title.push(' ');
            remaining = remaining.saturating_sub(1);
        }
        for ch in word.chars() {
            if remaining == 0 {
                title.push('…');
                return title;
            }
            title.push(ch);
            remaining -= 1;
        }
    }
    if title.is_empty() {
        return if question.attachments.is_empty() {
            "Untitled question"
        } else {
            "Image attachment"
        }
        .into();
    }
    title
}
