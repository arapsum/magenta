use super::{Context, MagentaError, MainView, Operation, Window};
use magenta_core::MessageRole;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Earlier,
    Newer,
}

impl MainView {
    pub(in crate::app) fn jump_question(
        &mut self,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.tab.id.is_none()
            || self.page_task.is_some()
            || !self.can_edit_history()
            || self.tab.workbench_open
            || !self.can_open_dialog(cx)
        {
            return;
        }
        self.close_thread_find(true, window, cx);
        if self
            .tab
            .conversation
            .update(cx, |view, cx| view.step_question(forward, cx))
        {
            return;
        }
        let direction = if forward {
            Direction::Newer
        } else {
            Direction::Earlier
        };
        self.load_adjacent(direction, true, window, cx);
    }

    pub(in crate::app) fn load_earlier(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.load_adjacent(Direction::Earlier, false, window, cx);
    }

    pub(in crate::app) fn load_newer(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        self.load_adjacent(Direction::Newer, false, window, cx);
    }

    fn load_adjacent(
        &mut self,
        direction: Direction,
        jump: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.page_task.is_some()
            || self.loading_conversation.is_some()
            || self.thread_find.is_loading_message()
            || self.operation == Operation::Branching
        {
            return;
        }
        let Some(id) = self.tab.id else {
            return;
        };
        let view = self.tab.conversation.read(cx);
        let Some(cursor) = (match direction {
            Direction::Earlier => view.earlier_cursor(),
            Direction::Newer => view.later_cursor(),
        }) else {
            return;
        };
        let generation = self.load_generation;
        let history = self.history.clone();
        self.tab
            .conversation
            .update(cx, |view, cx| match direction {
                Direction::Earlier => view.set_loading_earlier(true, cx),
                Direction::Newer => view.set_loading_newer(true, cx),
            });
        self.page_task = Some(cx.spawn_in(window, async move |view, window| {
            let result = match direction {
                Direction::Earlier => history.earlier(id, cursor).await,
                Direction::Newer => history.later(id, cursor).await,
            };
            _ = view.update_in(window, |main, window, cx| {
                if main.tab.id != Some(id) || main.load_generation != generation {
                    return;
                }
                main.page_task = None;
                match result {
                    Ok(page) => {
                        main.history_error = None;
                        main.tab.conversation.update(cx, |view, cx| {
                            let mut questions = page
                                .messages
                                .iter()
                                .filter(|item| item.message.role == MessageRole::User);
                            let target = match direction {
                                Direction::Earlier => questions.next_back(),
                                Direction::Newer => questions.next(),
                            }
                            .map(|entry| entry.message.id);
                            match direction {
                                Direction::Earlier => view.prepend_page(page, cx),
                                Direction::Newer => view.append_page(page, cx),
                            }
                            if jump && let Some(question) = target {
                                view.highlight_question(question, cx);
                            }
                        });
                        if jump {
                            main.focus_conversation_input(window, cx);
                        }
                    }
                    Err(source) => {
                        main.tab.conversation.update(
                            cx,
                            crate::components::conversation::ConversationView::cancel_page_load,
                        );
                        main.history_error =
                            Some(MagentaError::StorageLoad { source }.presentation());
                    }
                }
                main.update_composer_availability(cx);
                cx.notify();
            });
        }));
    }
}
