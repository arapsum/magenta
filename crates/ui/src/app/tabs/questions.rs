use super::*;
use crate::components::conversation::prompt_preview;
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenu, PopupMenuItem};
use gpui_kit::{Anchor, App};
use magenta_core::MessageId;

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
            let title = format!("{}    {}", index + 1, prompt_preview(question));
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
        if self.tab.key() == key && !self.tab.workbench_open && self.can_edit_history() {
            let source = self.tab.conversation.clone();
            if self.jump_to_prompt(&source, id, window, cx) {
                self.focus_conversation_input(window, cx);
            }
        }
    }

    // An inactive split can scroll independently of the active tab's Find.
    pub(in crate::app) fn finish_find_for_jump(
        &mut self,
        source: &Entity<ConversationView>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if source == &self.tab.conversation {
            self.close_thread_find(true, window, cx);
        }
    }

    // Moving inside a loaded page is safe during streaming and with a
    // project dock open. A delayed Find result must not replace that page.
    pub(in crate::app) fn jump_to_prompt(
        &mut self,
        source: &Entity<ConversationView>,
        id: MessageId,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        if source != &self.tab.conversation
            || self.page_task.is_some()
            || self.loading_conversation.is_some()
            || !self.can_open_dialog(cx)
            || !source
                .read(cx)
                .page_questions()
                .any(|(message, _)| message.id == id)
        {
            return false;
        }
        let restore = self
            .thread_find
            .input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        self.close_thread_find(restore, window, cx);
        source.update(cx, |view, cx| view.highlight_question(id, cx));
        true
    }
}
