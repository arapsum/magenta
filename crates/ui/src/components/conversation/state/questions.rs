use super::*;

impl ConversationView {
    pub(crate) fn match_author(&self, id: MessageId) -> Option<MessageRole> {
        self.messages
            .iter()
            .find(|item| item.message.id == id)
            .map(|item| item.message.role)
    }

    pub(crate) fn page_questions(&self) -> impl Iterator<Item = (&Message, bool)> {
        self.messages
            .iter()
            .map(|item| &item.message)
            .filter(|message| message.role == MessageRole::User)
            .map(|message| (message, self.question_cursor == Some(message.id)))
    }

    /// Step by user turns, independent of how many assistant messages follow each one.
    /// Return false only if an adjacent history page is needed.
    pub(crate) fn step_question(&mut self, forward: bool, cx: &mut Context<'_, Self>) -> bool {
        // After a manual scroll the highlighted row may have left the
        // viewport. Use the same origin as the sticky prompt indicator.
        let cursor = if self.question_cursor.is_some() || self.is_scrolled_up() {
            // With a leading reply, step forward to the first question or
            // backward onto the earlier page.
            Some(self.visible_question_row().unwrap_or(0))
        } else {
            None
        };
        let mut candidates = self
            .messages
            .iter()
            .enumerate()
            .filter(|(_, item)| item.message.role == MessageRole::User);
        let target = if forward {
            candidates.find(|(index, _)| cursor.is_none_or(|at| *index > at))
        } else {
            candidates.rfind(|(index, _)| cursor.is_none_or(|at| *index < at))
        };
        if let Some((_, entry)) = target {
            self.highlight_question(entry.message.id, cx);
            return true;
        }
        if forward && !self.has_newer {
            self.question_cursor = None;
            self.list_state.set_follow_mode(FollowMode::Tail);
            self.list_state.scroll_to_end();
            cx.notify();
            return true;
        }
        !forward && !self.has_older
    }

    pub(crate) fn highlight_question(&mut self, id: MessageId, cx: &mut Context<'_, Self>) {
        self.question_cursor = Some(id);
        self.list_state.set_follow_mode(FollowMode::Normal);
        self.scroll_to_message(id, cx);
    }
}
