use gpui_kit::{AppContext as _, Context};

use super::super::{ConversationView, FormulaKey};
use crate::components::math;

impl ConversationView {
    pub(super) fn reset_math(&mut self, cx: &Context<'_, Self>) {
        self.math_tasks.clear();
        self.math_cache.clear();
        for message in &mut self.messages {
            message.math_keys.clear();
        }
        self.queue_math_for_messages(0..self.messages.len(), cx);
    }

    pub(in crate::components::conversation) fn queue_math_for_messages(
        &mut self,
        indices: impl IntoIterator<Item = usize>,
        cx: &Context<'_, Self>,
    ) {
        for index in indices {
            let Some(message) = self.messages.get(index) else {
                continue;
            };
            if message.message.role != magenta_core::MessageRole::Assistant {
                continue;
            }
            let keys = math::configured_formulas(&message.message.content, cx);
            if keys == message.math_keys {
                continue;
            }
            let count = keys.len();
            self.messages[index].math_keys = keys;
            for offset in 0..count {
                let key = self.messages[index].math_keys[offset].clone();
                let mut reclaimed = false;
                if self.math_cache.begin(key.clone(), || {
                    reclaimed = true;
                    self.messages
                        .iter()
                        .flat_map(|row| row.math_keys.iter())
                        .collect()
                }) {
                    self.queue_math_render(key, cx);
                } else if reclaimed {
                    break;
                }
            }
        }
    }

    fn queue_math_render(&mut self, key: FormulaKey, cx: &Context<'_, Self>) {
        let cache = self.math_cache.clone();
        let render_key = key.clone();
        let task_key = key.clone();
        self.math_tasks.insert(
            key,
            cx.spawn(async move |view, cx| {
                let result = cx
                    .background_spawn(async move { math::render_formula(&render_key) })
                    .await;
                _ = view.update(cx, |view, cx| {
                    view.math_tasks.remove(&task_key);
                    if cache.complete(&task_key, result) {
                        view.refresh_math_messages(Some(&task_key), cx);
                    }
                });
            }),
        );
    }

    pub(crate) fn refresh_math_typography(&mut self, cx: &mut Context<'_, Self>) {
        self.reset_math(cx);
        self.refresh_math_messages(None, cx);
    }

    fn refresh_math_messages(&self, key: Option<&FormulaKey>, cx: &mut Context<'_, Self>) {
        let mut changed = false;
        for (index, message) in self.messages.iter().enumerate() {
            if key.is_some_and(|key| !message.math_keys.contains(key)) {
                continue;
            }
            let (Some(markdown), Some(source)) = (&message.markdown, &message.markdown_source)
            else {
                continue;
            };
            markdown.update(cx, |state, cx| state.set_text(source, cx));
            if key.is_some() {
                self.list_state.remeasure_items(index..index + 1);
            }
            changed = true;
        }
        if key.is_none() {
            self.list_state.remeasure_items(0..self.messages.len());
        }
        if changed {
            cx.notify();
        }
    }
}
